//! Cleaning up commits (interactive rebase), against real repositories.

use std::path::{Path, PathBuf};
use std::process::Command;

use tak::git::{CleanupAction, CleanupResult, CleanupStep, GitError, OperationKind, Repo};

struct Temp(PathBuf);

impl Temp {
    fn new(name: &str) -> Temp {
        let dir = std::env::temp_dir().join(format!("tak-cleanup-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        Temp(dir)
    }
    fn sub(&self, name: &str) -> PathBuf {
        let p = self.0.join(name);
        std::fs::create_dir_all(&p).unwrap();
        p
    }
}

impl Drop for Temp {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn git(dir: &Path, args: &[&str]) -> String {
    let out = Command::new("git")
        .arg("-C")
        .arg(dir)
        .args([
            "-c",
            "commit.gpgsign=false",
            "-c",
            "core.autocrlf=false",
            "-c",
            "init.defaultBranch=main",
        ])
        .args(args)
        .env("GIT_AUTHOR_NAME", "Test")
        .env("GIT_AUTHOR_EMAIL", "test@example.invalid")
        .env("GIT_COMMITTER_NAME", "Test")
        .env("GIT_COMMITTER_EMAIL", "test@example.invalid")
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "git {args:?}: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    String::from_utf8_lossy(&out.stdout).trim().to_string()
}

fn write(dir: &Path, name: &str, text: &str) {
    let path = dir.join(name);
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(path, text).unwrap();
}

fn read(dir: &Path, name: &str) -> String {
    std::fs::read_to_string(dir.join(name)).unwrap()
}

fn commit(dir: &Path, name: &str, text: &str, message: &str) -> String {
    write(dir, name, text);
    git(dir, &["add", "--", name]);
    git(dir, &["commit", "-q", "-m", message]);
    git(dir, &["rev-parse", "HEAD"])
}

/// A repository with an identity, so Tak can commit itself.
fn init(dir: &Path) -> Repo {
    git(dir, &["init", "-q", "-b", "main"]);
    for (k, v) in [
        ("user.name", "Test"),
        ("user.email", "test@example.invalid"),
        ("commit.gpgsign", "false"),
        ("core.autocrlf", "false"),
    ] {
        git(dir, &["config", k, v]);
    }
    Repo::open(dir).unwrap()
}

/// A bare "remote" and a clone of it.
fn with_remote(temp: &Temp, name: &str) -> (PathBuf, PathBuf, Repo) {
    let remote = temp.sub(&format!("{name}-remote.git"));
    git(&remote, &["init", "-q", "--bare", "-b", "main"]);
    let work = temp.sub(name);
    let repo = init(&work);
    commit(&work, "a.txt", "one\n", "first");
    git(
        &work,
        &["remote", "add", "origin", remote.to_str().unwrap()],
    );
    git(&work, &["push", "-q", "-u", "origin", "main"]);
    (remote, work, repo)
}

fn refused(e: GitError) -> String {
    e.code().to_string()
}

fn step(id: &str, action: CleanupAction) -> CleanupStep {
    CleanupStep {
        id: id.to_string(),
        action,
        message: None,
    }
}

fn subjects(dir: &Path, range: &str) -> Vec<String> {
    git(dir, &["log", "--format=%s", range])
        .lines()
        .map(String::from)
        .collect()
}

/// main: base, then A (a.txt), B (b.txt), C (c.txt, "WIP"), D (a.txt change, "fixup! A").
fn sample(temp: &Temp, name: &str) -> (PathBuf, Repo, String, [String; 4]) {
    let dir = temp.sub(name);
    let repo = init(&dir);
    let base = commit(&dir, "base.txt", "base\n", "base");
    let a = commit(&dir, "a.txt", "a1\n", "Add A");
    let b = commit(&dir, "b.txt", "b1\n", "Add B");
    let c = commit(&dir, "c.txt", "c1\n", "WIP");
    let d = commit(&dir, "a.txt", "a2\n", "fixup! Add A");
    (dir, repo, base, [a, b, c, d])
}

#[test]
fn info_recognises_fixups_and_refuses_merges() {
    let temp = Temp::new("info");
    let (dir, repo, base, [a, b, _c, d]) = sample(&temp, "r");
    let info = repo.cleanup_info(&a).unwrap();
    assert_eq!(info.base, base);
    assert_eq!(info.branch, "main");
    assert_eq!(info.commits.len(), 4);
    assert_eq!(info.commits[0].id, d, "newest first");
    assert_eq!(info.commits[0].fixup_of.as_deref(), Some(a.as_str()));
    assert!(!info.commits[0].squash);
    assert!(!info.dirty);
    // The very first commit cannot be included.
    assert_eq!(
        refused(repo.cleanup_info(&base).unwrap_err()),
        "root_commit"
    );
    // A merge in the range is refused.
    git(&dir, &["checkout", "-q", "-b", "side", &b]);
    commit(&dir, "z.txt", "z\n", "side");
    git(&dir, &["checkout", "-q", "main"]);
    git(&dir, &["merge", "-q", "--no-edit", "--no-ff", "side"]);
    assert_eq!(
        refused(repo.cleanup_info(&a).unwrap_err()),
        "merge_in_range"
    );
}

#[test]
fn cleanup_without_conflicts_in_one_step_and_undo() {
    let temp = Temp::new("clean");
    let (dir, repo, base, [a, b, c, d]) = sample(&temp, "r");
    let tip = d.clone();
    // A + fixup D, B with a new message, drop C (WIP).
    let steps = vec![
        step(&a, CleanupAction::Pick),
        step(&d, CleanupAction::Fixup),
        CleanupStep {
            id: b.clone(),
            action: CleanupAction::Reword,
            message: Some("Add B\n\nwith explanation".into()),
        },
        step(&c, CleanupAction::Drop),
    ];
    let preview = repo.cleanup_preview(&base, &tip, &steps).unwrap();
    assert!(preview.changed);
    assert!(preview.conflict_at.is_none());
    assert!(!preview.same_files, "c.txt is dropped");
    assert!(!preview.rewrites_pushed);
    assert_eq!(preview.result.len(), 2);
    assert_eq!(preview.result[0].subject, "Add B");
    assert_eq!(preview.result[1].ids, vec![a.clone(), d.clone()]);
    // Nothing has changed yet.
    assert_eq!(git(&dir, &["rev-parse", "HEAD"]), tip);
    let CleanupResult::Done { old_tip, new_tip } = repo.cleanup_apply(&base, &tip, &steps).unwrap()
    else {
        panic!("expected done");
    };
    assert_eq!(old_tip, tip);
    assert_eq!(
        subjects(&dir, &format!("{base}..HEAD")),
        vec!["Add B", "Add A"]
    );
    assert_eq!(
        git(&dir, &["log", "-1", "--format=%B", "HEAD"]),
        "Add B\n\nwith explanation"
    );
    assert_eq!(git(&dir, &["log", "-1", "--format=%an", "HEAD"]), "Test");
    assert_eq!(read(&dir, "a.txt"), "a2\n");
    assert!(!dir.join("c.txt").exists());
    // Undo puts everything back.
    repo.cleanup_undo(&old_tip, &new_tip).unwrap();
    assert_eq!(git(&dir, &["rev-parse", "HEAD"]), tip);
    assert_eq!(read(&dir, "c.txt"), "c1\n");
}

#[test]
fn reorder_and_squash_keeps_files_equal() {
    let temp = Temp::new("order");
    let (dir, repo, base, [a, b, c, d]) = sample(&temp, "r");
    let steps = vec![
        step(&b, CleanupAction::Pick),
        step(&c, CleanupAction::Squash),
        step(&a, CleanupAction::Pick),
        step(&d, CleanupAction::Fixup),
    ];
    let preview = repo.cleanup_preview(&base, &d, &steps).unwrap();
    assert!(preview.same_files);
    assert_eq!(preview.result[1].message, "Add B\n\nWIP");
    // Unchanged plan: nothing to do.
    let same = vec![
        step(&a, CleanupAction::Pick),
        step(&b, CleanupAction::Pick),
        step(&c, CleanupAction::Pick),
        step(&d, CleanupAction::Pick),
    ];
    assert!(!repo.cleanup_preview(&base, &d, &same).unwrap().changed);
    repo.cleanup_apply(&base, &d, &steps).unwrap();
    assert_eq!(
        subjects(&dir, &format!("{base}..HEAD")),
        vec!["Add A", "Add B"]
    );
    assert_eq!(
        git(&dir, &["log", "-1", "--skip=1", "--format=%B", "HEAD"]),
        "Add B\n\nWIP"
    );
}

#[test]
fn plan_must_be_valid() {
    let temp = Temp::new("plan");
    let (dir, repo, base, [a, b, c, d]) = sample(&temp, "r");
    // Squash as the first: no commit below it.
    let bad = vec![
        step(&a, CleanupAction::Squash),
        step(&b, CleanupAction::Pick),
        step(&c, CleanupAction::Pick),
        step(&d, CleanupAction::Pick),
    ];
    assert_eq!(
        refused(repo.cleanup_preview(&base, &d, &bad).unwrap_err()),
        "bad_plan"
    );
    // A commit forgotten.
    let short = vec![step(&a, CleanupAction::Pick), step(&b, CleanupAction::Pick)];
    assert_eq!(
        refused(repo.cleanup_preview(&base, &d, &short).unwrap_err()),
        "bad_plan"
    );
    // The branch has changed in the meantime.
    let e = commit(&dir, "e.txt", "e\n", "E");
    let all = vec![
        step(&a, CleanupAction::Pick),
        step(&b, CleanupAction::Drop),
        step(&c, CleanupAction::Pick),
        step(&d, CleanupAction::Pick),
    ];
    assert_eq!(
        refused(repo.cleanup_apply(&base, &d, &all).unwrap_err()),
        "plan_stale"
    );
    // Local changes.
    let mut all_e = all.clone();
    all_e.push(step(&e, CleanupAction::Pick));
    write(&dir, "a.txt", "local\n");
    assert_eq!(
        refused(repo.cleanup_apply(&base, &e, &all_e).unwrap_err()),
        "local_changes"
    );
}

#[test]
fn conflict_predicted_and_resolved_via_rebase() {
    let temp = Temp::new("conflict");
    let dir = temp.sub("r");
    let repo = init(&dir);
    let base = commit(&dir, "f.txt", "one\n", "base");
    let x = commit(&dir, "f.txt", "two\n", "X");
    let y = commit(&dir, "f.txt", "three\n", "Y");
    // Y first: Y expects "two" but finds "one".
    let steps = vec![
        CleanupStep {
            id: y.clone(),
            action: CleanupAction::Reword,
            message: Some("Y new".into()),
        },
        step(&x, CleanupAction::Pick),
    ];
    let preview = repo.cleanup_preview(&base, &y, &steps).unwrap();
    assert_eq!(preview.conflict_at.as_deref(), Some(y.as_str()));
    assert_eq!(preview.conflict_files, vec!["f.txt"]);
    let CleanupResult::Conflicts(files) = repo.cleanup_apply(&base, &y, &steps).unwrap() else {
        panic!("expected conflicts");
    };
    assert_eq!(files, vec!["f.txt"]);
    let op = repo.operation().unwrap().unwrap();
    assert_eq!(op.kind, OperationKind::Rebase);
    // Resolve: keep "three", then continue; X then gives another conflict.
    write(&dir, "f.txt", "three\n");
    git(&dir, &["add", "f.txt"]);
    let next = repo.continue_operation().unwrap();
    if let tak::git::Outcome::Conflicts(_) = next {
        write(&dir, "f.txt", "two\n");
        git(&dir, &["add", "f.txt"]);
        repo.continue_operation().unwrap();
    }
    assert!(repo.operation().unwrap().is_none());
    assert_eq!(subjects(&dir, &format!("{base}..HEAD")), vec!["X", "Y new"]);
}

#[test]
fn create_fixup_commit() {
    let temp = Temp::new("fixup");
    let (dir, repo, _base, [a, ..]) = sample(&temp, "r");
    assert_eq!(
        refused(repo.commit_fixup(&a).unwrap_err()),
        "nothing_staged"
    );
    write(&dir, "b.txt", "b2\n");
    git(&dir, &["add", "b.txt"]);
    repo.commit_fixup(&a).unwrap();
    assert_eq!(git(&dir, &["log", "-1", "--format=%s"]), "fixup! Add A");
    let info = repo.cleanup_info(&a).unwrap();
    assert_eq!(info.commits[0].fixup_of.as_deref(), Some(a.as_str()));
}

#[test]
fn rewriting_pushed_commits_is_reported() {
    let temp = Temp::new("pushed");
    let (_remote, work, repo) = with_remote(&temp, "w");
    let p = commit(&work, "p.txt", "p\n", "pushed");
    git(&work, &["push", "-q"]);
    let q = commit(&work, "q.txt", "q\n", "local");
    let base = git(&work, &["rev-parse", &format!("{p}^")]);
    let info = repo.cleanup_info(&p).unwrap();
    assert!(info.commits[1].pushed);
    assert!(!info.commits[0].pushed);
    // Only change the local commit: pushed ones stay.
    let local_only = vec![
        step(&p, CleanupAction::Pick),
        CleanupStep {
            id: q.clone(),
            action: CleanupAction::Reword,
            message: Some("local, better".into()),
        },
    ];
    assert!(
        !repo
            .cleanup_preview(&base, &q, &local_only)
            .unwrap()
            .rewrites_pushed
    );
    let both = vec![
        step(&p, CleanupAction::Pick),
        step(&q, CleanupAction::Squash),
    ];
    assert!(
        repo.cleanup_preview(&base, &q, &both)
            .unwrap()
            .rewrites_pushed
    );
}

#[test]
fn default_start_is_the_oldest_unpushed_commit() {
    let temp = Temp::new("begin");
    let (_remote, work, repo) = with_remote(&temp, "w");
    assert_eq!(repo.cleanup_default_from().unwrap(), None);
    let p = commit(&work, "p.txt", "p\n", "first local");
    commit(&work, "q.txt", "q\n", "second local");
    assert_eq!(repo.cleanup_default_from().unwrap(), Some(p));
}
