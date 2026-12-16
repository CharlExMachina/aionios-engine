use super::*;
use aion_project::Project;
use anyhow::bail;
use pico_args::Arguments;
use serde_json::json;
use std::{ffi::OsString, path::PathBuf, process::ExitCode};

use serde::de::DeserializeOwned;
use std::io::Write;
use std::process::{Command, Stdio};

mod open;

const HELP: &str = r#"aionios experiments list [--project DIR]
aionios experiments inspect NAME [ID]
aionios experiments open NAME [--player PLAYER] [--prepare]
aionios experiments freeze NAME
aionios experiments run NAME [ID]
aionios experiments verify NAME
aionios experiments compare NAME LEFT RIGHT
aionios experiments record NAME (ID | --file PATH [--only ID ...]) --by AUTHOR [--note TEXT]
aionios experiments export NAME EVALUATION --out NEW_FILE
aionios experiments history NAME [--reveal]
aionios experiments promote NAME ID --expect HEAD --by NAME --reason TEXT
aionios experiments rollback NAME --expect HEAD --by NAME --reason TEXT
An explicit decision replays the catalog and calls the adapter's single-variant proof.
Use reference, production, ID or EDITION/ID for inspection and comparison.
When recording a notebook, repeat --only ID to keep specific notes. Without it --file records the whole notebook.
Open verifies and launches the lab. --prepare builds it without starting a window.
Freeze, verify, run and open execute the trusted project adapter. Add --project DIR anywhere after the command.
"#;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Module {
    targets: BTreeMap<String, Target>,
}
#[derive(Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
struct Target {
    description: String,
    edition: String,
    adapter: Vec<String>,
    #[serde(default)]
    players: Vec<String>,
}

impl Target {
    fn invoke<T: DeserializeOwned>(&self, p: &Project, argv: &[&str]) -> Result<T> {
        self.invoke_with_input(p, argv, None)
    }

    fn invoke_with_input<T: DeserializeOwned>(
        &self,
        p: &Project,
        argv: &[&str],
        input: Option<&[u8]>,
    ) -> Result<T> {
        let (exe, args) = self
            .adapter
            .split_first()
            .context("missing experiment adapter")?;
        let mut child = Command::new(exe)
            .current_dir(&p.root)
            .args(args)
            .args(argv)
            .stdin(if input.is_some() {
                Stdio::piped()
            } else {
                Stdio::null()
            })
            .stdout(Stdio::piped())
            .stderr(Stdio::inherit())
            .spawn()
            .context("starting experiment adapter")?;
        // Drain the response while supplying the review, even for a large notebook.
        let (out, written) = std::thread::scope(|scope| {
            let writer = child
                .stdin
                .take()
                .zip(input)
                .map(|(mut pipe, data)| scope.spawn(move || pipe.write_all(data)));
            let out = child.wait_with_output();
            (out, writer.map(|w| w.join()))
        });
        let out = out?;
        ensure!(
            out.status.success(),
            "adapter failed during {} ({})",
            argv[0],
            out.status
        );
        ensure!(
            out.stdout.len() <= store::MAX_FILE,
            "experiment report exceeds 16 MiB"
        );
        if let Some(result) = written {
            result
                .map_err(|_| anyhow::anyhow!("writing experiment input failed"))?
                .context("adapter did not accept the prepared experiment")?;
        }
        serde_json::from_slice(&out.stdout).context("invalid adapter response")
    }
}

fn describe(exp: &Experiment, key: &str) -> Result<Value> {
    let active = exp.catalog();
    let (c, id) = match key {
        "production" => match exp.decisions().last() {
            Some(d) => {
                let old = exp.edition(&d.edition)?;
                (old, d.variant.as_deref().unwrap_or(&old.report.reference))
            }
            None => (active, active.report.reference.as_str()),
        },
        "reference" => (active, active.report.reference.as_str()),
        s => match s.split_once('/') {
            Some((edition, id)) => (exp.edition(edition)?, id),
            None => (active, s),
        },
    };
    Ok(
        json!({"edition":c.identity.edition,"rules":c.report.rules,"fixtureHash":digest("fixture",&c.report.fixture)?,"variant":c.variant(id)?,"fingerprint":c.fingerprint(id)?}),
    )
}

fn dispatch(mut argv: Vec<OsString>, engine: &str) -> Result<Value> {
    let command = argv
        .remove(0)
        .into_string()
        .map_err(|_| anyhow::anyhow!("bad command"))?;
    let mut args = Arguments::from_vec(argv);
    let root: PathBuf = args
        .opt_value_from_str("--project")?
        .unwrap_or_else(|| PathBuf::from("."));
    let p = Project::discover(&root, engine)?;
    let project = &p.name;
    let m: Module = p.module("experiments")?;
    if command == "list" {
        ensure!(args.finish().is_empty(), "unexpected list argument");
        let mut targets = vec![];
        for (id, t) in &m.targets {
            slug(id)?;
            slug(&t.edition)?;
            ensure!(!t.adapter.is_empty(), "missing adapter for {id}");
            for player in &t.players {
                slug(player)?;
            }
            targets.push(json!({"id":id,"description":t.description,"edition":t.edition,"players":t.players}));
        }
        return Ok(json!({"ok":true,"project":project,"engine":engine,"targets":targets}));
    }
    let name: String = args
        .free_from_str()
        .context("expected an experiment name")?;
    let target = m
        .targets
        .get(&name)
        .context("experiment not registered. Use experiments list")?;
    if command == "freeze" {
        ensure!(
            args.clone().finish().is_empty(),
            "unexpected freeze argument"
        );
        let report = target.invoke(&p, &["report"])?;
        Catalog::freeze(project, &name, &target.edition, engine, report)?.install(&p.root)?;
    }
    let exp = Experiment::open(&p.root, project, &name, &target.edition)?;
    let c = exp.catalog();
    let head = exp.head()?;
    let result = match command.as_str() {
        "open" => open::prepare(&p, target, &exp, engine, args)?,
        "history" => {
            let reveal = args.contains("--reveal");
            ensure!(args.finish().is_empty(), "unexpected history argument");
            let reviews=exp.evaluations()?.into_iter().map(|r|{
                let mut info=json!({"id":r.id,"author":r.author,"edition":r.identity.edition,"blind":r.book.blind});
                if !r.book.blind||reveal{
                    info["note"]=json!(r.note);
                    info["book"]=json!(r.book)
                }
                info
            }).collect::<Vec<_>>();
            json!({"decisions":exp.decisions(),"evaluations":reviews})
        }
        "record" => {
            let by: String = args.value_from_str("--by")?;
            let note: String = args.opt_value_from_str("--note")?.unwrap_or_default();
            let file: Option<PathBuf> = args.opt_value_from_str("--file")?;
            let only: Vec<String> = args.values_from_str("--only")?;
            let book = if let Some(path) = file {
                let source = c
                    .binding()
                    .import(&store::read(&path, MAX_NOTEBOOK_BYTES)?)?;
                if only.is_empty() {
                    source
                } else {
                    c.only_notes(&source, &only)?
                }
            } else {
                ensure!(only.is_empty(), "--only needs a notebook file");
                let id: String = args
                    .free_from_str()
                    .context("record requires an ID or --file")?;
                let mut book = c.review_for(&id)?;
                if !note.is_empty() {
                    book.notes.insert(id, note.clone());
                }
                book
            };
            ensure!(args.finish().is_empty(), "unexpected record argument");
            json!({"evaluation":exp.record(&by,&note,&book)?.id})
        }
        "export" => {
            let out: PathBuf = args.value_from_str("--out")?;
            let id: String = args.free_from_str()?;
            ensure!(args.finish().is_empty(), "unexpected export argument");
            let review = exp
                .evaluations()?
                .into_iter()
                .find(|r| r.id == id)
                .context("unknown evaluation")?;
            let binding = exp.edition(&review.identity.edition)?.binding();
            store::publish(&out, &binding.export(&review.book)?)?;
            json!({"evaluation":review.id,"file":out,"edition":review.identity.edition})
        }
        "promote" | "rollback" => {
            let by: String = args.value_from_str("--by")?;
            let reason: String = args.value_from_str("--reason")?;
            let expected: String = args.value_from_str("--expect")?;
            let choice = if command == "promote" {
                Choice::Promote(args.free_from_str()?)
            } else {
                Choice::Rollback
            };
            ensure!(args.finish().is_empty(), "unexpected decision argument");
            ensure!(head == expected, "stale decision. Inspect the current head");
            let v = exp.candidate(&choice)?;
            let report = target.invoke(&p, &["report"])?;
            let changes = c.compare(&report)?;
            ensure!(changes.matches(), "reproduction failed: {changes:?}");
            let proof = target.invoke(&p, &["prove", &v.id])?;
            let project_now = Project::discover(&p.root, engine)?;
            let now: Module = project_now.module("experiments")?;
            ensure!(
                project_now.name == *project && now.targets.get(&name) == Some(target),
                "project changed while verifying"
            );
            let d = exp.decide(
                &choice,
                &Approval {
                    expected: &expected,
                    by: &by,
                    reason: &reason,
                    engine,
                },
                &report,
                &proof,
            )?;
            let fresh = Experiment::open(&p.root, project, &name, &target.edition)?;
            return Ok(json!({"ok":true,"head":fresh.head()?,"decision":d,"selected":d.variant}));
        }
        "compare" => {
            let left: String = args.free_from_str()?;
            let right: String = args.free_from_str()?;
            ensure!(args.finish().is_empty(), "unexpected compare argument");
            let left = describe(&exp, &left)?;
            let right = describe(&exp, &right)?;
            json!({"left":left,"right":right,"sameRules":left["rules"]==right["rules"],"sameFixture":left["fixtureHash"]==right["fixtureHash"]})
        }
        "run" | "verify" => {
            let id: Option<String> = if command == "run" {
                args.opt_free_from_str()?
            } else {
                None
            };
            ensure!(args.finish().is_empty(), "unexpected run argument");
            let v = c.variant(id.as_deref().unwrap_or(&c.report.reference))?;
            let report = target.invoke(&p, &["report"])?;
            let differences = c.compare(&report)?;
            json!({"ok":differences.matches(),"changes":differences,
                "reproduced":if differences.matches(){Some(report.variants.len())}else{None},
                "variant":v.id,"evidence":report.variants.iter().find(|x|x.id==v.id).map(|x|&x.evidence)})
        }
        "inspect" | "freeze" => {
            let id: Option<String> = args.opt_free_from_str()?;
            ensure!(args.finish().is_empty(), "unexpected inspect argument");
            if let Some(id) = id {
                describe(&exp, &id)?
            } else {
                json!({"variants":c.report.variants.iter().map(|v|&v.id).collect::<Vec<_>>(),
                    "reference":c.report.reference,"rules":c.report.rules,"frozenWith":c.engine,
                    "editions":exp.editions().collect::<Vec<_>>()})
            }
        }
        _ => bail!("unknown command. Run aionios experiments --help"),
    };
    let mut out = result;
    if out.get("ok").is_none() {
        out["ok"] = json!(true)
    }
    out["head"] = json!(head);
    out["identity"] = json!(c.identity);
    out["engine"] = json!(engine);
    out["effective"] = json!(exp.production().ok().map(|v| &v.id));
    out["selected"] = json!(exp.selection().map(|v| &v.id));
    Ok(out)
}

pub fn run(argv: Vec<OsString>, engine: &str) -> ExitCode {
    if argv.is_empty()
        || argv
            .first()
            .is_some_and(|s| s == "--help" || s == "-h" || s == "help")
    {
        println!("{HELP}");
        return ExitCode::SUCCESS;
    }
    match dispatch(argv, engine) {
        Ok(v) => {
            println!("{v}");
            if v["ok"] == false {
                ExitCode::from(3)
            } else {
                ExitCode::SUCCESS
            }
        }
        Err(error) => {
            println!("{}", json!({"ok":false,"error":format!("{error:#}")}));
            ExitCode::from(2)
        }
    }
}
