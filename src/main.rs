//! Kleine opdrachtregel om de git-laag te proberen:
//!
//!     tak status   [pad]
//!     tak branches [pad]
//!     tak log      [pad] [aantal]

use std::process::ExitCode;

use tak::git::{BranchKind, ChangeKind, Repo, Tracking};

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let command = args.first().map(String::as_str).unwrap_or("");
    let path = args.get(1).map(String::as_str).unwrap_or(".");

    let result = match command {
        "status" => status(path),
        "branches" => branches(path),
        "log" => {
            let limit = args.get(2).and_then(|n| n.parse().ok()).unwrap_or(20);
            log(path, limit)
        }
        _ => {
            eprintln!("gebruik: tak <status|branches|log> [pad] [aantal]");
            return ExitCode::from(2);
        }
    };

    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("fout: {e}");
            ExitCode::FAILURE
        }
    }
}

fn label(kind: Option<ChangeKind>) -> &'static str {
    match kind {
        Some(ChangeKind::Added) => "nieuw",
        Some(ChangeKind::Modified) => "gewijzigd",
        Some(ChangeKind::Deleted) => "verwijderd",
        Some(ChangeKind::Renamed) => "hernoemd",
        Some(ChangeKind::Copied) => "gekopieerd",
        Some(ChangeKind::TypeChanged) => "type gewijzigd",
        Some(ChangeKind::Untracked) => "onbekend bij git",
        None => "-",
    }
}

fn status(path: &str) -> tak::git::Result<()> {
    let status = Repo::open(path)?.status()?;
    let branch = status.branch.as_deref().unwrap_or("(losse HEAD)");
    match &status.upstream {
        Some(up) => println!("{branch} -> {up}  ({} vooruit, {} achter)", status.ahead, status.behind),
        None => println!("{branch}  (geen upstream)"),
    }
    if status.is_clean() {
        println!("werkmap is schoon");
    }
    for c in &status.changes {
        if c.conflicted {
            println!("  CONFLICT           {}", c.path);
        } else {
            println!("  gestaged: {:<15} werkmap: {:<17} {}", label(c.staged), label(c.unstaged), c.path);
        }
    }
    Ok(())
}

fn branches(path: &str) -> tak::git::Result<()> {
    for b in Repo::open(path)?.branches()? {
        let kind = match b.kind {
            BranchKind::Local => "lokaal",
            BranchKind::Remote => "remote",
        };
        let stand = match (&b.kind, &b.tracking) {
            (BranchKind::Remote, _) => String::new(),
            (_, Tracking::None) => "geen upstream".to_string(),
            (_, Tracking::Gone) => "upstream verdwenen".to_string(),
            (_, Tracking::Counts { ahead: 0, behind: 0 }) => "gelijk".to_string(),
            (_, Tracking::Counts { ahead, behind }) => format!("{ahead} vooruit, {behind} achter"),
        };
        let head = if b.is_head { "*" } else { " " };
        println!("{head} {kind}  {:<32} {stand}", b.name);
    }
    Ok(())
}

fn log(path: &str, limit: usize) -> tak::git::Result<()> {
    for c in Repo::open(path)?.log(limit)? {
        let mut labels: Vec<String> = Vec::new();
        if c.is_head {
            labels.push("HEAD".into());
        }
        labels.extend(c.branches.iter().cloned());
        labels.extend(c.tags.iter().map(|t| format!("tag:{t}")));
        let labels = if labels.is_empty() { String::new() } else { format!(" [{}]", labels.join(", ")) };
        println!("{}  {}{labels}  ({})", c.short_id(), c.subject, c.author);
    }
    Ok(())
}
