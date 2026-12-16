use super::*;
use std::{
    fs::{self, File},
    io::{Read, Write},
    path::{Path, PathBuf},
    sync::atomic::{AtomicUsize, Ordering},
};

pub(crate) const MAX_FILE: usize = 16 * 1024 * 1024;

pub(crate) fn read(path: &Path, max: usize) -> Result<Vec<u8>> {
    let file = File::open(path).with_context(|| format!("cannot open {}", path.display()))?;
    let mut bytes = Vec::new();
    file.take(max as u64 + 1).read_to_end(&mut bytes)?;
    ensure!(bytes.len() <= max, "oversize file {}", path.display());
    Ok(bytes)
}

/// Publish a complete file without replacing a racing writer's decision.
/// The temporary file is a sibling, so the link stays on the same volume.
pub(crate) fn publish(path: &Path, bytes: &[u8]) -> Result<()> {
    static SERIAL: AtomicUsize = AtomicUsize::new(0);
    let dir = path.parent().context("missing output directory")?;
    fs::create_dir_all(dir)?;
    let tmp = dir.join(format!(
        ".experiment-{}-{}.tmp",
        std::process::id(),
        SERIAL.fetch_add(1, Ordering::Relaxed)
    ));
    let mut file = File::create_new(&tmp)?;
    let result = (|| -> Result<()> {
        file.write_all(bytes)?;
        file.sync_all()?;
        drop(file);
        fs::hard_link(&tmp, path).with_context(|| {
            format!("cannot publish {} without overwriting. Check existing files and filesystem support for hard links", path.display())
        })?;
        Ok(())
    })();
    let _ = fs::remove_file(tmp);
    result
}
fn append(path: &Path, value: &impl Serialize) -> Result<()> {
    let mut bytes = serde_json::to_vec_pretty(value)?;
    bytes.push(b'\n');
    ensure!(bytes.len() <= MAX_FILE, "experiment record exceeds 16 MiB");
    publish(path, &bytes)
}
fn records(dir: &Path) -> Result<Vec<PathBuf>> {
    if !dir.try_exists()? {
        return Ok(vec![]);
    }
    let mut paths = Vec::new();
    for entry in fs::read_dir(dir)? {
        let path = entry?.path();
        if path.extension().is_some_and(|e| e == "json") {
            paths.push(path)
        }
    }
    paths.sort();
    Ok(paths)
}

fn directory(root: &Path, name: &str) -> Result<PathBuf> {
    slug(name)?;
    Ok(root.join("experiments").join(name))
}

fn catalogs(dir: &Path, project: &str, name: &str) -> Result<BTreeMap<String, Catalog>> {
    let mut all = BTreeMap::new();
    for path in records(&dir.join("catalogs"))? {
        let c = Catalog::decode(&read(&path, MAX_FILE)?)?;
        let i = &c.identity;
        ensure!(
            i.project == project
                && i.experiment == name
                && path.file_stem().and_then(|s| s.to_str()) == Some(&i.edition),
            "wrong catalog at {}",
            path.display()
        );
        all.insert(i.edition.clone(), c);
    }
    validate_mappings(all.values())?;
    Ok(all)
}

// A tape can store just a rules identifier and variant ID. Check on read
// too, since two branches may have added editions independently.
fn validate_mappings<'a>(catalogs: impl Iterator<Item = &'a Catalog>) -> Result<()> {
    let mut mappings = BTreeMap::new();
    for c in catalogs {
        for v in &c.report.variants {
            if let Some(old) = mappings.insert((&c.report.rules, &v.id), &v.settings) {
                ensure!(
                    old == &v.settings,
                    "variant {} changed under unchanged rules. Use a new ID or rules revision",
                    v.id
                );
            }
        }
    }
    Ok(())
}

impl Catalog {
    pub fn install(&self, project_root: &Path) -> Result<()> {
        let i = &self.identity;
        let dir = directory(project_root, &i.experiment)?;
        Self::decode(&serde_json::to_vec(self)?)?;
        let existing = catalogs(&dir, &i.project, &i.experiment)?;
        ensure!(
            !existing.contains_key(&i.edition),
            "edition already exists. Freeze a new edition"
        );
        validate_mappings(existing.values().chain(std::iter::once(self)))?;
        append(
            &dir.join("catalogs").join(format!("{}.json", i.edition)),
            self,
        )
    }
}

pub struct Experiment {
    dir: PathBuf,
    decisions: Vec<Decision>,
    active: String,
    catalogs: BTreeMap<String, Catalog>,
}
impl Experiment {
    pub fn open(root: &Path, project: &str, name: &str, edition: &str) -> Result<Self> {
        slug(edition)?;
        let dir = directory(root, name)?;
        let catalogs = catalogs(&dir, project, name)?;
        ensure!(
            catalogs.contains_key(edition),
            "missing catalog {name}@{edition}. Run aionios experiments freeze {name}"
        );
        let mut exp = Self {
            dir,
            active: edition.into(),
            catalogs,
            decisions: Vec::new(),
        };
        for path in records(&exp.dir.join("decisions"))? {
            ensure!(path == exp.next_path(), "gap or fork in decision history");
            let d: Decision = serde_json::from_slice(&read(&path, MAX_FILE)?)?;
            let catalog = exp.edition(&d.edition)?;
            let selected = d.variant.as_deref().unwrap_or(&catalog.report.reference);
            ensure!(
                d.previous == exp.tip()
                    && d.seal == catalog.seal
                    && d.hash == d.checksum()?
                    && d.fingerprint == catalog.fingerprint(selected)?
                    && d.proof == digest("candidate", catalog.variant(selected)?)?,
                "decision integrity failed at {}",
                path.display()
            );
            exp.decisions.push(d);
        }
        Ok(exp)
    }
    pub fn catalog(&self) -> &Catalog {
        &self.catalogs[&self.active]
    }
    pub fn edition(&self, id: &str) -> Result<&Catalog> {
        self.catalogs
            .get(id)
            .with_context(|| format!("unknown edition {id:?}"))
    }
    pub fn editions(&self) -> impl Iterator<Item = &str> {
        self.catalogs.keys().map(String::as_str)
    }
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct Decision {
    pub previous: String,
    pub hash: String,
    pub edition: String,
    pub seal: String,
    pub engine: String,
    pub platform: String,
    pub unix_seconds: u64,
    pub author: String,
    pub reason: String,
    pub rollback: bool,
    pub variant: Option<String>,
    pub fingerprint: String,
    pub proof: String,
}

impl Decision {
    fn checksum(&self) -> Result<String> {
        let mut copy = self.clone();
        copy.hash.clear();
        digest("decision", &copy)
    }
}

#[derive(Debug)]
pub enum Choice {
    Promote(String),
    Rollback,
}

pub struct Approval<'a> {
    pub expected: &'a str,
    pub by: &'a str,
    pub reason: &'a str,
    pub engine: &'a str,
}

fn now() -> Result<u64> {
    Ok(std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)?
        .as_secs())
}

impl Experiment {
    fn next_path(&self) -> PathBuf {
        self.dir
            .join("decisions")
            .join(format!("{:08}.json", self.decisions.len() + 1))
    }
    fn tip(&self) -> &str {
        self.decisions.last().map_or("", |d| &d.hash)
    }
    /// Optimistic concurrency token. Both a new catalog and a new decision
    /// invalidate a proposed change, including after a rollback.
    pub fn head(&self) -> Result<String> {
        digest("head", &(&self.catalog().seal, self.tip()))
    }
    pub fn decisions(&self) -> &[Decision] {
        &self.decisions
    }
    pub fn selection(&self) -> Option<&Variant> {
        let last = self.decisions.last()?;
        self.catalogs[&last.edition]
            .variant(last.variant.as_deref()?)
            .ok()
    }

    /// Resolve a prior decision in today's catalog. An old ID alone is
    /// insufficient, including when the previous choice was the reference.
    fn current<'a>(&'a self, last: &Decision) -> Result<&'a Variant> {
        let c = self.catalog();
        let id = last.variant.as_deref().unwrap_or(&c.report.reference);
        ensure!(
            c.fingerprint(id)? == last.fingerprint,
            "historical variant changed. Evaluate and promote a current candidate"
        );
        c.variant(id)
    }

    pub fn production(&self) -> Result<&Variant> {
        match self.decisions.last() {
            Some(last) => {
                ensure!(
                    last.seal == self.catalog().seal,
                    "production choice belongs to another edition. Reproduce and promote a current candidate"
                );
                self.current(last)
            }
            None => self.catalog().variant(&self.catalog().report.reference),
        }
    }

    pub fn candidate(&self, choice: &Choice) -> Result<&Variant> {
        match choice {
            Choice::Promote(id) => self.catalog().variant(id),
            Choice::Rollback => {
                ensure!(!self.decisions.is_empty(), "nothing to roll back");
                match self.decisions.iter().rev().nth(1) {
                    Some(previous) => self.current(previous),
                    None => {
                        let first = &self.catalogs[&self.decisions[0].edition];
                        let c = self.catalog();
                        ensure!(
                            first.fingerprint(&first.report.reference)?
                                == c.fingerprint(&c.report.reference)?,
                            "original reference is unavailable under current rules"
                        );
                        c.variant(&c.report.reference)
                    }
                }
            }
        }
    }

    /// Record a selection only after replaying today's full experiment and
    /// independently exercising the intended single-variant product.
    pub fn decide(
        &self,
        choice: &Choice,
        approval: &Approval<'_>,
        actual: &Report,
        product: &Variant,
    ) -> Result<Decision> {
        ensure!(
            approval.expected == self.head()?,
            "stale decision. Inspect the current head"
        );
        ensure!(
            !approval.by.trim().is_empty()
                && approval.by.len() <= 128
                && !approval.reason.trim().is_empty()
                && approval.reason.len() <= 4096
                && !approval.engine.is_empty(),
            "expected an author and decision reason"
        );
        let c = self.catalog();
        let drift = c.compare(actual)?;
        ensure!(drift.matches(), "live catalog changed: {drift:?}");
        let candidate = self.candidate(choice)?;
        ensure!(
            product == candidate,
            "single-variant proof does not match lab evidence for {}",
            candidate.id
        );
        let variant = match choice {
            Choice::Promote(id) => Some(id.clone()),
            Choice::Rollback => self
                .decisions
                .iter()
                .rev()
                .nth(1)
                .and_then(|d| d.variant.clone()),
        };
        if let Some(last) = self.decisions.last() {
            ensure!(
                last.seal != c.seal || last.variant != variant,
                "that choice is already active"
            );
        }
        let mut d = Decision {
            previous: self.tip().into(),
            hash: String::new(),
            edition: self.active.clone(),
            seal: c.seal.clone(),
            engine: approval.engine.into(),
            platform: format!("{}-{}", std::env::consts::ARCH, std::env::consts::OS),
            unix_seconds: now()?,
            author: approval.by.into(),
            reason: approval.reason.into(),
            rollback: matches!(choice, Choice::Rollback),
            variant,
            fingerprint: c.fingerprint(&candidate.id)?,
            proof: digest("candidate", product)?,
        };
        d.hash = d.checksum()?;
        // Re-open after the potentially long verification. Concurrent
        // writers targeting the same next file also race on a no-clobber link.
        let i = &c.identity;
        let root = self
            .dir
            .parent()
            .and_then(Path::parent)
            .context("invalid experiment root")?;
        let fresh = Self::open(root, &i.project, &i.experiment, &self.active)?;
        ensure!(
            approval.expected == fresh.head()?,
            "experiment changed while verifying"
        );
        append(&self.next_path(), &d)?;
        Ok(d)
    }
}

/// Immutable feedback snapshot. A retry on the other computer writes the
/// same record, even if the machines disagree on the time.
#[derive(Serialize, Deserialize, Debug, Clone)]
#[serde(deny_unknown_fields)]
pub struct Evaluation {
    pub id: String,
    pub identity: Identity,
    pub author: String,
    pub note: String,
    pub book: Notebook,
}
impl Evaluation {
    fn checksum(&self) -> Result<String> {
        digest(
            "evaluation",
            &(&self.identity, &self.author, &self.note, &self.book),
        )
    }
}
impl Experiment {
    fn evaluation(&self, path: &Path) -> Result<Evaluation> {
        let e: Evaluation = serde_json::from_slice(&read(path, MAX_FILE)?)?;
        ensure!(
            e.id == e.checksum()? && path.file_stem().and_then(|s| s.to_str()) == Some(&e.id),
            "damaged evaluation at {}",
            path.display()
        );
        let c = self.edition(&e.identity.edition)?;
        ensure!(e.identity == c.identity, "mismatched evaluation");
        c.binding().export(&e.book)?;
        Ok(e)
    }
    pub fn evaluations(&self) -> Result<Vec<Evaluation>> {
        records(&self.dir.join("evaluations"))?
            .iter()
            .map(|p| self.evaluation(p))
            .collect()
    }
    pub fn record(&self, by: &str, note: &str, book: &Notebook) -> Result<Evaluation> {
        ensure!(
            !by.trim().is_empty() && by.len() <= 128 && note.len() <= 4096,
            "expected an author and optional short note"
        );
        self.catalog().binding().export(book)?;
        let mut e = Evaluation {
            id: String::new(),
            identity: self.catalog().identity.clone(),
            author: by.into(),
            note: note.into(),
            book: book.clone(),
        };
        e.id = e.checksum()?;
        let path = self.dir.join("evaluations").join(format!("{}.json", e.id));
        if let Err(error) = append(&path, &e) {
            if path.try_exists()? {
                return self.evaluation(&path);
            }
            return Err(error);
        }
        Ok(e)
    }
}
