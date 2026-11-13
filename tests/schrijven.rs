//! Draait de schrijvende acties tegen een echte remote met twee klonen.

use std::path::{Path, PathBuf};
use std::process::Command;

use tak::git::{ChangeKind, GitError, PullOutcome, Refusal, Repo, Tracking};

struct Temp {
    dir: PathBuf,
}

impl Temp {
    fn new(name: &str) -> Temp {
        let dir = std::env::temp_dir().join(format!("tak-schrijven-{name}-{}", std::process::id()));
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

fn identity(dir: &Path) {
    git(dir, &["config", "user.name", "Test"]);
    git(dir, &["config", "user.email", "test@example.invalid"]);
    git(dir, &["config", "commit.gpgsign", "false"]);
}

fn write(dir: &Path, name: &str, text: &str) {
    std::fs::write(dir.join(name), text).unwrap();
}

/// Een kale remote met één commit op main, plus twee klonen: `ik` en `collega`.
fn setup(t: &Temp) -> (PathBuf, PathBuf) {
    let origin = t.dir.join("origin.git");
    git(
        &t.dir,
        &["init", "-q", "--bare", "-b", "main", "origin.git"],
    );
    let seed = t.dir.join("seed");
    git(&t.dir, &["init", "-q", "-b", "main", "seed"]);
    identity(&seed);
    write(&seed, "a.txt", "een\n");
    git(&seed, &["add", "."]);
    git(&seed, &["commit", "-q", "-m", "eerste commit"]);
    git(&seed, &["push", "-q", origin.to_str().unwrap(), "main"]);
    for name in ["ik", "collega"] {
        git(&t.dir, &["clone", "-q", origin.to_str().unwrap(), name]);
        identity(&t.dir.join(name));
    }
    (t.dir.join("ik"), t.dir.join("collega"))
}

fn commit_and_push(dir: &Path, file: &str, text: &str, message: &str) {
    write(dir, file, text);
    git(dir, &["add", "."]);
    git(dir, &["commit", "-q", "-m", message]);
    git(dir, &["push", "-q"]);
}

fn refused<T: std::fmt::Debug>(result: Result<T, GitError>) -> Refusal {
    match result {
        Err(GitError::Refused(reason)) => reason,
        other => panic!("verwachtte een weigering, kreeg {other:?}"),
    }
}

#[test]
fn stagen_unstagen_en_committen() {
    let t = Temp::new("commit");
    let (ik, _) = setup(&t);
    let repo = Repo::open(&ik).unwrap();

    assert_eq!(refused(repo.commit("leeg")), Refusal::NothingStaged);

    write(&ik, "a.txt", "een\ntwee\n");
    write(&ik, "b.txt", "nieuw\n");
    write(&ik, "[ab].txt", "bestand met blokhaken in de naam\n");

    // Blokhaken in de naam zijn één bestand, geen patroon dat ook a.txt en b.txt pakt.
    repo.stage(&["[ab].txt"]).unwrap();
    let staged = |repo: &Repo| -> Vec<String> {
        let mut v: Vec<String> = repo
            .status()
            .unwrap()
            .changes
            .into_iter()
            .filter(|c| c.staged.is_some())
            .map(|c| c.path)
            .collect();
        v.sort();
        v
    };
    assert_eq!(staged(&repo), vec!["[ab].txt"]);

    repo.stage(&["a.txt", "b.txt"]).unwrap();
    assert_eq!(staged(&repo), vec!["[ab].txt", "a.txt", "b.txt"]);

    // Unstagen laat de wijziging in de werkmap staan.
    repo.unstage(&["a.txt"]).unwrap();
    assert_eq!(staged(&repo), vec!["[ab].txt", "b.txt"]);
    let s = repo.status().unwrap();
    assert_eq!(
        s.changes
            .iter()
            .find(|c| c.path == "a.txt")
            .unwrap()
            .unstaged,
        Some(ChangeKind::Modified)
    );

    assert_eq!(refused(repo.commit("   ")), Refusal::EmptyMessage);
    let id = repo
        .commit("twee bestanden\n\nmet een tweede alinea")
        .unwrap();
    assert_eq!(id.len(), 40);
    assert_eq!(git(&ik, &["log", "-1", "--format=%s"]), "twee bestanden");
    assert_eq!(
        git(&ik, &["show", "--name-only", "--format=", "HEAD"]),
        "[ab].txt\nb.txt"
    );
    assert_eq!(staged(&repo), Vec::<String>::new());

    repo.stage_all().unwrap();
    assert_eq!(staged(&repo), vec!["a.txt"]);
    repo.unstage_all().unwrap();
    assert_eq!(staged(&repo), Vec::<String>::new());
    assert_eq!(
        std::fs::read_to_string(ik.join("a.txt")).unwrap(),
        "een\ntwee\n"
    );
}

#[test]
fn stagen_in_een_repository_zonder_commits() {
    let t = Temp::new("unborn");
    git(&t.dir, &["init", "-q", "-b", "main"]);
    identity(&t.dir);
    let repo = Repo::open(&t.dir).unwrap();
    write(&t.dir, "a.txt", "x\n");
    write(&t.dir, "b.txt", "y\n");
    repo.stage(&["a.txt", "b.txt"]).unwrap();
    repo.unstage(&["b.txt"]).unwrap();
    repo.commit("eerste").unwrap();
    assert_eq!(
        git(&t.dir, &["show", "--name-only", "--format=", "HEAD"]),
        "a.txt"
    );
    assert_eq!(refused(repo.fetch()), Refusal::NoRemote);
}

#[test]
fn pullen_is_alleen_fast_forward() {
    let t = Temp::new("pull");
    let (ik, collega) = setup(&t);
    let repo = Repo::open(&ik).unwrap();

    assert_eq!(repo.pull().unwrap(), PullOutcome::UpToDate);

    commit_and_push(&collega, "c.txt", "van collega\n", "collega 1");
    commit_and_push(&collega, "c.txt", "van collega, twee\n", "collega 2");

    // Ophalen alleen verandert de lokale branch niet.
    repo.fetch().unwrap();
    assert!(!ik.join("c.txt").exists());
    assert_eq!(
        (repo.status().unwrap().ahead, repo.status().unwrap().behind),
        (0, 2)
    );

    assert_eq!(
        repo.pull().unwrap(),
        PullOutcome::FastForwarded { commits: 2 }
    );
    assert!(ik.join("c.txt").exists());

    // Uit elkaar gegroeid: er verandert niets.
    write(&ik, "d.txt", "van mij\n");
    repo.stage(&["d.txt"]).unwrap();
    repo.commit("van mij").unwrap();
    commit_and_push(&collega, "e.txt", "nog een\n", "collega 3");
    let head = git(&ik, &["rev-parse", "HEAD"]);
    assert_eq!(
        repo.pull().unwrap(),
        PullOutcome::Diverged {
            ahead: 1,
            behind: 1
        }
    );
    assert_eq!(git(&ik, &["rev-parse", "HEAD"]), head);
    assert!(!ik.join("e.txt").exists());
}

#[test]
fn pushen_zonder_force() {
    let t = Temp::new("push");
    let (ik, collega) = setup(&t);
    let repo = Repo::open(&ik).unwrap();

    write(&ik, "d.txt", "van mij\n");
    repo.stage(&["d.txt"]).unwrap();
    repo.commit("van mij").unwrap();
    assert_eq!(repo.push().unwrap(), None);
    assert_eq!(repo.status().unwrap().ahead, 0);

    // De remote is intussen verder: de push wordt geweigerd en overschrijft niets.
    git(&collega, &["pull", "-q"]);
    commit_and_push(&collega, "c.txt", "y\n", "collega verder");
    write(&ik, "f.txt", "z\n");
    repo.stage(&["f.txt"]).unwrap();
    repo.commit("ik ook verder").unwrap();
    let remote_before = git(&collega, &["rev-parse", "origin/main"]);
    assert!(matches!(repo.push(), Err(GitError::Failed { .. })));
    git(&collega, &["fetch", "-q"]);
    assert_eq!(git(&collega, &["rev-parse", "origin/main"]), remote_before);

    // Een nieuwe branch krijgt bij de eerste push een upstream.
    git(&ik, &["switch", "-q", "-c", "feature/nieuw"]);
    assert_eq!(
        repo.push().unwrap().as_deref(),
        Some("origin/feature/nieuw")
    );
    let branches = repo.branches().unwrap();
    let feature = branches.iter().find(|b| b.name == "feature/nieuw").unwrap();
    assert_eq!(
        feature.tracking,
        Tracking::Counts {
            ahead: 0,
            behind: 0
        }
    );
}

#[test]
fn wisselen_van_branch() {
    let t = Temp::new("switch");
    let (ik, collega) = setup(&t);
    git(&collega, &["switch", "-q", "-c", "feature/export"]);
    write(&collega, "export.txt", "x\n");
    git(&collega, &["add", "."]);
    git(&collega, &["commit", "-q", "-m", "export"]);
    git(&collega, &["push", "-q", "-u", "origin", "feature/export"]);

    let repo = Repo::open(&ik).unwrap();
    repo.fetch().unwrap();

    // Een remote branch wordt een lokale branch die de remote volgt.
    assert_eq!(
        repo.switch("origin/feature/export").unwrap(),
        "feature/export"
    );
    let s = repo.status().unwrap();
    assert_eq!(s.branch.as_deref(), Some("feature/export"));
    assert_eq!(s.upstream.as_deref(), Some("origin/feature/export"));
    assert!(ik.join("export.txt").exists());

    assert_eq!(repo.switch("main").unwrap(), "main");
    // Nog een keer via de remote naam: wisselt naar de bestaande lokale branch.
    assert_eq!(
        repo.switch("origin/feature/export").unwrap(),
        "feature/export"
    );

    assert_eq!(
        refused(repo.switch("bestaat-niet")),
        Refusal::UnknownBranch("bestaat-niet".into())
    );
    assert_eq!(
        refused(repo.switch("--orphan")),
        Refusal::UnknownBranch("--orphan".into())
    );
}
