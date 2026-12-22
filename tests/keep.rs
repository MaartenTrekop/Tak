//! Files kept local: never committed, and pull and switch keep the local copy.

use std::path::{Path, PathBuf};
use std::process::Command;

use tak::git::{GitError, KeptFile, Outcome, PullOutcome, Refusal, Repo, ResetMode, Waiting};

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
            changed: true,
            waiting: None,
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

const LOCAL: &str = "my local settings\n";

fn waiting(repo: &Repo) -> Vec<(String, Option<Waiting>)> {
    repo.kept_local()
        .unwrap()
        .into_iter()
        .map(|k| (k.path, k.waiting))
        .collect()
}

/// The local version is in place, kept, and no copy is left behind.
fn assert_in_place(me: &Path, repo: &Repo) {
    assert_eq!(read(me, "a.txt"), LOCAL);
    assert_eq!(waiting(repo), [("a.txt".to_string(), None)]);
    assert!(repo.status().unwrap().is_clean());
    assert!(repo.kept_copy("a.txt").is_err());
}

/// On main with an own commit; `other` changes the kept file a.txt.
fn kept_and_other_branch(name: &str) -> (Temp, PathBuf, Repo) {
    let t = Temp::new(name);
    let (me, _) = setup(&t);
    git(&me, &["switch", "-q", "-c", "other"]);
    write(&me, "a.txt", "new shared version\n");
    git(&me, &["commit", "-q", "-am", "other"]);
    git(&me, &["switch", "-q", "main"]);
    write(&me, "b.txt", "b\n");
    git(&me, &["add", "."]);
    git(&me, &["commit", "-q", "-m", "own"]);
    write(&me, "a.txt", LOCAL);
    let repo = Repo::open(&me).unwrap();
    repo.keep_local("a.txt").unwrap();
    (t, me, repo)
}

#[test]
fn every_operation_keeps_the_local_copy() {
    let shared = "new shared version";
    let (_t, me, repo) = kept_and_other_branch("op-merge");
    assert_eq!(repo.merge("other").unwrap(), Outcome::Done);
    assert_in_place(&me, &repo);
    assert_eq!(git(&me, &["show", "HEAD:a.txt"]), shared);

    let (_t, me, repo) = kept_and_other_branch("op-rebase");
    assert_eq!(repo.rebase("other").unwrap(), Outcome::Done);
    assert_in_place(&me, &repo);

    let (_t, me, repo) = kept_and_other_branch("op-pick");
    let other = git(&me, &["rev-parse", "other"]);
    assert_eq!(repo.cherry_pick(&other).unwrap(), Outcome::Done);
    assert_in_place(&me, &repo);
    let picked = git(&me, &["rev-parse", "HEAD"]);
    assert_eq!(repo.revert(&picked).unwrap(), Outcome::Done);
    assert_in_place(&me, &repo);
    assert_eq!(git(&me, &["show", "HEAD:a.txt"]), "one");

    let (_t, me, repo) = kept_and_other_branch("op-create");
    repo.create_branch("new", "other", true).unwrap();
    assert_in_place(&me, &repo);

    for mode in [ResetMode::Hard, ResetMode::Mixed] {
        let (_t, me, repo) = kept_and_other_branch("op-reset");
        let other = git(&me, &["rev-parse", "other"]);
        repo.reset(&other, mode).unwrap();
        assert_eq!(read(&me, "a.txt"), LOCAL);
        assert_eq!(waiting(&repo), [("a.txt".to_string(), None)]);
        assert_eq!(git(&me, &["show", "HEAD:a.txt"]), shared);
    }
}

#[test]
fn a_file_moved_upstream_leaves_the_local_version_parked() {
    let t = Temp::new("moved");
    let (me, colleague) = setup(&t);
    std::fs::create_dir_all(colleague.join("cfg")).unwrap();
    commit_and_push(&colleague, "cfg/dev.json", "shared\n", "settings");
    let repo = Repo::open(&me).unwrap();
    repo.pull().unwrap();
    git(&me, &["branch", "before"]);
    write(&me, "cfg/dev.json", LOCAL);
    repo.keep_local("cfg/dev.json").unwrap();
    git(&colleague, &["mv", "cfg/dev.json", "dev.json"]);
    git(&colleague, &["commit", "-q", "-m", "move"]);
    git(&colleague, &["push", "-q"]);

    repo.pull().unwrap();
    // Not written back: as a new file "stage all" would commit it.
    assert!(!me.join("cfg/dev.json").exists());
    assert!(repo.status().unwrap().is_clean());
    assert_eq!(
        waiting(&repo),
        [("cfg/dev.json".to_string(), Some(Waiting::NotHere))]
    );
    let copy = repo.kept_copy("cfg/dev.json").unwrap();
    assert_eq!(std::fs::read_to_string(&copy).unwrap(), LOCAL);

    // On a branch that still has the file it comes back by itself.
    repo.switch("before").unwrap();
    assert_eq!(read(&me, "cfg/dev.json"), LOCAL);
    assert_eq!(waiting(&repo), [("cfg/dev.json".to_string(), None)]);
    assert!(!copy.exists());

    // Going away again and throwing the copy away.
    repo.switch("main").unwrap();
    repo.drop_kept_copy("cfg/dev.json").unwrap();
    assert!(waiting(&repo).is_empty());
}

/// Both sides change a.txt, which is also kept local; then pull.
fn conflict_in_kept(name: &str) -> (Temp, PathBuf, Repo) {
    let t = Temp::new(name);
    let (me, colleague) = setup(&t);
    commit_and_push(&colleague, "a.txt", "theirs\n", "theirs");
    write(&me, "a.txt", "mine\n");
    git(&me, &["commit", "-q", "-am", "mine"]);
    write(&me, "a.txt", LOCAL);
    let repo = Repo::open(&me).unwrap();
    repo.keep_local("a.txt").unwrap();
    assert_eq!(
        repo.pull().unwrap(),
        PullOutcome::Conflicts(vec!["a.txt".into()])
    );
    (t, me, repo)
}

#[test]
fn a_conflict_in_a_kept_file_never_mixes_with_the_local_version() {
    let (_t, me, repo) = conflict_in_kept("conflict");
    assert!(read(&me, "a.txt").contains("<<<<<<<"), "the real conflict");
    assert_eq!(
        waiting(&repo),
        [("a.txt".to_string(), Some(Waiting::Operation))]
    );
    // A refresh in the meantime changes nothing.
    repo.restore_kept().unwrap();
    assert!(read(&me, "a.txt").contains("<<<<<<<"));

    repo.resolve_text("a.txt", "mine\ntheirs\n").unwrap();
    assert_eq!(repo.continue_operation().unwrap(), Outcome::Done);
    assert_eq!(git(&me, &["show", "HEAD:a.txt"]), "mine\ntheirs");
    assert_in_place(&me, &repo);
}

#[test]
fn the_local_version_comes_back_after_abort_or_the_terminal() {
    let (_t, me, repo) = conflict_in_kept("abort");
    repo.abort_operation().unwrap();
    assert_in_place(&me, &repo);

    let (_t, me, repo) = conflict_in_kept("terminal");
    write(&me, "a.txt", "resolved\n");
    git(&me, &["add", "a.txt"]);
    git(&me, &["commit", "-q", "--no-edit"]);
    repo.restore_kept().unwrap();
    assert_in_place(&me, &repo);
    assert_eq!(git(&me, &["show", "HEAD:a.txt"]), "resolved");
}

/// As if Tak stopped halfway: the copy is saved, the file is back to the shared version.
#[test]
fn a_copy_left_by_a_crash_is_put_back_but_never_over_new_work() {
    let t = Temp::new("crash");
    let (me, _) = setup(&t);
    let repo = Repo::open(&me).unwrap();
    let files = me.join(".git/tak-kept/files");
    std::fs::create_dir_all(&files).unwrap();
    std::fs::write(files.join("a.txt"), LOCAL).unwrap();
    write(&me, "a.txt", "work since then\n");
    repo.restore_kept().unwrap();
    assert_eq!(read(&me, "a.txt"), "work since then\n");
    assert_eq!(
        waiting(&repo),
        [("a.txt".to_string(), Some(Waiting::Blocked))]
    );
    git(&me, &["checkout", "-q", "--", "a.txt"]);
    repo.restore_kept().unwrap();
    assert_in_place(&me, &repo);
}

#[test]
fn a_kept_file_that_was_deleted_here_stays_deleted() {
    let (_t, me, repo) = kept_and_other_branch("deleted");
    std::fs::remove_file(me.join("a.txt")).unwrap();
    repo.merge("other").unwrap();
    assert!(!me.join("a.txt").exists());
    assert_eq!(waiting(&repo), [("a.txt".to_string(), None)]);
    assert!(repo.status().unwrap().is_clean());
}

/// The copy cannot be written: nothing may change then.
#[test]
fn without_a_copy_nothing_changes() {
    let (_t, me, repo) = kept_and_other_branch("no-copy");
    // A file where the folder for the copies has to be.
    write(&me, ".git/tak-kept", "in the way");
    let head = git(&me, &["rev-parse", "HEAD"]);
    assert_eq!(
        refused(repo.merge("other")),
        Refusal::KeepCopy("a.txt".into())
    );
    assert_eq!(git(&me, &["rev-parse", "HEAD"]), head);
    assert_eq!(read(&me, "a.txt"), LOCAL);
    assert_eq!(repo.kept_paths().unwrap(), ["a.txt"]);
}
