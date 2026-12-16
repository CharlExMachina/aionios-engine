use super::*;

pub const MAX_NOTEBOOK_BYTES: usize = 64 * 1024;

/// Small enough to embed with a player. No parameters, evidence or CLI.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Binding {
    pub identity: Identity,
    pub ids: BTreeSet<String>,
}

impl Catalog {
    /// Start a fresh review, without copying a player's comparison or preferences.
    pub fn review_for(&self, id: &str) -> Result<Notebook> {
        self.variant(id)?;
        let other = if id != self.report.reference {
            self.report.reference.as_str()
        } else {
            self.report
                .variants
                .iter()
                .find(|v| v.id != id)
                .map_or(id, |v| v.id.as_str())
        };
        Ok(Notebook::new(id, other))
    }

    /// Keep exactly the named notes. Even the active pair and blind seed are
    /// private. Build from an empty review instead of redacting a clone.
    pub fn only_notes(&self, source: &Notebook, ids: &[String]) -> Result<Notebook> {
        self.binding().validate(source)?;
        let mut notes = BTreeMap::new();
        for id in ids {
            let text = source
                .notes
                .get(id)
                .filter(|s| !s.trim().is_empty())
                .with_context(|| format!("no observation on {id}"))?;
            ensure!(
                notes.insert(id.clone(), text.clone()).is_none(),
                "repeated variant {id}"
            );
        }
        let mut keys = notes.keys();
        let first = keys.next().context("choose at least one observation")?;
        let mut review = if let Some(second) = keys.next() {
            Notebook::new(first, second)
        } else {
            self.review_for(first)?
        };
        review.notes = notes;
        Ok(review)
    }

    pub fn binding(&self) -> Binding {
        Binding {
            identity: self.identity.clone(),
            ids: self.report.variants.iter().map(|v| v.id.clone()).collect(),
        }
    }
}

/// The displayed order belongs to the host. All choices use stable IDs.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Notebook {
    pub pair: [String; 2],
    pub slot: u8,
    pub saved: BTreeSet<String>,
    pub pick: Option<String>,
    pub blind: bool,
    pub seed: u32,
    pub notes: BTreeMap<String, String>,
}

impl Notebook {
    pub fn new(a: &str, b: &str) -> Self {
        Self {
            pair: [a.into(), b.into()],
            slot: 0,
            saved: BTreeSet::new(),
            pick: None,
            blind: false,
            seed: 0,
            notes: BTreeMap::new(),
        }
    }
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Transfer {
    schema: u32,
    identity: Identity,
    book: Notebook,
    checksum: String,
}

impl Binding {
    pub fn validate(&self, n: &Notebook) -> Result<()> {
        ensure!(
            n.slot <= 1 && (self.ids.len() == 1 || n.pair[0] != n.pair[1]),
            "invalid comparison pair"
        );
        for id in n
            .pair
            .iter()
            .chain(&n.saved)
            .chain(n.pick.iter())
            .chain(n.notes.keys())
        {
            ensure!(
                self.ids.contains(id),
                "notebook contains an unknown variant"
            );
        }
        ensure!(
            n.notes.values().all(|s| s.len() <= 4096),
            "a note exceeds 4096 UTF-8 bytes"
        );
        Ok(())
    }

    pub fn export(&self, n: &Notebook) -> Result<Vec<u8>> {
        self.validate(n)?;
        let data = Transfer {
            schema: 1,
            identity: self.identity.clone(),
            book: n.clone(),
            checksum: digest("notebook", &(&self.identity, n))?,
        };
        let bytes = serde_json::to_vec(&data)?;
        ensure!(bytes.len() <= MAX_NOTEBOOK_BYTES, "notebook exceeds 64 KiB");
        Ok(bytes)
    }
    /// Resume the incoming comparison. Refuse to discard either opinion.
    /// To intentionally replace local state, import without merging.
    pub fn merge(&self, local: &Notebook, incoming: &Notebook) -> Result<Notebook> {
        self.validate(local)?;
        self.validate(incoming)?;
        let mut merged = incoming.clone();
        merged.saved.extend(local.saved.iter().cloned());
        ensure!(
            local.pick.is_none() || incoming.pick.is_none() || local.pick == incoming.pick,
            "conflicting picks. Save your notebook before replacing it"
        );
        if merged.pick.is_none() {
            merged.pick = local.pick.clone()
        }
        for (id, note) in &local.notes {
            let previous = merged
                .notes
                .entry(id.clone())
                .or_insert_with(|| note.clone());
            ensure!(
                previous == note,
                "conflicting notes. Save your notebook before replacing it"
            );
        }
        self.export(&merged)?;
        Ok(merged)
    }
    pub fn import(&self, bytes: &[u8]) -> Result<Notebook> {
        ensure!(bytes.len() <= MAX_NOTEBOOK_BYTES, "notebook exceeds 64 KiB");
        let v: Transfer = serde_json::from_slice(bytes).context("invalid notebook file")?;
        ensure!(
            v.schema == 1 && v.identity == self.identity,
            "this notebook belongs to another project or catalog"
        );
        ensure!(
            v.checksum == digest("notebook", &(&v.identity, &v.book))?,
            "notebook checksum mismatch"
        );
        self.validate(&v.book)?;
        Ok(v.book)
    }
}
