//! Files kept local: never committed, and pull and switch keep the local copy.

use std::path::{Path, PathBuf};
use std::process::Command;

use tak::git::{GitError, KeptFile, PullOutcome, Refusal, Repo};

struct Temp {
    dir: PathBuf,
}

impl Temp {
    fn new(name: &str) -> Temp {
        let dir = std::env::temp_dir().join(format!("tak-keep-{name}-{}", std::process::id()));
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

/// A bare remote with one commit on main, plus two clones: `me` and `colleague`.
fn setup(t: &Temp) -> (PathBuf, PathBuf) {
    let origin = t.dir.join("origin.git");
    git(
        &t.dir,
        &["init", "-q", "--bare", "-b", "main", "origin.git"],
    );
    let seed = t.dir.join("seed");
    git(&t.dir, &["init", "-q", "-b", "main", "seed"]);
    identity(&seed);
    write(&seed, "a.txt", "one\n");
    git(&seed, &["add", "."]);
    git(&seed, &["commit", "-q", "-m", "first commit"]);
    git(&seed, &["push", "-q", origin.to_str().unwrap(), "main"]);
    for name in ["me", "colleague"] {
        git(&t.dir, &["clone", "-q", origin.to_str().unwrap(), name]);
        identity(&t.dir.join(name));
    }
    (t.dir.join("me"), t.dir.join("colleague"))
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
        other => panic!("expected a refusal, got {other:?}"),
    }
}

fn read(dir: &Path, name: &str) -> String {
    std::fs::read_to_string(dir.join(name)).unwrap()
}

#[test]
fn kept_file_never_shows_up_as_a_change() {
    let t = Temp::new("hidden");
    let (me, _) = setup(&t);
    let repo = Repo::open(&me).unwrap();
    write(&me, "a.txt", "local debug settings\n");
    repo.keep_local("a.txt").unwrap();
    assert!(repo.status().unwrap().is_clean());
    assert_eq!(
        repo.kept_local().unwrap(),
        vec![KeptFile {
            path: "a.txt".into(),
            changed: true
        }]
    );
    // Stage all and commit: the kept file stays out.
    git(&me, &["add", "-A"]);
    assert!(git(&me, &["diff", "--cached", "--name-only"]).is_empty());
    // Back to normal: the change shows up again.
    repo.stop_keeping_local("a.txt").unwrap();
    assert!(repo.kept_paths().unwrap().is_empty());
    assert_eq!(repo.status().unwrap().changes.len(), 1);
}

#[test]
fn refuses_untracked_staged_and_bad_paths() {
    let t = Temp::new("refuse");
    let (me, _) = setup(&t);
    let repo = Repo::open(&me).unwrap();
    write(&me, "new.txt", "x\n");
    assert_eq!(
        refused(repo.keep_local("new.txt")),
        Refusal::NotTracked("new.txt".into())
    );
    write(&me, "a.txt", "staged\n");
    git(&me, &["add", "a.txt"]);
    assert_eq!(
        refused(repo.keep_local("a.txt")),
        Refusal::StagedChanges("a.txt".into())
    );
    assert_eq!(
        refused(repo.keep_local("../x")),
        Refusal::BadPath("../x".into())
    );
}

#[test]
fn pull_brings_the_new_version_but_keeps_the_local_copy() {
    let t = Temp::new("pull");
    let (me, colleague) = setup(&t);
    let repo = Repo::open(&me).unwrap();
    write(&me, "a.txt", "my local version\n");
    repo.keep_local("a.txt").unwrap();
    commit_and_push(&colleague, "a.txt", "two\n", "change a");
    commit_and_push(&colleague, "b.txt", "b\n", "add b");
    assert_eq!(
        repo.pull().unwrap(),
        PullOutcome::FastForwarded { commits: 2 }
    );
    assert_eq!(read(&me, "a.txt"), "my local version\n");
    assert_eq!(read(&me, "b.txt"), "b\n");
    assert_eq!(git(&me, &["show", "HEAD:a.txt"]), "two");
    assert_eq!(repo.kept_paths().unwrap(), vec!["a.txt".to_string()]);
    assert!(repo.status().unwrap().is_clean());
}

#[test]
fn switching_branches_keeps_the_local_copy() {
    let t = Temp::new("switch");
    let (me, _) = setup(&t);
    let repo = Repo::open(&me).unwrap();
    git(&me, &["switch", "-q", "-c", "other"]);
    write(&me, "a.txt", "other version\n");
    git(&me, &["commit", "-q", "-am", "other"]);
    git(&me, &["switch", "-q", "main"]);
    write(&me, "a.txt", "local\n");
    repo.keep_local("a.txt").unwrap();
    repo.switch("other").unwrap();
    assert_eq!(read(&me, "a.txt"), "local\n");
    assert_eq!(repo.kept_paths().unwrap(), vec!["a.txt".to_string()]);
    assert_eq!(git(&me, &["branch", "--show-current"]), "other");
}
