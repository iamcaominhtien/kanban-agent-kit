//! `kanban-kit wiki`: a catalog of the documents of a folder, a search that ignores diacritics,
//! and short checked pages a model distills from them. Pages live in the kit's state folder.
use crate::cli::Cli;
use clap::Subcommand;
use kit_core::wiki::{self, DistillOpts};
use kit_core::{Env, KitError};
use serde_json::json;
use std::path::PathBuf;

/// The result of a wiki command: nothing on success, or the error to report.
type R = Result<(), KitError>;

// A doc comment here would become --help text, so the lint is allowed instead.
#[allow(missing_docs, clippy::missing_docs_in_private_items)]
#[derive(Subcommand)]
pub enum WikiCmd {
    /// Make the catalog of the documents (md, txt, rst, adoc) under a folder: no model, nothing is sent anywhere
    Catalog {
        /// The folder (default: the project)
        #[arg(long)]
        dir: Option<PathBuf>,
    },
    /// What changed since the last catalog: added, modified, renamed, removed
    Changes {
        /// The folder (default: the project)
        #[arg(long)]
        dir: Option<PathBuf>,
    },
    /// Search the documents (or, with --pages, the distilled pages) for lines that hold every word; case and diacritics do not matter
    Search {
        #[arg(required = true)]
        words: Vec<String>,
        #[arg(long)]
        pages: bool,
        /// The folder to search (default: the project)
        #[arg(long)]
        dir: Option<PathBuf>,
    },
    /// Distill the new or changed documents into short pages; every sentence keeps a passage copied from the document, and a sentence whose passage is not there is dropped. Calls a model: shows the plan, `--yes` goes ahead
    Distill {
        #[arg(long)]
        yes: bool,
        /// Most documents to turn into pages in one run
        #[arg(long, default_value_t = 5)]
        max_pages: usize,
        /// Most the run may spend, in US dollars
        #[arg(long, default_value_t = 0.30)]
        per_run: f64,
        /// The folder (default: the project)
        #[arg(long)]
        dir: Option<PathBuf>,
    },
    /// The pages and the document each came from
    Pages,
    /// Which page came from this document
    UsedBy { source: String },
    /// Take back the last distill run (a git revert in the pages' own repository)
    Undo,
}

/// The folder a wiki command works on: `--dir`, else the project, which must be a folder.
fn root_of(env: &Env, dir: &Option<PathBuf>) -> Result<PathBuf, KitError> {
    let root = dir.clone().unwrap_or_else(|| env.project_main.clone());
    if !root.is_dir() {
        return Err(KitError::User(format!(
            "{} is not a folder: nothing was changed",
            root.display()
        )));
    }
    Ok(root)
}

/// Runs one `wiki` command: catalog, changes, search, distill, pages, used-by or undo.
pub fn run_wiki(cli: &Cli, c: &WikiCmd) -> R {
    let env = Env::detect_for(cli.harness())?;
    match c {
        WikiCmd::Catalog { dir } => {
            let cat = wiki::scan(&env, &root_of(&env, dir)?)?;
            wiki::save_catalog(&env, &cat)?;
            if cli.json {
                println!("{}", serde_json::to_string_pretty(&cat).expect("json"));
            } else {
                for e in &cat.entries {
                    println!("{:>4}  {}  {}", e.id, e.path, e.title);
                }
                eprintln!(
                    "{} document(s) cataloged in {}",
                    cat.entries.len(),
                    wiki::wiki_dir(&env).display()
                );
            }
            Ok(())
        }
        WikiCmd::Changes { dir } => {
            let old = wiki::load_catalog(&env).ok_or_else(|| {
                KitError::User("no catalog yet: run `kanban-kit wiki catalog` first".into())
            })?;
            let new = wiki::scan(&env, &root_of(&env, dir)?)?;
            let ch = wiki::changes(&old, &new);
            if cli.json {
                println!(
                    "{}",
                    json!({"added": ch.added, "modified": ch.modified, "removed": ch.removed,
                    "renamed": ch.renamed.iter().map(|(a, b)| json!({"from": a, "to": b})).collect::<Vec<_>>()})
                );
            } else {
                for p in &ch.added {
                    println!("added     {p}");
                }
                for p in &ch.modified {
                    println!("modified  {p}");
                }
                for (a, b) in &ch.renamed {
                    println!("renamed   {a} -> {b}");
                }
                for p in &ch.removed {
                    println!("removed   {p}");
                }
                if ch == wiki::Changes::default() {
                    println!("nothing changed since the last catalog");
                }
            }
            Ok(())
        }
        WikiCmd::Search { words, pages, dir } => {
            let mut hits = if *pages {
                wiki::search(&wiki::wiki_dir(&env), &wiki::page_files(&env), words, 201)
            } else {
                let root = root_of(&env, dir)?;
                let cat = wiki::scan(&env, &root)?;
                let files: Vec<String> = cat.entries.iter().map(|e| e.path.clone()).collect();
                wiki::search(&root, &files, words, 201)
            };
            let more = hits.len() > 200;
            hits.truncate(200);
            if cli.json {
                println!(
                    "{}",
                    serde_json::to_string_pretty(
                        &hits
                            .iter()
                            .map(|h| json!({"path": h.path, "line": h.line, "text": h.text}))
                            .collect::<Vec<_>>()
                    )
                    .expect("json")
                );
            } else {
                for h in &hits {
                    println!("{}:{}: {}", h.path, h.line, h.text);
                }
                if hits.is_empty() {
                    eprintln!("no line holds all of: {}", words.join(" "));
                }
                if more {
                    eprintln!("only the first 200 lines are shown: use more words");
                }
            }
            Ok(())
        }
        WikiCmd::Distill {
            yes,
            max_pages,
            per_run,
            dir,
        } => {
            let root = root_of(&env, dir)?;
            if *max_pages == 0 {
                return Err(KitError::User("--max-pages must be at least 1".into()));
            }
            let cat = wiki::scan(&env, &root)?;
            let idx = wiki::load_index(&env);
            let todo = cat
                .entries
                .iter()
                .filter(|e| {
                    idx.get(&e.path).and_then(|v| v["sha"].as_str()) != Some(e.sha.as_str())
                })
                .count();
            if cli.json && (!*yes || cli.dry_run) {
                println!(
                    "{}",
                    json!({"documents": cat.entries.len(), "to_distill": todo, "max_pages": max_pages,
                    "per_run_usd": per_run, "started": false})
                );
                return if *yes || cli.dry_run {
                    Ok(())
                } else {
                    Err(KitError::User("not started: add --yes".into()))
                };
            }
            if !*yes || cli.dry_run {
                println!(
                    "{todo} new or changed document(s) of {}; at most {max_pages} become pages, one model call each (plus one call to choose when there are more than {max_pages}); the run stops at ${per_run:.2}. The document text goes to the model (secret-shaped strings are masked first). `--yes` goes ahead.",
                    cat.entries.len()
                );
                return if *yes || cli.dry_run {
                    Ok(())
                } else {
                    Err(KitError::User("not started: add --yes".into()))
                };
            }
            let default_model = match cli.harness() {
                kit_core::paths::Harness::Claude => "haiku",
                kit_core::paths::Harness::Antigravity => "flash_lite",
            };
            let o = DistillOpts {
                max_pages: *max_pages,
                per_run_usd: *per_run,
                choose_model: default_model.into(),
                model: default_model.into(),
            };
            let r = wiki::distill(
                &env,
                &root,
                &o,
                &kit_core::runner::binary_for(cli.harness()),
            )?;
            if cli.json {
                println!(
                    "{}",
                    json!({"pages_written": r.pages_written, "kept": r.kept, "dropped": r.dropped,
                    "refused_ids": r.rejected_ids, "renamed": r.renamed, "removed": r.removed,
                    "calls": r.calls, "cost_usd": r.cost, "estimated": r.estimated,
                    "stopped": r.stopped, "failed": r.failed, "notes": r.notes})
                );
            } else {
                println!(
                    "{} page(s) written, {} sentence(s) kept, {} dropped (no passage, too short, or not in the document); {} id(s) refused; {} call(s), ${:.4}{}",
                    r.pages_written.len(), r.kept, r.dropped, r.rejected_ids, r.calls, r.cost,
                    if r.estimated { " (estimate: the model program gave no cost)" } else { "" }
                );
                if r.renamed + r.removed > 0 {
                    println!(
                        "{} page(s) followed a renamed document, {} removed with their document",
                        r.renamed, r.removed
                    );
                }
                for n in &r.notes {
                    println!("note: {n}");
                }
                if let Some(s) = &r.stopped {
                    println!("stopped: {s}");
                }
            }
            if r.failed {
                return Err(KitError::Io(format!(
                    "the model call failed and the run was stopped: {}",
                    r.stopped.as_deref().unwrap_or("see above")
                )));
            }
            Ok(())
        }
        WikiCmd::Pages => {
            let pages = wiki::page_map(&env);
            if cli.json {
                println!(
                    "{}",
                    serde_json::to_string_pretty(
                        &pages
                            .iter()
                            .map(|(s, p)| json!({"source": s, "page": p}))
                            .collect::<Vec<_>>()
                    )
                    .expect("json")
                );
            } else {
                for (src, page) in &pages {
                    println!("{page}  <-  {src}");
                }
                if pages.is_empty() {
                    println!("no pages yet: `kanban-kit wiki distill`");
                }
            }
            Ok(())
        }
        WikiCmd::UsedBy { source } => {
            match wiki::page_map(&env)
                .into_iter()
                .find(|(s, _)| s == source)
                .map(|(_, p)| p)
            {
                Some(page) => {
                    if cli.json {
                        println!("{}", json!({"source": source, "page": page}));
                    } else {
                        println!("{page}");
                    }
                    Ok(())
                }
                None => Err(KitError::User(format!(
                    "no page came from {source:?}: `kanban-kit wiki pages` lists them"
                ))),
            }
        }
        WikiCmd::Undo => {
            let m = wiki::undo(&env)?;
            if cli.json {
                println!("{}", json!({"undone": m}));
            } else {
                println!("{m}");
            }
            Ok(())
        }
    }
}
