//! Kleine opdrachtregel om de git-laag te proberen:
//!
//!     tak status   [pad]
//!     tak branches [pad]
//!     tak log      [pad] [aantal]
//!
//!     tak [-C pad] fetch
//!     tak [-C pad] pull                      alleen fast-forward
//!     tak [-C pad] push                      nooit met force
//!     tak [-C pad] stage   <bestanden…|--all>
//!     tak [-C pad] unstage <bestanden…|--all>
//!     tak [-C pad] commit -m <bericht> [--push]
//!     tak [-C pad] switch <branch>
//!
//!     tak account list
//!     tak account add <naam> --name <naam in commits> --email <e-mail> --provider <github|azure|other>
//!                            [--ssh-key <pad>] [--username <gebruikersnaam>]
//!     tak account remove <naam>
//!     tak account use <naam> [pad]     koppel een repository aan een account
//!     tak account show [pad]           welk account hoort bij deze repository
//!     tak account clear [pad]          maak de koppeling ongedaan

use std::process::ExitCode;

use std::path::PathBuf;

use tak::accounts::{suggest, Account, AccountStore, Provider};
use tak::git::{BranchKind, ChangeKind, PullOutcome, Repo, Tracking};

type CliResult = Result<(), Box<dyn std::error::Error>>;

const USAGE: &str = "gebruik: tak <status|branches|log> [pad] [aantal]\n         tak [-C pad] <fetch|pull|push|stage|unstage|commit|switch> ...\n         tak account <list|add|remove|use|show|clear> ...";

fn main() -> ExitCode {
    let mut args: Vec<String> = std::env::args().skip(1).collect();
    // `-C <pad>` vooraan kiest de repository, net als bij git.
    let mut dir: Option<String> = None;
    if args.first().map(String::as_str) == Some("-C") && args.len() >= 2 {
        dir = Some(args.remove(1));
        args.remove(0);
    }
    let command = args.first().map(String::as_str).unwrap_or("");
    // De leescommando's accepteren het pad ook als eerste argument.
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

fn status(path: &str) -> CliResult {
    let status = Repo::open(path)?.status()?;
    let branch = status.branch.as_deref().unwrap_or("(losse HEAD)");
    match &status.upstream {
        Some(up) => println!(
            "{branch} -> {up}  ({} vooruit, {} achter)",
            status.ahead, status.behind
        ),
        None => println!("{branch}  (geen upstream)"),
    }
    if status.is_clean() {
        println!("werkmap is schoon");
    }
    for c in &status.changes {
        if c.conflicted {
            println!("  CONFLICT           {}", c.path);
        } else {
            println!(
                "  gestaged: {:<15} werkmap: {:<17} {}",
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
            BranchKind::Local => "lokaal",
            BranchKind::Remote => "remote",
        };
        let stand = match (&b.kind, &b.tracking) {
            (BranchKind::Remote, _) => String::new(),
            (_, Tracking::None) => "geen upstream".to_string(),
            (_, Tracking::Gone) => "upstream verdwenen".to_string(),
            (
                _,
                Tracking::Counts {
                    ahead: 0,
                    behind: 0,
                },
            ) => "gelijk".to_string(),
            (_, Tracking::Counts { ahead, behind }) => format!("{ahead} vooruit, {behind} achter"),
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
        AccountStore::default_path().ok_or("geen configuratiemap gevonden; zet TAK_CONFIG")?;
    Ok(AccountStore::at(file))
}

/// Maakt van `~/.ssh/sleutel` of een relatief pad een volledig pad, zodat de
/// koppeling vanuit elke map blijft werken.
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
        text.push_str(&format!("  sleutel: {}", key.display()));
    }
    if let Some(user) = &a.username {
        text.push_str(&format!("  gebruiker: {user}"));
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
                println!("nog geen accounts; voeg er een toe met: tak account add");
            }
            for a in &accounts {
                println!("{}", describe(a));
            }
        }
        "add" => {
            let id = arg(1).ok_or("geef het account een naam, bijvoorbeeld: werk")?;
            let mut options = std::collections::HashMap::new();
            let mut rest = args[2..].iter();
            while let Some(flag) = rest.next() {
                let value = rest
                    .next()
                    .ok_or_else(|| format!("{flag} mist een waarde"))?;
                options.insert(flag.as_str(), value.as_str());
            }
            let mut take = |flag: &str| options.remove(flag);
            let provider =
                take("--provider").ok_or("--provider ontbreekt (github, azure of other)")?;
            let account = Account {
                id: id.to_string(),
                name: take("--name").ok_or("--name ontbreekt")?.to_string(),
                email: take("--email").ok_or("--email ontbreekt")?.to_string(),
                provider: Provider::parse(provider)
                    .ok_or("--provider moet github, azure of other zijn")?,
                ssh_key: take("--ssh-key").map(absolute),
                username: take("--username").map(String::from),
            };
            if let Some(unknown) = options.keys().next() {
                return Err(format!("onbekende optie: {unknown}").into());
            }
            store()?.save(&account)?;
            println!("opgeslagen: {}", describe(&account));
            for w in account.warnings() {
                println!("let op: {w}");
            }
        }
        "remove" => {
            let id = arg(1).ok_or("welk account moet weg?")?;
            store()?.remove(id)?;
            println!("verwijderd: {id}");
        }
        "use" => {
            let id = arg(1).ok_or("welk account wil je gebruiken?")?;
            let account = store()?.get(id)?;
            let repo = Repo::open(arg(2).unwrap_or("."))?;
            let warnings = repo.apply_account(&account)?;
            println!(
                "{} gebruikt nu account {}",
                repo.root().display(),
                account.id
            );
            println!(
                "commits komen op naam van {} <{}>",
                account.name, account.email
            );
            for w in warnings {
                println!("let op: {w}");
            }
        }
        "show" => {
            let repo = Repo::open(arg(1).unwrap_or("."))?;
            let accounts = store()?.list()?;
            match repo.account_id()? {
                Some(id) => match accounts.iter().find(|a| a.id == id) {
                    Some(a) => println!("account: {}", describe(a)),
                    None => println!("account: {id} (bestaat niet meer in je accounts)"),
                },
                None => println!("account: niet gekoppeld"),
            }
            let identity = repo.identity()?;
            println!(
                "commits komen op naam van {} <{}>",
                identity.name.as_deref().unwrap_or("(geen naam ingesteld)"),
                identity.email.as_deref().unwrap_or("geen e-mail ingesteld")
            );
            if repo.account_id()?.is_none() {
                let remotes = repo.remote_urls()?;
                let fitting = suggest(&accounts, &remotes);
                if !fitting.is_empty() {
                    let names: Vec<&str> = fitting.iter().map(|a| a.id.as_str()).collect();
                    println!("past bij de remote: {}", names.join(", "));
                }
            }
        }
        "clear" => {
            let repo = Repo::open(arg(1).unwrap_or("."))?;
            if repo.clear_account()? {
                println!("koppeling verwijderd");
            } else {
                println!("deze repository was niet gekoppeld; er is niets gewijzigd");
            }
        }
        _ => return Err(USAGE.into()),
    }
    Ok(())
}

fn report_push(repo: &Repo) -> CliResult {
    match repo.push()? {
        Some(upstream) => println!("gepusht; upstream ingesteld op {upstream}"),
        None => println!("gepusht"),
    }
    Ok(())
}

fn write(path: &str, command: &str, args: &[String]) -> CliResult {
    let repo = Repo::open(path)?;
    let files: Vec<&str> = args.iter().map(String::as_str).collect();
    match command {
        "fetch" => {
            repo.fetch()?;
            println!("opgehaald");
        }
        "pull" => match repo.pull()? {
            PullOutcome::UpToDate => println!("al bij"),
            PullOutcome::FastForwarded { commits } => println!("{commits} commits binnengehaald"),
            PullOutcome::Diverged { ahead, behind } => {
                println!("niets gewijzigd: je branch is {ahead} vooruit en {behind} achter");
                println!("kies zelf: rebasen of mergen (bijvoorbeeld in lazygit)");
            }
        },
        "push" => report_push(&repo)?,
        "stage" | "unstage" => {
            let all = files == ["--all"];
            if files.is_empty() {
                return Err("geef bestanden op, of --all".into());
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
            println!("{staged} bestanden gestaged");
        }
        "commit" => {
            let mut message = None;
            let mut push = false;
            let mut rest = files.iter();
            while let Some(arg) = rest.next() {
                match *arg {
                    "-m" => message = Some(*rest.next().ok_or("-m mist een bericht")?),
                    "--push" => push = true,
                    other => return Err(format!("onbekende optie: {other}").into()),
                }
            }
            let id = repo.commit(message.ok_or("geef een bericht op met -m")?)?;
            println!("commit {} gemaakt", &id[..7]);
            if push {
                report_push(&repo)?;
            }
        }
        "switch" => {
            let name = files.first().ok_or("naar welke branch?")?;
            println!("nu op {}", repo.switch(name)?);
        }
        _ => return Err(USAGE.into()),
    }
    Ok(())
}
