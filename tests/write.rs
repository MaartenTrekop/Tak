//! Runs the write actions against a real remote with two clones.

use std::path::{Path, PathBuf};
use std::process::Command;

use tak::git::progress::{report_to, Progress};
use tak::git::{ChangeKind, GitError, PullOutcome, Refusal, Repo, Tracking};

struct Temp {
    dir: PathBuf,
}

impl Temp {
    fn new(name: &str) -> Temp {
        let dir = std::env::temp_dir().join(format!("tak-write-{name}-{}", std::process::id()));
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

#[test]
fn stage_unstage_and_commit() {
    let t = Temp::new("commit");
    let (me, _) = setup(&t);
    let repo = Repo::open(&me).unwrap();

    assert_eq!(refused(repo.commit("empty")), Refusal::NothingStaged);

    write(&me, "a.txt", "one\ntwo\n");
    write(&me, "b.txt", "new\n");
    write(&me, "[ab].txt", "file with brackets in the name\n");

    // Brackets in the name are one file, not a pattern that also matches a.txt and b.txt.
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

    // Unstaging leaves the change in the working tree.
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
    let id = repo.commit("two files\n\nwith a second paragraph").unwrap();
    assert_eq!(id.len(), 40);
    assert_eq!(git(&me, &["log", "-1", "--format=%s"]), "two files");
    assert_eq!(
        git(&me, &["show", "--name-only", "--format=", "HEAD"]),
        "[ab].txt\nb.txt"
    );
    assert_eq!(staged(&repo), Vec::<String>::new());

    repo.stage_all().unwrap();
    assert_eq!(staged(&repo), vec!["a.txt"]);
    repo.unstage_all().unwrap();
    assert_eq!(staged(&repo), Vec::<String>::new());
    assert_eq!(
        std::fs::read_to_string(me.join("a.txt")).unwrap(),
        "one\ntwo\n"
    );
}

#[test]
fn staging_in_a_repository_without_commits() {
    let t = Temp::new("unborn");
    git(&t.dir, &["init", "-q", "-b", "main"]);
    identity(&t.dir);
    let repo = Repo::open(&t.dir).unwrap();
    write(&t.dir, "a.txt", "x\n");
    write(&t.dir, "b.txt", "y\n");
    repo.stage(&["a.txt", "b.txt"]).unwrap();
    repo.unstage(&["b.txt"]).unwrap();
    repo.commit("first").unwrap();
    assert_eq!(
        git(&t.dir, &["show", "--name-only", "--format=", "HEAD"]),
        "a.txt"
    );
    assert_eq!(refused(repo.fetch()), Refusal::NoRemote);
}

#[test]
fn pull_fast_forwards_or_merges() {
    let t = Temp::new("pull");
    let (me, colleague) = setup(&t);
    let repo = Repo::open(&me).unwrap();

    assert_eq!(repo.pull().unwrap(), PullOutcome::UpToDate);

    commit_and_push(&colleague, "c.txt", "from colleague\n", "colleague 1");
    commit_and_push(&colleague, "c.txt", "from colleague, two\n", "colleague 2");

    // Fetching alone does not change the local branch.
    repo.fetch().unwrap();
    assert!(!me.join("c.txt").exists());
    assert_eq!(
        (repo.status().unwrap().ahead, repo.status().unwrap().behind),
        (0, 2)
    );

    assert_eq!(
        repo.pull().unwrap(),
        PullOutcome::FastForwarded { commits: 2 }
    );
    assert!(me.join("c.txt").exists());

    // Diverged: the upstream is merged in with a merge commit, like Fork does.
    write(&me, "d.txt", "mine\n");
    repo.stage(&["d.txt"]).unwrap();
    repo.commit("mine").unwrap();
    commit_and_push(&colleague, "e.txt", "another one\n", "colleague 3");
    let head = git(&me, &["rev-parse", "HEAD"]);
    assert_eq!(
        repo.pull().unwrap(),
        PullOutcome::Merged {
            ahead: 1,
            behind: 1
        }
    );
    assert_eq!(git(&me, &["rev-parse", "HEAD^1"]), head);
    assert_eq!(
        git(&me, &["rev-parse", "HEAD^2"]),
        git(&me, &["rev-parse", "origin/main"])
    );
    assert!(me.join("d.txt").exists());
    assert!(me.join("e.txt").exists());
    let status = repo.status().unwrap();
    assert_eq!((status.ahead, status.behind), (2, 0));
}

#[test]
fn pull_stops_on_conflicts() {
    let t = Temp::new("pull-conflict");
    let (me, colleague) = setup(&t);
    let repo = Repo::open(&me).unwrap();

    write(&me, "same.txt", "mine\n");
    repo.stage(&["same.txt"]).unwrap();
    repo.commit("mine").unwrap();
    commit_and_push(&colleague, "same.txt", "theirs\n", "colleague");

    assert_eq!(
        repo.pull().unwrap(),
        PullOutcome::Conflicts(vec!["same.txt".to_string()])
    );
    assert!(repo.operation().unwrap().is_some());

    // A second pull is refused while the merge waits.
    assert!(matches!(
        repo.pull(),
        Err(GitError::Refused(Refusal::OperationInProgress))
    ));
}

#[test]
fn push_without_force() {
    let t = Temp::new("push");
    let (me, colleague) = setup(&t);
    let repo = Repo::open(&me).unwrap();

    write(&me, "d.txt", "mine\n");
    repo.stage(&["d.txt"]).unwrap();
    repo.commit("mine").unwrap();
    assert_eq!(repo.push().unwrap(), None);
    assert_eq!(repo.status().unwrap().ahead, 0);

    // The remote has moved on in the meantime: the push is refused and overwrites nothing.
    git(&colleague, &["pull", "-q"]);
    commit_and_push(&colleague, "c.txt", "y\n", "colleague moves on");
    write(&me, "f.txt", "z\n");
    repo.stage(&["f.txt"]).unwrap();
    repo.commit("me moving on too").unwrap();
    let remote_before = git(&colleague, &["rev-parse", "origin/main"]);
    assert!(matches!(repo.push(), Err(GitError::Failed { .. })));
    git(&colleague, &["fetch", "-q"]);
    assert_eq!(
        git(&colleague, &["rev-parse", "origin/main"]),
        remote_before
    );

    // A new branch gets an upstream on its first push.
    git(&me, &["switch", "-q", "-c", "feature/new"]);
    assert_eq!(repo.push().unwrap().as_deref(), Some("origin/feature/new"));
    let branches = repo.branches().unwrap();
    let feature = branches.iter().find(|b| b.name == "feature/new").unwrap();
    assert_eq!(
        feature.tracking,
        Tracking::Counts {
            ahead: 0,
            behind: 0
        }
    );
}

/// Collects everything the git layer reports while `f` runs.
fn reported<R>(f: impl FnOnce() -> R) -> (R, Vec<Progress>) {
    let seen = std::rc::Rc::new(std::cell::RefCell::new(Vec::new()));
    let sink = seen.clone();
    let result = report_to(move |p| sink.borrow_mut().push(p.clone()), f);
    let seen = seen.borrow().clone();
    (result, seen)
}

fn has_step(seen: &[Progress], wanted: &str) -> bool {
    seen.iter()
        .any(|p| matches!(p, Progress::Step { key, .. } if *key == wanted))
}

#[test]
fn push_and_fetch_report_progress() {
    let t = Temp::new("progress");
    let (me, colleague) = setup(&t);
    let repo = Repo::open(&me).unwrap();

    // A new branch with enough content that git reports how far it is.
    git(&me, &["switch", "-q", "-c", "feature/team/big"]);
    for i in 0..20 {
        write(&me, &format!("f{i}.txt"), &format!("{i}\n").repeat(2000));
    }
    repo.stage_all().unwrap();
    repo.commit("big").unwrap();
    let (upstream, seen) = reported(|| repo.push());
    assert_eq!(
        upstream.unwrap().as_deref(),
        Some("origin/feature/team/big")
    );
    assert!(seen.contains(&Progress::Step {
        key: "Pushing {name} to {remote}",
        args: vec![
            ("name", "feature/team/big".into()),
            ("remote", "origin".into())
        ],
    }));
    assert!(
        seen.iter().any(|p| matches!(p, Progress::Transfer { phase, percent: Some(100) } if phase == "Writing objects")),
        "{seen:?}"
    );

    let other = Repo::open(&colleague).unwrap();
    let (fetched, seen) = reported(|| other.fetch());
    fetched.unwrap();
    assert!(has_step(&seen, "Fetching from the remotes"));
    assert!(
        seen.iter().any(|p| matches!(p, Progress::Transfer { .. })),
        "{seen:?}"
    );

    // A refused push still gives git's message, without the progress lines in it.
    commit_and_push(&colleague, "c.txt", "y\n", "colleague moves on");
    git(&me, &["switch", "-q", "main"]);
    write(&me, "g.txt", "z\n");
    repo.stage(&["g.txt"]).unwrap();
    repo.commit("me too").unwrap();
    let (result, _) = reported(|| repo.push());
    match result {
        Err(GitError::Failed { stderr, .. }) => {
            assert!(stderr.contains("rejected"), "{stderr}");
            assert!(!stderr.contains('%'), "{stderr}");
            assert!(!stderr.contains('\r'), "{stderr}");
        }
        other => panic!("expected a failed push, got {other:?}"),
    }

    // Without a sink nothing is reported and git runs quietly as before.
    assert_eq!(repo.status().unwrap().branch.as_deref(), Some("main"));
}

#[test]
fn switching_branches() {
    let t = Temp::new("switch");
    let (me, colleague) = setup(&t);
    git(&colleague, &["switch", "-q", "-c", "feature/export"]);
    write(&colleague, "export.txt", "x\n");
    git(&colleague, &["add", "."]);
    git(&colleague, &["commit", "-q", "-m", "export"]);
    git(
        &colleague,
        &["push", "-q", "-u", "origin", "feature/export"],
    );

    let repo = Repo::open(&me).unwrap();
    repo.fetch().unwrap();

    // A remote branch becomes a local branch that tracks the remote.
    assert_eq!(
        repo.switch("origin/feature/export").unwrap(),
        "feature/export"
    );
    let s = repo.status().unwrap();
    assert_eq!(s.branch.as_deref(), Some("feature/export"));
    assert_eq!(s.upstream.as_deref(), Some("origin/feature/export"));
    assert!(me.join("export.txt").exists());

    assert_eq!(repo.switch("main").unwrap(), "main");
    // Once more via the remote name: switches to the existing local branch.
    assert_eq!(
        repo.switch("origin/feature/export").unwrap(),
        "feature/export"
    );

    assert_eq!(
        refused(repo.switch("does-not-exist")),
        Refusal::UnknownBranch("does-not-exist".into())
    );
    assert_eq!(
        refused(repo.switch("--orphan")),
        Refusal::UnknownBranch("--orphan".into())
    );
}

#[test]
fn a_remote_that_cannot_be_reached_does_not_stop_the_others() {
    let t = Temp::new("dead-remote");
    let (me, colleague) = setup(&t);
    let repo = Repo::open(&me).unwrap();
    git(&me, &["remote", "add", "old", "/nonexistent/repo.git"]);
    commit_and_push(&colleague, "b.txt", "b\n", "add b");
    assert_eq!(repo.fetch().unwrap(), ["old"]);
    assert_eq!(
        git(&me, &["log", "-1", "--format=%s", "origin/main"]),
        "add b"
    );
    // The same with git's own wording for fetching in parallel.
    git(&me, &["config", "fetch.parallel", "4"]);
    assert_eq!(repo.fetch().unwrap(), ["old"]);

    // A pull has nothing to do with the other remote.
    commit_and_push(&colleague, "c.txt", "c\n", "add c");
    assert_eq!(
        repo.pull().unwrap(),
        PullOutcome::FastForwarded { commits: 2 }
    );

    // Nothing reachable is an error.
    git(&me, &["remote", "remove", "origin"]);
    assert!(repo.fetch().is_err());
}
