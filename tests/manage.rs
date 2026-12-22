//! Branches, remotes, stash, discard, staging by line, amend, force push with
//! lease, reset, cherry-pick, revert, merge, rebase and conflicts, against real repositories.

use std::path::{Path, PathBuf};
use std::process::Command;

use tak::git::{
    ConflictSegment, GitError, OperationKind, Outcome, Repo, ResetMode, Side, StashScope,
    ThreeWayPart,
};

struct Temp(PathBuf);

impl Temp {
    fn new(name: &str) -> Temp {
        let dir = std::env::temp_dir().join(format!("tak-manage-{name}-{}", std::process::id()));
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

#[test]
fn create_rename_and_delete_branches() {
    let temp = Temp::new("branches");
    let (remote, work, repo) = with_remote(&temp, "w");

    // Create without and with checkout; from a remote branch without upstream.
    repo.create_branch("feature/team/x", "HEAD", false).unwrap();
    assert_eq!(repo.status().unwrap().branch.as_deref(), Some("main"));
    repo.create_branch("feature/team/y", "origin/main", true)
        .unwrap();
    assert_eq!(
        repo.status().unwrap().branch.as_deref(),
        Some("feature/team/y")
    );
    assert_eq!(repo.status().unwrap().upstream, None, "no upstream to main");
    assert_eq!(
        refused(
            repo.create_branch("feature/team/x", "HEAD", false)
                .unwrap_err()
        ),
        "branch_exists"
    );
    for bad in ["", "-d", "a b", "a..b", "x~1", "broken/"] {
        assert_eq!(
            refused(repo.create_branch(bad, "HEAD", false).unwrap_err()),
            "bad_branch_name",
            "{bad}"
        );
    }
    assert_eq!(
        refused(repo.create_branch("ok", "--all", false).unwrap_err()),
        "bad_commit"
    );

    // Publish and rename on the remote.
    let up = repo.publish_branch("feature/team/y").unwrap();
    assert_eq!(up, "origin/feature/team/y");
    git(&work, &["switch", "-q", "main"]);
    repo.rename_branch("feature/team/y", "feature/team/z", true)
        .unwrap();
    let heads = git(&remote, &["branch", "--list"]);
    assert!(
        heads.contains("feature/team/z") && !heads.contains("feature/team/y"),
        "{heads}"
    );
    assert_eq!(
        git(
            &work,
            &["rev-parse", "--abbrev-ref", "feature/team/z@{upstream}"]
        ),
        "origin/feature/team/z"
    );

    // Delete: first see what exists only here, then restoring is possible with the old tip.
    git(&work, &["switch", "-q", "feature/team/x"]);
    let only = commit(&work, "b.txt", "b\n", "only here");
    git(&work, &["switch", "-q", "main"]);
    let check = repo.delete_check("feature/team/x").unwrap();
    assert_eq!(
        check
            .only_here
            .iter()
            .map(|c| c.id.as_str())
            .collect::<Vec<_>>(),
        [only.as_str()]
    );
    assert!(!check.is_current);
    let tip = repo.delete_branch("feature/team/x", false).unwrap();
    assert_eq!(tip, only);
    repo.create_branch("feature/team/x", &tip, false).unwrap();
    assert_eq!(git(&work, &["rev-parse", "feature/team/x"]), only);
    assert_eq!(
        refused(repo.delete_branch("main", false).unwrap_err()),
        "current_branch"
    );

    // Also delete on the remote, and delete a remote branch on its own.
    repo.delete_branch("feature/team/z", true).unwrap();
    assert!(!git(&remote, &["branch", "--list"]).contains("feature/team/z"));
    repo.publish_branch("feature/team/x").unwrap();
    git(&work, &["fetch", "-q", "origin"]);
    repo.delete_remote_branch("origin/feature/team/x").unwrap();
    assert!(!git(&remote, &["branch", "--list"]).contains("feature/team/x"));
    assert_eq!(
        refused(
            repo.delete_remote_branch("origin/does-not-exist")
                .unwrap_err()
        ),
        "unknown_branch"
    );
}

#[test]
fn manage_remotes() {
    let temp = Temp::new("remotes");
    let (_remote, _work, repo) = with_remote(&temp, "w");
    repo.add_remote("fork", "https://github.com/o/r.git")
        .unwrap();
    assert_eq!(
        refused(
            repo.add_remote("fork", "https://github.com/o/r.git")
                .unwrap_err()
        ),
        "remote_exists"
    );
    assert_eq!(
        refused(repo.add_remote("local", "/tmp/elsewhere").unwrap_err()),
        "clone_url"
    );
    assert_eq!(
        refused(repo.add_remote("-x", "https://a/b").unwrap_err()),
        "bad_remote_name"
    );
    repo.set_remote_url("fork", "git@github.com:o/r.git")
        .unwrap();
    repo.rename_remote("fork", "upper").unwrap();
    let remotes = repo.remote_urls().unwrap();
    assert!(remotes.contains(&("upper".to_string(), "git@github.com:o/r.git".to_string())));
    repo.remove_remote("upper").unwrap();
    assert_eq!(
        refused(repo.remove_remote("upper").unwrap_err()),
        "unknown_remote"
    );
}

#[test]
fn amend_and_force_push_with_lease() {
    let temp = Temp::new("lease");
    let (remote, work, repo) = with_remote(&temp, "w");
    commit(&work, "a.txt", "two\n", "second");
    git(&work, &["push", "-q"]);
    let last = repo.last_commit().unwrap();
    assert_eq!((last.message.as_str(), last.pushed), ("second", true));

    // Amend of a pushed commit: afterwards local and remote diverge.
    write(&work, "c.txt", "c\n");
    repo.stage(&["c.txt"]).unwrap();
    assert_eq!(
        refused(repo.amend("x", &"a".repeat(40)).unwrap_err()),
        "amend_moved",
        "only the commit the user saw"
    );
    repo.amend("second, improved", &last.id).unwrap();
    let state = repo.push_state().unwrap();
    assert!(state.needs_force);
    assert_eq!(
        state
            .overwritten
            .iter()
            .map(|c| c.subject.as_str())
            .collect::<Vec<_>>(),
        ["second"]
    );
    let expected = state.expected.clone().unwrap();

    // Someone else pushes in the meantime: the lease stops the force push.
    let other = temp.0.join("other");
    git(
        &temp.0,
        &[
            "clone",
            "-q",
            remote.to_str().unwrap(),
            other.to_str().unwrap(),
        ],
    );
    commit(&other, "d.txt", "d\n", "from someone else");
    git(&other, &["push", "-q"]);
    git(&work, &["fetch", "-q"]);
    assert_eq!(
        refused(repo.push_force_with_lease(&expected).unwrap_err()),
        "lease_changed"
    );
    assert!(git(&remote, &["log", "--format=%s", "main"]).contains("from someone else"));

    // With the state the user sees now it does succeed.
    let fresh = repo.push_state().unwrap().expected.unwrap();
    repo.push_force_with_lease(&fresh).unwrap();
    assert_eq!(
        git(&remote, &["log", "-1", "--format=%s", "main"]),
        "second, improved"
    );
    assert!(!repo.push_state().unwrap().needs_force);
    assert_eq!(
        refused(repo.amend("  ", &last.id).unwrap_err()),
        "empty_message"
    );
}

#[test]
fn stash_and_discard_with_copy() {
    let temp = Temp::new("stash");
    let work = temp.sub("w");
    let repo = init(&work);
    commit(&work, "a.txt", "one\n", "first");
    write(&work, "a.txt", "changed\n");
    write(&work, "new.txt", "new\n");
    assert!(repo
        .stash_push(
            "WIP: trial",
            StashScope::All {
                include_untracked: true,
                keep_index: false
            }
        )
        .unwrap());
    assert!(repo.status().unwrap().changes.is_empty());
    let list = repo.stashes().unwrap();
    assert_eq!(list.len(), 1);
    assert!(
        list[0].message.ends_with("WIP: trial"),
        "{}",
        list[0].message
    );
    assert!(
        !repo
            .stash_push(
                "empty",
                StashScope::All {
                    include_untracked: true,
                    keep_index: false
                }
            )
            .unwrap(),
        "nothing to save"
    );
    // An outdated reference is refused.
    assert_eq!(
        refused(repo.stash_pop(0, &"0".repeat(40)).unwrap_err()),
        "stash_moved"
    );
    assert_eq!(repo.stash_pop(0, &list[0].id).unwrap(), Outcome::Done);
    assert_eq!(read(&work, "a.txt"), "changed\n");
    assert!(work.join("new.txt").exists());

    // Discarding one file, including a new file; the copy is in the list.
    repo.discard(&["a.txt", "new.txt"]).unwrap();
    assert_eq!(read(&work, "a.txt"), "one\n");
    assert!(!work.join("new.txt").exists());
    let list = repo.stashes().unwrap();
    assert!(
        list[0].message.contains("Discarded by Tak: a.txt, new.txt"),
        "{}",
        list[0].message
    );
    repo.stash_pop(0, &list[0].id).unwrap();
    assert_eq!(read(&work, "a.txt"), "changed\n");
    // Discard everything, and discard the copy again.
    repo.discard_all().unwrap();
    assert!(repo.status().unwrap().changes.is_empty());
    let list = repo.stashes().unwrap();
    repo.stash_drop(0, &list[0].id).unwrap();
    assert!(repo.stashes().unwrap().is_empty());
    assert_eq!(refused(repo.discard_all().unwrap_err()), "nothing_to_save");
    assert_eq!(
        refused(repo.discard(&["../outside"]).unwrap_err()),
        "bad_path"
    );
}

#[test]
fn stage_unstage_and_discard_per_line() {
    let temp = Temp::new("lines");
    let work = temp.sub("w");
    let repo = init(&work);
    commit(&work, "a.txt", "one\ntwo\nthree\nfour\n", "first");
    write(&work, "a.txt", "one\n2\nthree\n4\n");
    let view = repo.diff_view("a.txt", false).unwrap();
    // 0 header, 1 one, 2 -two, 3 +2, 4 three, 5 -four, 6 +4
    let texts: Vec<_> = view.lines.iter().map(|l| l.text.as_str()).collect();
    assert_eq!(texts[1..], ["one", "two", "2", "three", "four", "4"]);

    repo.stage_lines("a.txt", &[2, 3]).unwrap();
    assert_eq!(git(&work, &["show", ":a.txt"]), "one\n2\nthree\nfour");
    let staged = repo.diff_view("a.txt", true).unwrap();
    assert_eq!((staged.added, staged.removed), (1, 1));
    let unstaged = repo.diff_view("a.txt", false).unwrap();
    assert_eq!((unstaged.added, unstaged.removed), (1, 1));

    // Unstage from the staged diff: only the added line goes back.
    repo.unstage_lines("a.txt", &[2, 3]).unwrap();
    assert_eq!(git(&work, &["show", ":a.txt"]), "one\ntwo\nthree\nfour");
    assert_eq!(
        read(&work, "a.txt"),
        "one\n2\nthree\n4\n",
        "the working tree stays"
    );

    // Discard one hunk from the working tree; the copy is in the list.
    repo.discard_lines("a.txt", &[5, 6]).unwrap();
    assert_eq!(read(&work, "a.txt"), "one\n2\nthree\nfour\n");
    assert!(repo.stashes().unwrap()[0]
        .message
        .contains("lines in a.txt"));
    assert_eq!(
        refused(repo.stage_lines("a.txt", &[1]).unwrap_err()),
        "nothing_selected"
    );

    // A new file: only the selected lines in the index.
    write(&work, "n.txt", "x\ny\nz\n");
    let view = repo.diff_view("n.txt", false).unwrap();
    assert_eq!(view.lines.len(), 4);
    repo.stage_lines("n.txt", &[1, 3]).unwrap();
    assert_eq!(git(&work, &["show", ":n.txt"]), "x\nz");
    // A binary file is all or nothing.
    std::fs::write(work.join("b.bin"), [0u8, 1, 2, 3]).unwrap();
    git(&work, &["add", "b.bin"]);
    git(&work, &["commit", "-q", "-m", "binary"]);
    std::fs::write(work.join("b.bin"), [0u8, 9, 9, 9]).unwrap();
    assert_eq!(
        refused(repo.stage_lines("b.bin", &[1]).unwrap_err()),
        "partial_not_possible"
    );
}

#[test]
fn reset_cherry_pick_and_revert() {
    let temp = Temp::new("reset");
    let (_remote, work, repo) = with_remote(&temp, "w");
    let first = git(&work, &["rev-parse", "HEAD"]);
    commit(&work, "a.txt", "two\n", "second");
    git(&work, &["push", "-q"]);
    let third = commit(&work, "b.txt", "b\n", "third");

    let check = repo.reset_check(&first).unwrap();
    assert_eq!(check.removed.len(), 2);
    assert_eq!(check.pushed, 1, "second is pushed, third is not");
    assert!(!check.dirty);

    // Hard reset with local changes: they are stashed first.
    write(&work, "a.txt", "local\n");
    repo.reset(&first, ResetMode::Hard).unwrap();
    assert_eq!(read(&work, "a.txt"), "one\n");
    assert!(repo.stashes().unwrap()[0].message.contains("before reset"));

    // Cherry-pick without conflict, revert, and a cherry-pick with a conflict that you abort.
    assert!(repo.pick_check(&third, false).unwrap().is_empty());
    assert_eq!(repo.cherry_pick(&third).unwrap(), Outcome::Done);
    assert_eq!(read(&work, "b.txt"), "b\n");
    let picked = git(&work, &["rev-parse", "HEAD"]);
    assert_eq!(repo.revert(&picked).unwrap(), Outcome::Done);
    assert!(!work.join("b.txt").exists());

    let side = {
        git(&work, &["switch", "-q", "-c", "side", &first]);
        let id = commit(&work, "a.txt", "side\n", "side");
        git(&work, &["switch", "-q", "main"]);
        id
    };
    commit(&work, "a.txt", "main\n", "main past a aan");
    assert_eq!(repo.pick_check(&side, false).unwrap(), ["a.txt"]);
    assert_eq!(
        repo.cherry_pick(&side).unwrap(),
        Outcome::Conflicts(vec!["a.txt".into()])
    );
    let op = repo.operation().unwrap().unwrap();
    assert_eq!(op.kind, OperationKind::CherryPick);
    assert_eq!(
        refused(repo.cherry_pick(&side).unwrap_err()),
        "operation_in_progress"
    );
    repo.abort_operation().unwrap();
    assert!(repo.operation().unwrap().is_none());
    assert_eq!(read(&work, "a.txt"), "main\n");
    assert_eq!(
        refused(repo.continue_operation().unwrap_err()),
        "no_operation"
    );
}

#[test]
fn merge_with_conflict_and_resolve() {
    let temp = Temp::new("merge");
    let work = temp.sub("w");
    let repo = init(&work);
    commit(&work, "a.txt", "begin\nmiddle\nend\n", "base");
    commit(&work, "gone.txt", "x\n", "gone");
    git(&work, &["switch", "-q", "-c", "side"]);
    commit(&work, "a.txt", "begin\nside\nend\n", "side middle");
    write(&work, "gone.txt", "adjusted\n");
    git(&work, &["commit", "-q", "-am", "side adjusts gone"]);
    git(&work, &["switch", "-q", "main"]);
    commit(&work, "a.txt", "begin\nmain\nend\n", "main middle");
    git(&work, &["rm", "-q", "gone.txt"]);
    git(&work, &["commit", "-q", "-m", "main deletes gone"]);

    let check = repo.merge_check("side").unwrap();
    assert_eq!(
        (check.incoming, check.outgoing, check.fast_forward),
        (2, 2, false)
    );
    assert_eq!(check.conflicts, ["a.txt", "gone.txt"]);

    let outcome = repo.merge("side").unwrap();
    assert_eq!(
        outcome,
        Outcome::Conflicts(vec!["a.txt".into(), "gone.txt".into()])
    );
    let op = repo.operation().unwrap().unwrap();
    assert_eq!(op.kind, OperationKind::Merge);
    assert!(
        op.message.starts_with("Merge branch 'side'"),
        "{}",
        op.message
    );
    assert_eq!(
        refused(repo.continue_operation().unwrap_err()),
        "unresolved_conflicts"
    );

    // Text conflict: choose per hunk.
    let file = repo.conflict_file("a.txt").unwrap();
    let blocks: Vec<_> = file
        .segments
        .iter()
        .filter(|s| matches!(s, ConflictSegment::Conflict { .. }))
        .collect();
    assert_eq!(blocks.len(), 1);
    match blocks[0] {
        ConflictSegment::Conflict {
            ours,
            theirs,
            ours_label,
            theirs_label,
            ..
        } => {
            assert_eq!((ours.as_str(), theirs.as_str()), ("main\n", "side\n"));
            assert_eq!(
                (ours_label.as_str(), theirs_label.as_str()),
                ("HEAD", "side")
            );
        }
        _ => unreachable!(),
    }
    // The three-way view: base, ours and theirs from the index.
    assert_eq!(
        file.three_way.as_deref(),
        Some(
            &[
                ThreeWayPart::Same(vec!["begin\n".into()]),
                ThreeWayPart::Conflict {
                    base: vec!["middle\n".into()],
                    ours: vec!["main\n".into()],
                    theirs: vec!["side\n".into()],
                },
                ThreeWayPart::Same(vec!["end\n".into()]),
            ][..]
        )
    );
    assert_eq!(
        refused(repo.resolve_blocks("a.txt", &[]).unwrap_err()),
        "conflict_choices"
    );
    repo.resolve_blocks("a.txt", &[Side::Both]).unwrap();
    assert_eq!(read(&work, "a.txt"), "begin\nmain\nside\nend\n");

    // Deleted on one side: no text hunks, but a side can be chosen.
    let gone = repo.conflict_file("gone.txt").unwrap();
    assert!(gone.segments.is_empty());
    assert!(gone.three_way.is_none());
    assert!(!gone.has_ours && gone.has_theirs);
    repo.resolve_side("gone.txt", Side::Ours).unwrap();
    assert!(!work.join("gone.txt").exists());

    assert_eq!(repo.continue_operation().unwrap(), Outcome::Done);
    assert!(repo.operation().unwrap().is_none());
    assert_eq!(
        git(&work, &["log", "-1", "--format=%P"]).split(' ').count(),
        2,
        "a merge commit"
    );
}

#[test]
fn rebase_with_conflict_per_step() {
    let temp = Temp::new("rebase");
    let work = temp.sub("w");
    let repo = init(&work);
    commit(&work, "a.txt", "a\n", "base");
    git(&work, &["switch", "-q", "-c", "feature"]);
    commit(&work, "a.txt", "feature 1\n", "f1");
    commit(&work, "b.txt", "b\n", "f2");
    git(&work, &["switch", "-q", "main"]);
    commit(&work, "a.txt", "main\n", "m1");
    git(&work, &["switch", "-q", "feature"]);

    let check = repo.merge_check("main").unwrap();
    assert_eq!((check.incoming, check.outgoing), (1, 2));
    assert_eq!(
        repo.rebase("main").unwrap(),
        Outcome::Conflicts(vec!["a.txt".into()])
    );
    let op = repo.operation().unwrap().unwrap();
    assert_eq!(op.kind, OperationKind::Rebase);
    assert_eq!(op.step, Some((1, 2)));
    // In a rebase "ours" is the base (main) and "theirs" is the own commit.
    repo.resolve_side("a.txt", Side::Theirs).unwrap();
    assert_eq!(read(&work, "a.txt"), "feature 1\n");
    assert_eq!(repo.continue_operation().unwrap(), Outcome::Done);
    assert!(repo.operation().unwrap().is_none());
    let subjects = git(&work, &["log", "--format=%s"]);
    assert_eq!(
        subjects.lines().collect::<Vec<_>>(),
        ["f2", "f1", "m1", "base"]
    );
}

#[test]
fn check_before_delete() {
    let temp = Temp::new("gone");
    let (_remote, work, repo) = with_remote(&temp, "w");
    let check = repo.remove_check().unwrap();
    assert_eq!(
        (check.changes, check.unpushed.len(), check.stashes),
        (0, 0, 0)
    );
    commit(&work, "a.txt", "two\n", "not pushed");
    git(&work, &["switch", "-q", "-c", "loose"]);
    commit(&work, "b.txt", "b\n", "not either");
    write(&work, "c.txt", "c\n");
    repo.stash_push(
        "keep",
        StashScope::All {
            include_untracked: true,
            keep_index: false,
        },
    )
    .unwrap();
    write(&work, "d.txt", "d\n");
    let check = repo.remove_check().unwrap();
    assert_eq!(check.changes, 1);
    assert_eq!(check.stashes, 1);
    assert_eq!(
        check.unpushed,
        [("loose".to_string(), 2), ("main".to_string(), 1)]
    );
}

#[test]
fn stash_only_staged_changes() {
    let temp = Temp::new("stash-staged");
    let work = temp.sub("w");
    let repo = init(&work);
    commit(&work, "a.txt", "one\n", "first");
    commit(&work, "b.txt", "two\n", "second");
    write(&work, "a.txt", "gestaged\n");
    write(&work, "b.txt", "not staged\n");
    assert!(
        !repo
            .stash_push("nothing staged", StashScope::Staged)
            .unwrap(),
        "without staged changes nothing happens"
    );
    repo.stage(&["a.txt"]).unwrap();
    assert!(repo.stash_push("only a", StashScope::Staged).unwrap());
    assert_eq!(read(&work, "a.txt"), "one\n");
    assert_eq!(read(&work, "b.txt"), "not staged\n");
    let changes = repo.status().unwrap().changes;
    assert_eq!(changes.len(), 1);
    assert_eq!(changes[0].path, "b.txt");
    assert_eq!(repo.stashes().unwrap().len(), 1);
}

/// A branch made with `git switch -c feature/x origin/main` follows origin/main.
#[test]
fn never_touches_a_remote_branch_with_another_name() {
    let temp = Temp::new("other-upstream");
    let (remote, work, repo) = with_remote(&temp, "w");
    git(&remote, &["config", "receive.denyDeleteCurrent", "ignore"]);
    git(&work, &["switch", "-q", "-c", "feature/x", "origin/main"]);
    commit(&work, "x.txt", "x\n", "my feature");
    // Main moves on, so the branch and its upstream have gone apart.
    let other = temp.0.join("other");
    git(&temp.0, &["clone", "-q", remote.to_str().unwrap(), "other"]);
    let main = commit(&other, "c.txt", "c\n", "from a colleague");
    git(&other, &["push", "-q"]);
    git(&work, &["fetch", "-q"]);

    let state = repo.push_state().unwrap();
    assert!(!state.needs_force);
    assert_eq!(state.upstream.as_deref(), Some("origin/main"));
    assert_eq!(state.publish_as.as_deref(), Some("origin/feature/x"));
    let other_upstream = "other_upstream";
    assert_eq!(refused(repo.push().unwrap_err()), other_upstream);
    assert_eq!(
        refused(repo.push_force_with_lease(&main).unwrap_err()),
        other_upstream
    );
    assert_eq!(
        refused(
            repo.rename_branch("feature/x", "feature/y", true)
                .unwrap_err()
        ),
        other_upstream
    );
    git(&work, &["switch", "-q", "main"]);
    assert_eq!(repo.delete_check("feature/x").unwrap().upstream, None);
    assert_eq!(
        refused(repo.delete_branch("feature/x", true).unwrap_err()),
        other_upstream
    );
    assert_eq!(
        git(&work, &["branch", "--list", "feature/x"]).trim(),
        "feature/x"
    );
    assert_eq!(
        git(&remote, &["rev-parse", "main"]),
        main,
        "main is untouched"
    );

    // Published under its own name everything works, and main is still untouched.
    git(&work, &["switch", "-q", "feature/x"]);
    assert_eq!(
        repo.publish_branch("feature/x").unwrap(),
        "origin/feature/x"
    );
    assert_eq!(repo.push_state().unwrap().publish_as, None);
    repo.push().unwrap();
    assert_eq!(git(&remote, &["rev-parse", "main"]), main);
}

#[test]
fn the_default_branch_stays_on_the_remote() {
    let temp = Temp::new("default-branch");
    let (remote, work, repo) = with_remote(&temp, "w");
    git(&work, &["switch", "-q", "-c", "feature/x"]);
    assert_eq!(repo.delete_check("main").unwrap().upstream, None);
    assert_eq!(
        refused(repo.delete_branch("main", true).unwrap_err()),
        "default_branch"
    );
    assert_eq!(
        refused(repo.rename_branch("main", "old", true).unwrap_err()),
        "default_branch"
    );
    assert!(git(&remote, &["branch", "--list"]).contains("main"));
}

#[test]
fn a_branch_renamed_only_here_is_published_under_its_new_name() {
    let temp = Temp::new("local-rename");
    let (remote, work, repo) = with_remote(&temp, "w");
    git(&work, &["switch", "-q", "-c", "feature/a"]);
    repo.push().unwrap();
    repo.rename_branch("feature/a", "feature/b", false).unwrap();
    commit(&work, "q.txt", "q\n", "more");
    assert_eq!(
        repo.push_state().unwrap().publish_as.as_deref(),
        Some("origin/feature/b")
    );
    assert_eq!(refused(repo.push().unwrap_err()), "other_upstream");
    repo.publish_branch("feature/b").unwrap();
    let there = git(&remote, &["branch", "--list"]);
    assert!(there.contains("feature/a") && there.contains("feature/b"));
}

fn write_bytes(dir: &Path, name: &str, bytes: &[u8]) {
    std::fs::write(dir.join(name), bytes).unwrap();
}

/// A conflict in `l.cs` between main and `side`, with these contents.
fn clash(work: &Path, repo: &Repo, base: &[u8], side: &[u8], main: &[u8]) {
    let save = |bytes: &[u8], message: &str| {
        write_bytes(work, "l.cs", bytes);
        git(work, &["add", "l.cs"]);
        git(work, &["commit", "-q", "-m", message]);
    };
    save(base, "base");
    git(work, &["switch", "-q", "-c", "side"]);
    save(side, "side");
    git(work, &["switch", "-q", "main"]);
    save(main, "main");
    assert_eq!(
        repo.merge("side").unwrap(),
        Outcome::Conflicts(vec!["l.cs".into()])
    );
}

#[test]
fn a_windows_1252_file_keeps_its_encoding_after_a_conflict() {
    let temp = Temp::new("cp1252");
    let work = temp.sub("w");
    let repo = init(&work);
    clash(
        &work,
        &repo,
        b"// caf\xe9\r\nx\r\n",
        b"// caf\xe9\r\nside \x80\r\n",
        b"// caf\xe9\r\nmain \xfc\r\n",
    );
    let file = repo.conflict_file("l.cs").unwrap();
    assert!(!file.mixed_encoding);
    let shown = format!("{:?}", file.three_way.unwrap());
    assert!(shown.contains("café") && shown.contains("side €") && shown.contains("main ü"));

    // A character that Windows-1252 does not have is refused; nothing is written.
    let before = std::fs::read(work.join("l.cs")).unwrap();
    assert_eq!(
        refused(repo.resolve_text("l.cs", "日本\r\n").unwrap_err()),
        "encoding"
    );
    assert_eq!(std::fs::read(work.join("l.cs")).unwrap(), before);

    repo.resolve_blocks("l.cs", &[Side::Both]).unwrap();
    assert_eq!(
        std::fs::read(work.join("l.cs")).unwrap(),
        b"// caf\xe9\r\nmain \xfc\r\nside \x80\r\n"
    );
}

#[test]
fn versions_in_different_encodings_are_only_taken_whole() {
    let temp = Temp::new("mixed");
    let work = temp.sub("w");
    let repo = init(&work);
    clash(
        &work,
        &repo,
        b"caf\xe9\n",
        "café, side\n".as_bytes(),
        b"caf\xe9, main\n",
    );
    let file = repo.conflict_file("l.cs").unwrap();
    assert!(file.mixed_encoding && file.segments.is_empty() && file.three_way.is_none());
    assert_eq!(
        refused(repo.resolve_text("l.cs", "x").unwrap_err()),
        "encoding"
    );
    repo.resolve_side("l.cs", Side::Theirs).unwrap();
    assert_eq!(
        std::fs::read(work.join("l.cs")).unwrap(),
        "café, side\n".as_bytes()
    );
}

fn index_bytes(work: &Path, name: &str) -> Vec<u8> {
    Command::new("git")
        .arg("-C")
        .arg(work)
        .args(["cat-file", "blob", &format!(":{name}")])
        .output()
        .unwrap()
        .stdout
}

/// By line in a file with Windows line endings and Windows-1252 characters, also with
/// settings of the user that change how git shows a diff.
#[test]
fn by_line_in_a_windows_file() {
    for autocrlf in ["false", "true"] {
        let temp = Temp::new(&format!("win-{autocrlf}"));
        let work = temp.sub("w");
        let repo = init(&work);
        // Committed with \r\n, as in many older repositories.
        write_bytes(&work, "w.cs", b"// caf\xe9\r\nb\r\nc\r\nd\r\n");
        git(&work, &["add", "w.cs"]);
        git(&work, &["commit", "-q", "-m", "windows"]);
        for (key, value) in [
            ("core.autocrlf", autocrlf),
            ("diff.noprefix", "true"),
            ("diff.mnemonicPrefix", "true"),
        ] {
            git(&work, &["config", key, value]);
        }
        let changed = b"// caf\xe9\r\nB \xfc\r\nc\r\nD\r\n";
        write_bytes(&work, "w.cs", changed);

        // 0 header, 1 café, 2 -b, 3 +B ü, 4 c, 5 -d, 6 +D
        let shown = repo.diff_view("w.cs", false).unwrap();
        assert_eq!(shown.lines[1].text, "// café");
        assert_eq!(shown.lines[3].text, "B ü");
        repo.stage_lines("w.cs", &[2, 3]).unwrap();
        assert_eq!(
            index_bytes(&work, "w.cs"),
            b"// caf\xe9\r\nB \xfc\r\nc\r\nd\r\n",
            "autocrlf={autocrlf}"
        );
        repo.unstage_lines("w.cs", &[2, 3]).unwrap();
        assert_eq!(index_bytes(&work, "w.cs"), b"// caf\xe9\r\nb\r\nc\r\nd\r\n");
        repo.discard_lines("w.cs", &[5, 6]).unwrap();
        assert_eq!(
            std::fs::read(work.join("w.cs")).unwrap(),
            b"// caf\xe9\r\nB \xfc\r\nc\r\nd\r\n"
        );
    }
}

#[test]
fn part_of_a_new_file_is_stored_like_git_would() {
    let temp = Temp::new("new-crlf");
    let work = temp.sub("w");
    let repo = init(&work);
    commit(&work, "a.txt", "a\n", "first");
    git(&work, &["config", "core.autocrlf", "true"]);
    write_bytes(&work, "n.txt", b"one\r\ntwo\r\nthree\r\n");
    repo.stage_lines("n.txt", &[1, 3]).unwrap();
    assert_eq!(index_bytes(&work, "n.txt"), b"one\nthree\n");
}
