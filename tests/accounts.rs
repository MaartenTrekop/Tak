//! Draait de accountlaag tegen een echt accountbestand en een echte repository.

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

fn werk() -> Account {
    Account {
        id: "werk".into(),
        name: "Test van Werk".into(),
        email: "test@werk.invalid".into(),
        provider: Provider::AzureDevOps,
        ssh_key: None,
        username: Some("test@werk.invalid".into()),
    }
}

fn prive() -> Account {
    Account {
        id: "prive".into(),
        name: "Test Privé".into(),
        email: "test@prive.invalid".into(),
        provider: Provider::GitHub,
        ssh_key: None,
        username: None,
    }
}

#[test]
fn opslaan_lezen_wijzigen_en_verwijderen() {
    let t = Temp::new("store");
    let store = AccountStore::at(t.dir.join("sub").join("accounts"));
    assert!(
        store.list().unwrap().is_empty(),
        "een ontbrekend bestand is een lege lijst"
    );

    store.save(&werk()).unwrap();
    store.save(&prive()).unwrap();
    let all = store.list().unwrap();
    assert_eq!(
        all,
        vec![prive(), werk()],
        "gesorteerd op naam, alle velden behouden"
    );

    // Overschrijven: de gebruikersnaam verdwijnt, er komt een sleutel bij.
    let mut changed = werk();
    changed.username = None;
    changed.ssh_key = Some(t.dir.join("id met spatie"));
    store.save(&changed).unwrap();
    assert_eq!(store.get("werk").unwrap(), changed);
    assert_eq!(store.list().unwrap().len(), 2);

    store.remove("werk").unwrap();
    assert_eq!(store.list().unwrap(), vec![prive()]);
    assert!(matches!(store.get("werk"), Err(AccountError::Unknown(_))));
    assert!(matches!(
        store.remove("werk"),
        Err(AccountError::Unknown(_))
    ));
}

#[test]
fn ongeldig_account_wordt_niet_opgeslagen() {
    let t = Temp::new("ongeldig");
    let store = AccountStore::at(t.dir.join("accounts"));
    let mut bad = werk();
    bad.email = "x@y.invalid\n[user]\nname = ander".into();
    assert!(matches!(store.save(&bad), Err(AccountError::Invalid(_))));
    assert!(!store.file().exists());
}

#[test]
fn koppelen_wisselen_en_ontkoppelen() {
    let t = Temp::new("koppel");
    git(&t.dir, &["init", "-q", "-b", "main"]);
    git(
        &t.dir,
        &["remote", "add", "origin", "git@github.com:naam/repo.git"],
    );
    let repo = Repo::open(&t.dir).unwrap();

    assert_eq!(repo.account_id().unwrap(), None);
    assert!(!repo.clear_account().unwrap(), "niets te ontkoppelen");

    let accounts = vec![prive(), werk()];
    let fitting = suggest(&accounts, &repo.remote_urls().unwrap());
    assert_eq!(fitting.len(), 1);
    assert_eq!(fitting[0].id, "prive");

    // Koppelen aan werk, met een sleutelpad dat een spatie en een aanhalingsteken bevat.
    let key = t.dir.join("id o'werk");
    std::fs::write(&key, "geen echte sleutel").unwrap();
    let mut w = werk();
    w.ssh_key = Some(key.clone());
    let warnings = repo.apply_account(&w).unwrap();
    assert!(
        warnings.is_empty(),
        "sleutel bestaat en er is geen .pub om te controleren"
    );
    assert_eq!(repo.account_id().unwrap().as_deref(), Some("werk"));
    assert_eq!(
        git(&t.dir, &["config", "--local", "user.email"]),
        "test@werk.invalid"
    );
    assert_eq!(
        git(&t.dir, &["config", "--local", "credential.username"]),
        "test@werk.invalid"
    );
    let ssh = git(&t.dir, &["config", "--local", "core.sshCommand"]);
    assert!(
        ssh.starts_with("ssh -i '") && ssh.ends_with("' -o IdentitiesOnly=yes"),
        "{ssh}"
    );

    // Een commit komt nu op naam van het werkaccount.
    std::fs::write(t.dir.join("a.txt"), "x").unwrap();
    git(&t.dir, &["add", "."]);
    git(
        &t.dir,
        &["-c", "commit.gpgsign=false", "commit", "-q", "-m", "test"],
    );
    assert_eq!(
        git(&t.dir, &["log", "-1", "--format=%an <%ae>"]),
        "Test van Werk <test@werk.invalid>"
    );

    // Wisselen naar privé: sleutel en gebruikersnaam van werk moeten weg zijn.
    repo.apply_account(&prive()).unwrap();
    assert_eq!(repo.account_id().unwrap().as_deref(), Some("prive"));
    let identity = repo.identity().unwrap();
    assert_eq!(identity.email.as_deref(), Some("test@prive.invalid"));
    let local = git(&t.dir, &["config", "--local", "--list"]);
    assert!(!local.contains("sshcommand"), "{local}");
    assert!(!local.contains("credential.username"), "{local}");

    // Ontkoppelen haalt alles weg wat Tak heeft gezet en laat de remote staan.
    assert!(repo.clear_account().unwrap());
    let local = git(&t.dir, &["config", "--local", "--list"]);
    assert!(
        !local.contains("user.email") && !local.contains("tak.account"),
        "{local}"
    );
    assert!(local.contains("remote.origin.url"));
}

#[test]
fn waarschuwt_bij_ontbrekende_sleutel_en_bij_azure_zonder_rsa() {
    let t = Temp::new("sleutel");
    let mut w = werk();
    w.ssh_key = Some(t.dir.join("bestaat-niet"));
    assert_eq!(
        w.warnings(),
        vec![Warning::KeyMissing(t.dir.join("bestaat-niet"))]
    );

    let key = t.dir.join("id_werk");
    std::fs::write(&key, "geen echte sleutel").unwrap();
    std::fs::write(t.dir.join("id_werk.pub"), "ssh-ed25519 AAAA test\n").unwrap();
    w.ssh_key = Some(key.clone());
    assert_eq!(
        w.warnings(),
        vec![Warning::AzureNeedsRsa {
            found: "ssh-ed25519".into()
        }]
    );

    std::fs::write(t.dir.join("id_werk.pub"), "ssh-rsa AAAA test\n").unwrap();
    assert!(w.warnings().is_empty());

    // Voor GitHub is elk sleuteltype goed.
    std::fs::write(t.dir.join("id_werk.pub"), "ssh-ed25519 AAAA test\n").unwrap();
    let mut p = prive();
    p.ssh_key = Some(key);
    assert!(p.warnings().is_empty());
}

#[test]
fn koppelen_bij_openen_kiest_het_juiste_account() {
    let accounts = vec![werk(), prive()];
    let github = vec![(
        "origin".to_string(),
        "git@github.com:naam/repo.git".to_string(),
    )];
    let id = |a: Option<&Account>| a.map(|a| a.id.clone());
    // Al gekoppeld aan een bestaand account: niets doen.
    assert_eq!(
        id(link_target(&accounts, Some("werk"), &github, None, None)),
        None
    );
    // Gekoppeld aan een account dat niet meer bestaat: opnieuw kiezen.
    assert_eq!(
        id(link_target(&accounts, Some("weg"), &github, None, None)),
        Some(prive().id)
    );
    // Gevraagd account gaat voor de remote.
    assert_eq!(
        id(link_target(&accounts, None, &github, Some("werk"), None)),
        Some(werk().id)
    );
    // Zonder vraag: het enige account dat bij de remote past.
    assert_eq!(
        id(link_target(&accounts, None, &github, None, Some("werk"))),
        Some(prive().id)
    );
    // Geen herkenbare remote: het actieve account, anders het eerste.
    assert_eq!(
        id(link_target(&accounts, None, &[], None, Some("prive"))),
        Some(prive().id)
    );
    assert_eq!(
        id(link_target(&accounts, None, &[], Some("onbekend"), None)),
        Some(werk().id)
    );
    assert_eq!(id(link_target(&[], None, &github, None, None)), None);
    // Voorstellen alleen voor een repository zonder koppeling.
    assert_eq!(suggested_ids(&accounts, None, &github), vec![prive().id]);
    assert!(suggested_ids(&accounts, Some("werk"), &github).is_empty());
}
