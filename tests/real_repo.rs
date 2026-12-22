//! Runs the git layer against a real, temporary repository.

use std::path::{Path, PathBuf};
use std::process::Command;

use tak::git::{BranchKind, ChangeKind, Repo, Tracking};

struct TempRepo {
    dir: PathBuf,
}

impl TempRepo {
    fn new(name: &str) -> TempRepo {
        let unique = format!(
            "tak-test-{name}-{}-{:?}",
            std::process::id(),
            std::thread::current().id()
        );
        let dir = std::env::temp_dir().join(unique.replace(['(', ')'], ""));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        TempRepo { dir }
    }

    fn sub(&self, name: &str) -> PathBuf {
        let p = self.dir.join(name);
        std::fs::create_dir_all(&p).unwrap();
        p
    }
}

impl Drop for TempRepo {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.dir);
    }
}

fn git(dir: &Path, args: &[&str]) {
    let out = Command::new("git")
        .arg("-C")
        .arg(dir)
        .args([
            "-c",
            "user.name=Test",
            "-c",
            "user.email=test@example.invalid",
            "-c",
            "commit.gpgsign=false",
        ])
        .args(args)
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "git {args:?}: {}",
        String::from_utf8_lossy(&out.stderr)
    );
}

fn write(dir: &Path, name: &str, text: &str) {
    std::fs::write(dir.join(name), text).unwrap();
}

#[test]
fn empty_repository_has_empty_history() {
    let t = TempRepo::new("empty");
    git(&t.dir, &["init", "-q", "-b", "main"]);
    let repo = Repo::open(&t.dir).unwrap();
    assert!(repo.log(10).unwrap().is_empty());
    assert!(repo.branches().unwrap().is_empty());
    let s = repo.status().unwrap();
    assert_eq!(s.branch.as_deref(), Some("main"));
    assert!(s.is_clean());
}

#[test]
fn directory_without_repository_gives_error() {
    let t = TempRepo::new("no-repo");
    assert!(Repo::open(&t.dir).is_err());
}

#[test]
fn status_branches_and_log_on_a_clone() {
    let t = TempRepo::new("clone");
    let origin = t.sub("origin");
    let work = t.sub("werk");

    // A "remote" with two commits on main.
    git(&origin, &["init", "-q", "-b", "main"]);
    write(&origin, "a.txt", "one\n");
    git(&origin, &["add", "."]);
    git(&origin, &["commit", "-q", "-m", "first commit"]);
    git(&origin, &["tag", "v1.0"]);
    write(&origin, "a.txt", "one\ntwo\n");
    git(&origin, &["commit", "-q", "-am", "second commit"]);

    // Clone and keep working locally on a feature branch.
    git(&t.dir, &["clone", "-q", origin.to_str().unwrap(), "werk"]);
    git(
        &work,
        &["switch", "-q", "-c", "feature/x", "--track", "origin/main"],
    );
    write(&work, "b with space.txt", "new\n");
    git(&work, &["add", "."]);
    git(&work, &["commit", "-q", "-m", "work on feature"]);

    // Meanwhile a commit lands on the remote.
    write(&origin, "c.txt", "remote\n");
    git(&origin, &["add", "."]);
    git(&origin, &["commit", "-q", "-m", "third commit"]);
    git(&work, &["fetch", "-q"]);

    // Local changes: one staged, one not, one untracked, one renamed.
    write(&work, "a.txt", "one\ntwo\nthree\n");
    write(&work, "gestaged.txt", "x\n");
    git(&work, &["add", "gestaged.txt"]);
    git(&work, &["mv", "b with space.txt", "b renamed.txt"]);
    write(&work, "loose.txt", "y\n");

    let repo = Repo::open(&work).unwrap();

    let s = repo.status().unwrap();
    assert_eq!(s.branch.as_deref(), Some("feature/x"));
    assert_eq!(s.upstream.as_deref(), Some("origin/main"));
    assert_eq!((s.ahead, s.behind), (1, 1));
    let find = |p: &str| {
        s.changes
            .iter()
            .find(|c| c.path == p)
            .unwrap_or_else(|| panic!("{p} is missing"))
    };
    assert_eq!(find("a.txt").unstaged, Some(ChangeKind::Modified));
    assert_eq!(find("a.txt").staged, None);
    assert_eq!(find("gestaged.txt").staged, Some(ChangeKind::Added));
    assert_eq!(find("loose.txt").unstaged, Some(ChangeKind::Untracked));
    let renamed = find("b renamed.txt");
    assert_eq!(renamed.staged, Some(ChangeKind::Renamed));
    assert_eq!(renamed.original_path.as_deref(), Some("b with space.txt"));

    let branches = repo.branches().unwrap();
    let feature = branches.iter().find(|b| b.name == "feature/x").unwrap();
    assert!(feature.is_head);
    assert_eq!(feature.kind, BranchKind::Local);
    assert_eq!(
        feature.tracking,
        Tracking::Counts {
            ahead: 1,
            behind: 1
        }
    );
    let main = branches.iter().find(|b| b.name == "main").unwrap();
    assert_eq!(
        main.tracking,
        Tracking::Counts {
            ahead: 0,
            behind: 1
        }
    );
    assert!(branches
        .iter()
        .any(|b| b.name == "origin/main" && b.kind == BranchKind::Remote));
    assert!(!branches.iter().any(|b| b.name.ends_with("/HEAD")));

    let log = repo.log(10).unwrap();
    assert_eq!(log.len(), 4);
    let head = log.iter().find(|c| c.is_head).unwrap();
    assert_eq!(head.subject, "work on feature");
    assert_eq!(head.branches, vec!["feature/x"]);
    assert_eq!(head.parents.len(), 1);
    let first = log.iter().find(|c| c.subject == "first commit").unwrap();
    assert_eq!(first.tags, vec!["v1.0"]);
    assert!(first.parents.is_empty());
    let third = log.iter().find(|c| c.subject == "third commit").unwrap();
    assert!(third.branches.contains(&"origin/main".to_string()));
    assert_eq!(repo.log(2).unwrap().len(), 2);
}

#[test]
fn conflict_is_detected() {
    let t = TempRepo::new("conflict");
    git(&t.dir, &["init", "-q", "-b", "main"]);
    write(&t.dir, "a.txt", "base\n");
    git(&t.dir, &["add", "."]);
    git(&t.dir, &["commit", "-q", "-m", "base"]);
    git(&t.dir, &["switch", "-q", "-c", "other"]);
    write(&t.dir, "a.txt", "other\n");
    git(&t.dir, &["commit", "-q", "-am", "other"]);
    git(&t.dir, &["switch", "-q", "main"]);
    write(&t.dir, "a.txt", "main\n");
    git(&t.dir, &["commit", "-q", "-am", "main"]);
    // The merge fails on purpose; that produces the conflict.
    // The identity is passed explicitly: without a global git config (as in CI)
    // git would otherwise stop before the merge.
    let merge = Command::new("git")
        .arg("-C")
        .arg(&t.dir)
        .args([
            "-c",
            "user.name=Test",
            "-c",
            "user.email=test@example.invalid",
        ])
        .args(["merge", "-q", "other"])
        .output()
        .unwrap();
    assert!(
        !merge.status.success(),
        "the merge should stop on a conflict"
    );
    assert!(
        String::from_utf8_lossy(&merge.stdout).contains("CONFLICT"),
        "unexpected output: {}{}",
        String::from_utf8_lossy(&merge.stdout),
        String::from_utf8_lossy(&merge.stderr)
    );

    let s = Repo::open(&t.dir).unwrap().status().unwrap();
    assert_eq!(s.changes.len(), 1);
    assert!(s.changes[0].conflicted);
    assert_eq!(s.changes[0].path, "a.txt");
}

/// The overview reads everything at the same time; it must say the same as one by one.
#[test]
fn overview_equals_the_separate_reads() {
    let temp = TempRepo::new("overview");
    let dir = temp.sub("r");
    git(&dir, &["init", "-q", "-b", "main"]);
    let repo = Repo::open(&dir).unwrap();
    let empty = repo.overview(10).unwrap();
    assert!(empty.commits.is_empty() && empty.status.head.is_none());

    for (key, value) in [
        ("user.name", "Test"),
        ("user.email", "test@example.invalid"),
        ("commit.gpgsign", "false"),
        ("remote.origin.url", "https://example.invalid/r.git"),
        ("tak.account", "work"),
    ] {
        git(&dir, &["config", key, value]);
    }
    for name in ["a.txt", "b.txt", "gone.txt"] {
        write(&dir, name, "one\n");
    }
    git(&dir, &["add", "."]);
    git(&dir, &["commit", "-q", "-m", "first"]);
    write(&dir, "a.txt", "stashed\n");
    git(&dir, &["stash", "-q"]);
    write(&dir, "a.txt", "local\n");
    std::fs::remove_file(dir.join("gone.txt")).unwrap();
    for name in ["a.txt", "b.txt", "gone.txt"] {
        repo.keep_local(name).unwrap();
    }
    write(&dir, "new.txt", "x\n");

    let all = repo.overview(10).unwrap();
    assert_eq!(all.status, repo.status().unwrap());
    assert_eq!(all.status.head.as_deref(), Some(all.commits[0].id.as_str()));
    assert_eq!(all.branches, repo.branches().unwrap());
    assert_eq!(all.commits, repo.log(10).unwrap());
    assert_eq!(all.stashes, repo.stashes().unwrap());
    assert_eq!(all.operation, None);
    assert_eq!(all.settings.remotes, repo.remote_urls().unwrap());
    assert_eq!(all.settings.account_id, repo.account_id().unwrap());
    let identity = repo.identity().unwrap();
    assert_eq!(all.settings.user_name, identity.name);
    assert_eq!(all.settings.user_email, identity.email);
    let kept: Vec<(&str, bool)> = all
        .kept
        .iter()
        .map(|k| (k.path.as_str(), k.changed))
        .collect();
    assert_eq!(
        kept,
        [("a.txt", true), ("b.txt", false), ("gone.txt", true)]
    );
}
