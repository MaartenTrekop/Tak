//! Runs the account layer against a real account file and a real repository.

use std::path::{Path, PathBuf};
use std::process::Command;

use tak::accounts::{
    link_target, suggest, suggested_ids, Account, AccountError, AccountStore, Provider, Warning,
};
use tak::git::Repo;

struct Temp {
    dir: PathBuf,
}

impl Temp {
    fn new(name: &str) -> Temp {
        let dir = std::env::temp_dir().join(format!("tak-accounts-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        Temp { dir }
    }
}

impl Drop for Temp {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.dir);
    }
}

fn git(dir: &Path, args: &[&str]) -> String {
    let out = Command::new("git")
        .arg("-C")
        .arg(dir)
        .args(args)
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "git {args:?}: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    String::from_utf8_lossy(&out.stdout).trim().to_string()
}

fn work() -> Account {
    Account {
        id: "work".into(),
        name: "Test at Work".into(),
        email: "test@work.invalid".into(),
        provider: Provider::AzureDevOps,
        ssh_key: None,
        username: Some("test@work.invalid".into()),
    }
}

fn personal() -> Account {
    Account {
        id: "personal".into(),
        name: "Test Personal".into(),
        email: "test@personal.invalid".into(),
        provider: Provider::GitHub,
        ssh_key: None,
        username: None,
    }
}

#[test]
fn save_read_update_and_delete() {
    let t = Temp::new("store");
    let store = AccountStore::at(t.dir.join("sub").join("accounts"));
    assert!(
        store.list().unwrap().is_empty(),
        "a missing file is an empty list"
    );

    store.save(&work()).unwrap();
    store.save(&personal()).unwrap();
    let all = store.list().unwrap();
    assert_eq!(
        all,
        vec![personal(), work()],
        "sorted by name, all fields kept"
    );

    // Overwrite: the username disappears, a key is added.
    let mut changed = work();
    changed.username = None;
    changed.ssh_key = Some(t.dir.join("id with space"));
    store.save(&changed).unwrap();
    assert_eq!(store.get("work").unwrap(), changed);
    assert_eq!(store.list().unwrap().len(), 2);

    store.remove("work").unwrap();
    assert_eq!(store.list().unwrap(), vec![personal()]);
    assert!(matches!(store.get("work"), Err(AccountError::Unknown(_))));
    assert!(matches!(
        store.remove("work"),
        Err(AccountError::Unknown(_))
    ));
}

#[test]
fn invalid_account_is_not_saved() {
    let t = Temp::new("invalid");
    let store = AccountStore::at(t.dir.join("accounts"));
    let mut bad = work();
    bad.email = "x@y.invalid\n[user]\nname = other".into();
    assert!(matches!(store.save(&bad), Err(AccountError::Invalid(_))));
    assert!(!store.file().exists());
}

#[test]
fn link_switch_and_unlink() {
    let t = Temp::new("link");
    git(&t.dir, &["init", "-q", "-b", "main"]);
    git(
        &t.dir,
        &["remote", "add", "origin", "git@github.com:user/repo.git"],
    );
    let repo = Repo::open(&t.dir).unwrap();

    assert_eq!(repo.account_id().unwrap(), None);
    assert!(!repo.clear_account().unwrap(), "nothing to unlink");

    let accounts = vec![personal(), work()];
    let fitting = suggest(&accounts, &repo.remote_urls().unwrap());
    assert_eq!(fitting.len(), 1);
    assert_eq!(fitting[0].id, "personal");

    // Link to work, with a key path containing a space and a quote.
    let key = t.dir.join("id o'work");
    std::fs::write(&key, "not a real key").unwrap();
    let mut w = work();
    w.ssh_key = Some(key.clone());
    let warnings = repo.apply_account(&w).unwrap();
    assert!(
        warnings.is_empty(),
        "key exists and there is no .pub to check"
    );
    assert_eq!(repo.account_id().unwrap().as_deref(), Some("work"));
    assert_eq!(
        git(&t.dir, &["config", "--local", "user.email"]),
        "test@work.invalid"
    );
    assert_eq!(
        git(&t.dir, &["config", "--local", "credential.username"]),
        "test@work.invalid"
    );
    let ssh = git(&t.dir, &["config", "--local", "core.sshCommand"]);
    assert!(
        ssh.starts_with("ssh -i '") && ssh.ends_with("' -o IdentitiesOnly=yes"),
        "{ssh}"
    );

    // A commit is now made in the name of the work account.
    std::fs::write(t.dir.join("a.txt"), "x").unwrap();
    git(&t.dir, &["add", "."]);
    git(
        &t.dir,
        &["-c", "commit.gpgsign=false", "commit", "-q", "-m", "test"],
    );
    assert_eq!(
        git(&t.dir, &["log", "-1", "--format=%an <%ae>"]),
        "Test at Work <test@work.invalid>"
    );

    // Switch to personal: key and username of work must be gone.
    repo.apply_account(&personal()).unwrap();
    assert_eq!(repo.account_id().unwrap().as_deref(), Some("personal"));
    let identity = repo.identity().unwrap();
    assert_eq!(identity.email.as_deref(), Some("test@personal.invalid"));
    let local = git(&t.dir, &["config", "--local", "--list"]);
    assert!(!local.contains("sshcommand"), "{local}");
    assert!(!local.contains("credential.username"), "{local}");

    // Unlinking removes everything Tak set and leaves the remote in place.
    assert!(repo.clear_account().unwrap());
    let local = git(&t.dir, &["config", "--local", "--list"]);
    assert!(
        !local.contains("user.email") && !local.contains("tak.account"),
        "{local}"
    );
    assert!(local.contains("remote.origin.url"));
}

#[test]
fn warns_on_missing_key_and_azure_without_rsa() {
    let t = Temp::new("key");
    let mut w = work();
    w.ssh_key = Some(t.dir.join("does-not-exist"));
    assert_eq!(
        w.warnings(),
        vec![Warning::KeyMissing(t.dir.join("does-not-exist"))]
    );

    let key = t.dir.join("id_work");
    std::fs::write(&key, "not a real key").unwrap();
    std::fs::write(t.dir.join("id_work.pub"), "ssh-ed25519 AAAA test\n").unwrap();
    w.ssh_key = Some(key.clone());
    assert_eq!(
        w.warnings(),
        vec![Warning::AzureNeedsRsa {
            found: "ssh-ed25519".into()
        }]
    );

    std::fs::write(t.dir.join("id_work.pub"), "ssh-rsa AAAA test\n").unwrap();
    assert!(w.warnings().is_empty());

    // For GitHub any key type is fine.
    std::fs::write(t.dir.join("id_work.pub"), "ssh-ed25519 AAAA test\n").unwrap();
    let mut p = personal();
    p.ssh_key = Some(key);
    assert!(p.warnings().is_empty());
}

#[test]
fn linking_on_open_picks_the_right_account() {
    let accounts = vec![work(), personal()];
    let github = vec![(
        "origin".to_string(),
        "git@github.com:user/repo.git".to_string(),
    )];
    let id = |a: Option<&Account>| a.map(|a| a.id.clone());
    // Already linked to an existing account: do nothing.
    assert_eq!(
        id(link_target(&accounts, Some("work"), &github, None, None)),
        None
    );
    // Linked to an account that no longer exists: pick again.
    assert_eq!(
        id(link_target(&accounts, Some("gone"), &github, None, None)),
        Some(personal().id)
    );
    // The requested account wins over the remote.
    assert_eq!(
        id(link_target(&accounts, None, &github, Some("work"), None)),
        Some(work().id)
    );
    // Without a request: the only account that matches the remote.
    assert_eq!(
        id(link_target(&accounts, None, &github, None, Some("work"))),
        Some(personal().id)
    );
    // No recognisable remote: the active account, otherwise the first.
    assert_eq!(
        id(link_target(&accounts, None, &[], None, Some("personal"))),
        Some(personal().id)
    );
    assert_eq!(
        id(link_target(&accounts, None, &[], Some("unknown"), None)),
        Some(work().id)
    );
    assert_eq!(id(link_target(&[], None, &github, None, None)), None);
    // Suggestions only for a repository without a link.
    assert_eq!(suggested_ids(&accounts, None, &github), vec![personal().id]);
    assert!(suggested_ids(&accounts, Some("work"), &github).is_empty());
}
