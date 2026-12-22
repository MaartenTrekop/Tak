//! Small command line to try out the git layer:
//!
//!     tak status   [path]
//!     tak branches [path]
//!     tak log      [path] [count]
//!
//!     tak [-C path] fetch
//!     tak [-C path] pull                      fast-forward, or merge when diverged
//!     tak [-C path] push                      never with force
//!     tak [-C path] stage   <files…|--all>
//!     tak [-C path] unstage <files…|--all>
//!     tak [-C path] commit -m <message> [--push]
//!     tak [-C path] switch <branch>
//!
//!     tak account list
//!     tak account add <name> --name <name in commits> --email <email> --provider <github|azure|other>
//!                            [--ssh-key <path>] [--username <username>]
//!     tak account remove <name>
//!     tak account use <name> [path]    link a repository to an account
//!     tak account show [path]          which account belongs to this repository
//!     tak account clear [path]         remove the link

use std::process::ExitCode;

use std::path::PathBuf;

use tak::accounts::{suggest, Account, AccountStore, Provider};
use tak::git::{BranchKind, ChangeKind, PullOutcome, Repo, Tracking};

type CliResult = Result<(), Box<dyn std::error::Error>>;

const USAGE: &str = "usage: tak <status|branches|log> [path] [count]\n       tak [-C path] <fetch|pull|push|stage|unstage|commit|switch> ...\n       tak account <list|add|remove|use|show|clear> ...";

fn main() -> ExitCode {
    let mut args: Vec<String> = std::env::args().skip(1).collect();
    // A leading `-C <path>` picks the repository, just like git.
    let mut dir: Option<String> = None;
    if args.first().map(String::as_str) == Some("-C") && args.len() >= 2 {
        dir = Some(args.remove(1));
        args.remove(0);
    }
    let command = args.first().map(String::as_str).unwrap_or("");
    // The read commands also accept the path as the first argument.
    let positional = if dir.is_some() { 1 } else { 2 };
    let path = dir
        .as_deref()
        .or(args.get(1).map(String::as_str))
        .unwrap_or(".");

    let result = match command {
        "status" => status(path),
        "branches" => branches(path),
        "log" => {
            let limit = args
                .get(positional)
                .and_then(|n| n.parse().ok())
                .unwrap_or(20);
            log(path, limit)
        }
        "account" => account(&args[1..]),
        "fetch" | "pull" | "push" | "stage" | "unstage" | "commit" | "switch" => {
            write(dir.as_deref().unwrap_or("."), command, &args[1..])
        }
        _ => {
            eprintln!("{USAGE}");
            return ExitCode::from(2);
        }
    };

    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("error: {e}");
            ExitCode::FAILURE
        }
    }
}

fn label(kind: Option<ChangeKind>) -> &'static str {
    match kind {
        Some(ChangeKind::Added) => "new",
        Some(ChangeKind::Modified) => "modified",
        Some(ChangeKind::Deleted) => "deleted",
        Some(ChangeKind::Renamed) => "renamed",
        Some(ChangeKind::Copied) => "copied",
        Some(ChangeKind::TypeChanged) => "type changed",
        Some(ChangeKind::Untracked) => "untracked",
        None => "-",
    }
}

fn status(path: &str) -> CliResult {
    let status = Repo::open(path)?.status()?;
    let branch = status.branch.as_deref().unwrap_or("(detached HEAD)");
    match &status.upstream {
        Some(up) => println!(
            "{branch} -> {up}  ({} ahead, {} behind)",
            status.ahead, status.behind
        ),
        None => println!("{branch}  (no upstream)"),
    }
    if status.is_clean() {
        println!("working tree is clean");
    }
    for c in &status.changes {
        if c.conflicted {
            println!("  CONFLICT           {}", c.path);
        } else {
            println!(
                "  staged: {:<13} worktree: {:<13} {}",
                label(c.staged),
                label(c.unstaged),
                c.path
            );
        }
    }
    Ok(())
}

fn branches(path: &str) -> CliResult {
    for b in Repo::open(path)?.branches()? {
        let kind = match b.kind {
            BranchKind::Local => "local ",
            BranchKind::Remote => "remote",
        };
        let stand = match (&b.kind, &b.tracking) {
            (BranchKind::Remote, _) => String::new(),
            (_, Tracking::None) => "no upstream".to_string(),
            (_, Tracking::Gone) => "upstream gone".to_string(),
            (
                _,
                Tracking::Counts {
                    ahead: 0,
                    behind: 0,
                },
            ) => "up to date".to_string(),
            (_, Tracking::Counts { ahead, behind }) => format!("{ahead} ahead, {behind} behind"),
        };
        let head = if b.is_head { "*" } else { " " };
        println!("{head} {kind}  {:<32} {stand}", b.name);
    }
    Ok(())
}

fn log(path: &str, limit: usize) -> CliResult {
    for c in Repo::open(path)?.log(limit)? {
        let mut labels: Vec<String> = Vec::new();
        if c.is_head {
            labels.push("HEAD".into());
        }
        labels.extend(c.branches.iter().cloned());
        labels.extend(c.tags.iter().map(|t| format!("tag:{t}")));
        let labels = if labels.is_empty() {
            String::new()
        } else {
            format!(" [{}]", labels.join(", "))
        };
        println!("{}  {}{labels}  ({})", c.short_id(), c.subject, c.author);
    }
    Ok(())
}

fn store() -> Result<AccountStore, Box<dyn std::error::Error>> {
    let file =
        AccountStore::default_path().ok_or("no configuration folder found; set TAK_CONFIG")?;
    Ok(AccountStore::at(file))
}

/// Turns `~/.ssh/key` or a relative path into a full path, so the
/// link keeps working from any directory.
fn absolute(path: &str) -> PathBuf {
    if let Some(rest) = path.strip_prefix("~/") {
        if let Some(home) = std::env::var_os("HOME").or_else(|| std::env::var_os("USERPROFILE")) {
            return PathBuf::from(home).join(rest);
        }
    }
    let path = PathBuf::from(path);
    if path.is_absolute() {
        path
    } else {
        std::env::current_dir()
            .map(|d| d.join(&path))
            .unwrap_or(path)
    }
}

fn describe(a: &Account) -> String {
    let mut text = format!(
        "{:<10} {} <{}>  {}",
        a.id,
        a.name,
        a.email,
        a.provider.as_str()
    );
    if let Some(key) = &a.ssh_key {
        text.push_str(&format!("  key: {}", key.display()));
    }
    if let Some(user) = &a.username {
        text.push_str(&format!("  user: {user}"));
    }
    text
}

fn account(args: &[String]) -> CliResult {
    let sub = args.first().map(String::as_str).unwrap_or("");
    let arg = |i: usize| args.get(i).map(String::as_str);
    match sub {
        "list" => {
            let accounts = store()?.list()?;
            if accounts.is_empty() {
                println!("no accounts yet; add one with: tak account add");
            }
            for a in &accounts {
                println!("{}", describe(a));
            }
        }
        "add" => {
            let id = arg(1).ok_or("give the account a short name, for example: work")?;
            let mut options = std::collections::HashMap::new();
            let mut rest = args[2..].iter();
            while let Some(flag) = rest.next() {
                let value = rest.next().ok_or_else(|| format!("{flag} needs a value"))?;
                options.insert(flag.as_str(), value.as_str());
            }
            let mut take = |flag: &str| options.remove(flag);
            let provider =
                take("--provider").ok_or("--provider is missing (github, azure or other)")?;
            let account = Account {
                id: id.to_string(),
                name: take("--name").ok_or("--name is missing")?.to_string(),
                email: take("--email").ok_or("--email is missing")?.to_string(),
                provider: Provider::parse(provider)
                    .ok_or("--provider must be github, azure or other")?,
                ssh_key: take("--ssh-key").map(absolute),
                username: take("--username").map(String::from),
            };
            if let Some(unknown) = options.keys().next() {
                return Err(format!("unknown option: {unknown}").into());
            }
            store()?.save(&account)?;
            println!("saved: {}", describe(&account));
            for w in account.warnings() {
                println!("warning: {w}");
            }
        }
        "remove" => {
            let id = arg(1).ok_or("which account should be removed?")?;
            store()?.remove(id)?;
            println!("removed: {id}");
        }
        "use" => {
            let id = arg(1).ok_or("which account do you want to use?")?;
            let account = store()?.get(id)?;
            let repo = Repo::open(arg(2).unwrap_or("."))?;
            let warnings = repo.apply_account(&account)?;
            println!("{} now uses account {}", repo.root().display(), account.id);
            println!("commits are made as {} <{}>", account.name, account.email);
            for w in warnings {
                println!("warning: {w}");
            }
        }
        "show" => {
            let repo = Repo::open(arg(1).unwrap_or("."))?;
            let accounts = store()?.list()?;
            match repo.account_id()? {
                Some(id) => match accounts.iter().find(|a| a.id == id) {
                    Some(a) => println!("account: {}", describe(a)),
                    None => println!("account: {id} (no longer in your accounts)"),
                },
                None => println!("account: not linked"),
            }
            let identity = repo.identity()?;
            println!(
                "commits are made as {} <{}>",
                identity.name.as_deref().unwrap_or("(no name set)"),
                identity.email.as_deref().unwrap_or("no email set")
            );
            if repo.account_id()?.is_none() {
                let remotes = repo.remote_urls()?;
                let fitting = suggest(&accounts, &remotes);
                if !fitting.is_empty() {
                    let names: Vec<&str> = fitting.iter().map(|a| a.id.as_str()).collect();
                    println!("matches the remote: {}", names.join(", "));
                }
            }
        }
        "clear" => {
            let repo = Repo::open(arg(1).unwrap_or("."))?;
            if repo.clear_account()? {
                println!("account unlinked");
            } else {
                println!("this repository was not linked; nothing changed");
            }
        }
        _ => return Err(USAGE.into()),
    }
    Ok(())
}

fn report_push(repo: &Repo) -> CliResult {
    match repo.push()? {
        Some(upstream) => println!("pushed; upstream set to {upstream}"),
        None => println!("pushed"),
    }
    Ok(())
}

fn write(path: &str, command: &str, args: &[String]) -> CliResult {
    let repo = Repo::open(path)?;
    let files: Vec<&str> = args.iter().map(String::as_str).collect();
    match command {
        "fetch" => {
            let failed = repo.fetch()?;
            println!("fetched");
            for name in failed {
                println!("warning: {name} could not be reached");
            }
        }
        "pull" => match repo.pull()? {
            PullOutcome::UpToDate => println!("already up to date"),
            PullOutcome::FastForwarded { commits } => println!("pulled {commits} commits"),
            PullOutcome::Merged { ahead, behind } => {
                println!("pulled {behind} commits and merged them with your {ahead} local commits")
            }
            PullOutcome::Conflicts(files) => {
                println!("merging the upstream stopped on conflicts in:");
                for file in files {
                    println!("  {file}");
                }
                println!("resolve them, then continue or abort the merge");
            }
        },
        "push" => report_push(&repo)?,
        "stage" | "unstage" => {
            let all = files == ["--all"];
            if files.is_empty() {
                return Err("give one or more files, or --all".into());
            }
            match (command, all) {
                ("stage", true) => repo.stage_all()?,
                ("stage", false) => repo.stage(&files)?,
                (_, true) => repo.unstage_all()?,
                (_, false) => repo.unstage(&files)?,
            }
            let staged = repo
                .status()?
                .changes
                .iter()
                .filter(|c| c.staged.is_some())
                .count();
            println!("{staged} files staged");
        }
        "commit" => {
            let mut message = None;
            let mut push = false;
            let mut rest = files.iter();
            while let Some(arg) = rest.next() {
                match *arg {
                    "-m" => message = Some(*rest.next().ok_or("-m needs a message")?),
                    "--push" => push = true,
                    other => return Err(format!("unknown option: {other}").into()),
                }
            }
            let id = repo.commit(message.ok_or("give a message with -m")?)?;
            println!("created commit {}", &id[..7]);
            if push {
                report_push(&repo)?;
            }
        }
        "switch" => {
            let name = files.first().ok_or("which branch?")?;
            println!("now on {}", repo.switch(name)?);
        }
        _ => return Err(USAGE.into()),
    }
    Ok(())
}
