//! Runs the rules and the file preview against a real remote with two clones.

use std::path::{Path, PathBuf};
use std::process::Command;

use tak::git::{LineKind, Repo};
use tak::rules::{evaluate, update_branch, Action, Rule, RuleError, RuleStore, Step, Trigger};

struct Temp {
    dir: PathBuf,
}

impl Temp {
    fn new(name: &str) -> Temp {
        let dir = std::env::temp_dir().join(format!("tak-rules-{name}-{}", std::process::id()));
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
    git(dir, &["config", "core.autocrlf", "false"]);
}

fn write(dir: &Path, name: &str, text: &str) {
    std::fs::write(dir.join(name), text).unwrap();
}

fn commit(dir: &Path, file: &str, text: &str, message: &str) {
    write(dir, file, text);
    git(dir, &["add", "."]);
    git(dir, &["commit", "-q", "-m", message]);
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
    commit(&seed, "a.txt", "one\ntwo\nthree\n", "first commit");
    git(&seed, &["push", "-q", origin.to_str().unwrap(), "main"]);
    for name in ["me", "colleague"] {
        git(&t.dir, &["clone", "-q", origin.to_str().unwrap(), name]);
        identity(&t.dir.join(name));
    }
    (t.dir.join("me"), t.dir.join("colleague"))
}

fn rule(action: Action, pattern: &str, base: Option<&str>) -> Rule {
    Rule {
        id: "rule".into(),
        name: "Testregel".into(),
        action,
        pattern: pattern.into(),
        base: base.map(String::from),
        trigger: Trigger::Manual,
        enabled: true,
    }
}

fn find<'a>(steps: &'a [Step], branch: &str) -> &'a Step {
    steps
        .iter()
        .find(|s| s.branch == branch)
        .unwrap_or_else(|| panic!("no step for {branch}: {steps:?}"))
}

#[test]
fn rules_stored_in_the_git_dir() {
    let t = Temp::new("store");
    let (me, _) = setup(&t);
    let repo = Repo::open(&me).unwrap();
    let store = RuleStore::for_repo(&repo).unwrap();
    assert!(store.list().unwrap().is_empty());

    let mut r = rule(Action::MergeBase, "feature/*", Some("main"));
    r.trigger = Trigger::AfterFetch;
    store.save(&r).unwrap();
    let mut ff = rule(Action::FastForward, "main", None);
    ff.id = "main-sync".into();
    ff.enabled = false;
    store.save(&ff).unwrap();
    assert_eq!(store.list().unwrap(), vec![r.clone(), ff.clone()]);

    // The file lives in .git so it never ends up in a commit or in the status.
    assert!(me.join(".git").join("tak-rules").exists());
    assert!(repo.status().unwrap().is_clean());

    store.remove("rule").unwrap();
    assert_eq!(store.list().unwrap(), vec![ff]);
    assert!(matches!(store.remove("rule"), Err(RuleError::Unknown(_))));
    let mut bad = r;
    bad.pattern = "--all".into();
    assert_eq!(store.save(&bad).unwrap_err().code(), "rule_pattern");
}

#[test]
fn fast_forward_without_touching_the_worktree() {
    let t = Temp::new("ff");
    let (me, colleague) = setup(&t);
    let repo = Repo::open(&me).unwrap();
    // I am working on a feature branch; so main is not checked out.
    git(&me, &["switch", "-q", "-c", "feature/x"]);
    write(&me, "busy.txt", "not committed\n");

    commit(&colleague, "c.txt", "x\n", "colleague 1");
    commit(&colleague, "c.txt", "y\n", "colleague 2");
    git(&colleague, &["push", "-q"]);
    repo.fetch().unwrap();

    let r = rule(Action::FastForward, "*", None);
    let before = git(&me, &["rev-parse", "main"]);

    // Dry run: says what would happen and changes nothing.
    let dry = evaluate(&repo, &r, false).unwrap();
    assert_eq!(find(&dry, "main").code, "would_fast_forward");
    assert_eq!(find(&dry, "main").count, 2);
    assert_eq!(find(&dry, "feature/x").code, "no_upstream");
    assert!(dry.iter().all(|s| !s.changed));
    assert_eq!(git(&me, &["rev-parse", "main"]), before);

    let done = evaluate(&repo, &r, true).unwrap();
    assert_eq!(find(&done, "main").code, "fast_forwarded");
    assert!(find(&done, "main").changed);
    assert_eq!(
        git(&me, &["rev-parse", "main"]),
        git(&me, &["rev-parse", "origin/main"])
    );
    // My branch and my uncommitted file are untouched.
    assert_eq!(git(&me, &["branch", "--show-current"]), "feature/x");
    assert_eq!(
        std::fs::read_to_string(me.join("busy.txt")).unwrap(),
        "not committed\n"
    );

    assert_eq!(
        find(&evaluate(&repo, &r, true).unwrap(), "main").code,
        "up_to_date"
    );

    // Diverged: the rule stops and changes nothing.
    git(&me, &["switch", "-q", "main"]);
    commit(&me, "d.txt", "z\n", "mine");
    commit(&colleague, "c.txt", "w\n", "colleague 3");
    git(&colleague, &["push", "-q"]);
    repo.fetch().unwrap();
    let head = git(&me, &["rev-parse", "main"]);
    let stopped = evaluate(&repo, &r, true).unwrap();
    assert_eq!(find(&stopped, "main").code, "diverged");
    assert!(find(&stopped, "main").blocked);
    assert_eq!(git(&me, &["rev-parse", "main"]), head);
}

#[test]
fn merge_base_without_checkout_and_stop_on_conflict() {
    let t = Temp::new("merge");
    let (me, _) = setup(&t);
    let repo = Repo::open(&me).unwrap();

    git(&me, &["switch", "-q", "-c", "feature/clean"]);
    commit(&me, "clean.txt", "new file\n", "work without clash");
    git(&me, &["switch", "-q", "-c", "feature/clash", "main"]);
    commit(&me, "a.txt", "one\nFEATURE\nthree\n", "same line as main");
    git(&me, &["switch", "-q", "-c", "feature/empty", "main"]);
    git(&me, &["switch", "-q", "main"]);
    commit(&me, "a.txt", "one\nMAIN\nthree\n", "main changes line two");
    write(&me, "busy.txt", "not committed\n");

    let r = rule(Action::MergeBase, "feature/*", Some("main"));
    let tips = |names: &[&str]| -> Vec<String> {
        names.iter().map(|n| git(&me, &["rev-parse", n])).collect()
    };
    let all = ["feature/clean", "feature/clash", "feature/empty"];
    let before = tips(&all);

    let dry = evaluate(&repo, &r, false).unwrap();
    assert_eq!(find(&dry, "feature/clean").code, "would_merge");
    assert_eq!(find(&dry, "feature/empty").code, "would_fast_forward");
    let conflict = find(&dry, "feature/clash");
    assert_eq!(conflict.code, "conflict");
    assert!(conflict.blocked);
    assert_eq!(conflict.files, vec!["a.txt"]);
    assert_eq!(tips(&all), before, "a dry run changes nothing");

    let done = evaluate(&repo, &r, true).unwrap();
    assert_eq!(find(&done, "feature/clean").code, "merged");
    assert_eq!(find(&done, "feature/empty").code, "fast_forwarded");
    assert_eq!(find(&done, "feature/clash").code, "conflict");
    let after = tips(&all);
    assert_ne!(after[0], before[0]);
    assert_eq!(after[1], before[1], "the clashing branch is untouched");
    assert_eq!(after[2], git(&me, &["rev-parse", "main"]));

    // The merge is a real merge commit with both parents and the content of both.
    assert_eq!(
        git(&me, &["log", "-1", "--format=%s", "feature/clean"]),
        "Merge main into feature/clean"
    );
    assert_eq!(
        git(&me, &["rev-list", "--parents", "-1", "feature/clean"])
            .split(' ')
            .count(),
        3
    );
    assert_eq!(
        git(&me, &["show", "feature/clean:a.txt"]),
        "one\nMAIN\nthree"
    );
    assert_eq!(git(&me, &["show", "feature/clean:clean.txt"]), "new file");

    // I am still on main and my working tree is untouched.
    assert_eq!(git(&me, &["branch", "--show-current"]), "main");
    assert_eq!(
        std::fs::read_to_string(me.join("busy.txt")).unwrap(),
        "not committed\n"
    );
    assert_eq!(
        find(&evaluate(&repo, &r, true).unwrap(), "feature/clean").code,
        "up_to_date"
    );

    // A base that does not exist: the rule stops right away.
    let missing = evaluate(
        &repo,
        &rule(Action::MergeBase, "feature/*", Some("does-not-exist")),
        true,
    )
    .unwrap();
    assert_eq!(missing[0].code, "base_missing");
}

#[test]
fn checked_out_branch_merges_only_with_clean_worktree() {
    let t = Temp::new("head");
    let (me, _) = setup(&t);
    let repo = Repo::open(&me).unwrap();
    git(&me, &["switch", "-q", "-c", "feature/x"]);
    commit(&me, "x.txt", "x\n", "work");
    git(&me, &["switch", "-q", "main"]);
    commit(&me, "m.txt", "m\n", "main moves on");
    git(&me, &["switch", "-q", "feature/x"]);
    let r = rule(Action::MergeBase, "feature/*", Some("main"));

    write(&me, "x.txt", "changed, not committed\n");
    let head = git(&me, &["rev-parse", "HEAD"]);
    let stopped = evaluate(&repo, &r, true).unwrap();
    assert_eq!(find(&stopped, "feature/x").code, "dirty_worktree");
    assert!(find(&stopped, "feature/x").blocked);
    assert_eq!(git(&me, &["rev-parse", "HEAD"]), head);

    git(&me, &["checkout", "-q", "--", "x.txt"]);
    assert_eq!(
        find(&evaluate(&repo, &r, true).unwrap(), "feature/x").code,
        "merged"
    );
    assert!(me.join("m.txt").exists());
}

#[test]
fn cleanup_of_merged_branches_without_upstream() {
    let t = Temp::new("cleanup");
    let (me, colleague) = setup(&t);
    let repo = Repo::open(&me).unwrap();
    for name in ["feature/done", "feature/not-done"] {
        git(&me, &["switch", "-q", "-c", name, "main"]);
        commit(&me, &format!("{}.txt", name.replace('/', "-")), "x\n", name);
        git(&me, &["push", "-q", "-u", "origin", name]);
    }
    git(&me, &["switch", "-q", "main"]);
    // feature/done is merged on the remote; then both remote branches disappear.
    git(&colleague, &["fetch", "-q"]);
    git(
        &colleague,
        &["merge", "-q", "--no-edit", "origin/feature/done"],
    );
    git(&colleague, &["push", "-q"]);
    git(
        &colleague,
        &[
            "push",
            "-q",
            "origin",
            "--delete",
            "feature/done",
            "feature/not-done",
        ],
    );
    repo.fetch().unwrap();
    repo.pull().unwrap();

    let r = rule(Action::DeleteMerged, "feature/*", Some("main"));
    let dry = evaluate(&repo, &r, false).unwrap();
    assert_eq!(find(&dry, "feature/done").code, "would_delete");
    assert_eq!(find(&dry, "feature/not-done").code, "not_merged");
    assert_eq!(
        repo.branches()
            .unwrap()
            .iter()
            .filter(|b| b.name.starts_with("feature/"))
            .count(),
        2
    );

    let done = evaluate(&repo, &r, true).unwrap();
    assert_eq!(find(&done, "feature/done").code, "deleted");
    let left: Vec<String> = repo
        .branches()
        .unwrap()
        .into_iter()
        .map(|b| b.name)
        .filter(|n| n.starts_with("feature/"))
        .collect();
    assert_eq!(
        left,
        vec!["feature/not-done"],
        "work that is not merged stays"
    );
}

#[test]
fn preview_of_a_file() {
    let t = Temp::new("diff");
    let (me, _) = setup(&t);
    let repo = Repo::open(&me).unwrap();
    write(&me, "a.txt", "one\ntwo\nthree\nfour\n");
    std::fs::create_dir_all(me.join("dir")).unwrap();
    write(&me, "dir/new.txt", "line 1\nline 2\n");
    write(&me, "image.bin", "PNG\0\0\0");
    git(&me, &["mv", "a.txt", "b.txt"]);

    // Untracked files are listed one by one, not as a directory.
    let status = repo.status().unwrap();
    assert!(status.changes.iter().any(|c| c.path == "dir/new.txt"));

    // Renamed and then a line added: the preview shows only that line, not the whole file.
    let renamed = repo.diff("b.txt").unwrap();
    assert_eq!((renamed.added, renamed.removed), (1, 0));
    assert_eq!(renamed.lines[0].kind, LineKind::Hunk);
    assert!(renamed
        .lines
        .iter()
        .any(|l| l.kind == LineKind::Context && l.text == "two"));
    assert!(renamed
        .lines
        .iter()
        .any(|l| l.kind == LineKind::Added && l.text == "four"));

    let new = repo.diff("dir/new.txt").unwrap();
    assert_eq!((new.added, new.removed), (2, 0));
    assert!(repo.diff("image.bin").unwrap().binary);

    // A path outside the working tree is not read.
    assert!(repo.diff("../seed/a.txt").unwrap().lines.is_empty());
    // A file without changes gives an empty preview.
    git(&me, &["add", "."]);
    git(&me, &["commit", "-q", "-m", "everything"]);
    assert!(repo.diff("b.txt").unwrap().lines.is_empty());
}

#[test]
fn update_one_branch_with_another() {
    let t = Temp::new("update-one");
    let (me, _) = setup(&t);
    let repo = Repo::open(&me).unwrap();

    // Two branches from main, then main moves on; we stay on main.
    git(&me, &["branch", "feature/clean"]);
    git(&me, &["switch", "-q", "-c", "feature/own"]);
    commit(&me, "own.txt", "mine\n", "own work");
    git(&me, &["switch", "-q", "-c", "feature/clash", "main"]);
    commit(&me, "a.txt", "one\nCLASH\nthree\n", "clashing work");
    git(&me, &["switch", "-q", "main"]);
    commit(&me, "a.txt", "one\nTWO\nthree\n", "main moves on");
    let main = git(&me, &["rev-parse", "main"]);

    // Only a check: nothing changes.
    let s = update_branch(&repo, "feature/clean", "main", false).unwrap();
    assert_eq!((s.code, s.count), ("would_fast_forward", 1));
    let s = update_branch(&repo, "feature/own", "main", false).unwrap();
    assert_eq!(s.code, "would_merge");
    let s = update_branch(&repo, "feature/clash", "main", false).unwrap();
    assert_eq!(
        (s.code, s.blocked, s.files.clone()),
        ("conflict", true, vec!["a.txt".to_string()])
    );

    // For real, without checking anything out.
    let s = update_branch(&repo, "feature/clean", "main", true).unwrap();
    assert!(s.changed);
    assert_eq!(git(&me, &["rev-parse", "feature/clean"]), main);
    let s = update_branch(&repo, "feature/own", "main", true).unwrap();
    assert_eq!(s.code, "merged");
    git(&me, &["merge-base", "--is-ancestor", "main", "feature/own"]);
    let before = git(&me, &["rev-parse", "feature/clash"]);
    let s = update_branch(&repo, "feature/clash", "main", true).unwrap();
    assert_eq!(s.code, "conflict");
    assert_eq!(
        git(&me, &["rev-parse", "feature/clash"]),
        before,
        "a conflict changes nothing"
    );
    assert_eq!(git(&me, &["branch", "--show-current"]), "main");

    // Up to date, and unknown names.
    assert_eq!(
        update_branch(&repo, "feature/clean", "main", true)
            .unwrap()
            .code,
        "up_to_date"
    );
    assert!(update_branch(&repo, "nope", "main", false).is_err());
    assert!(update_branch(&repo, "feature/own", "nope", false).is_err());
}

#[test]
fn a_branch_open_in_another_worktree_is_left_alone() {
    let t = Temp::new("worktree");
    let (me, _) = setup(&t);
    let repo = Repo::open(&me).unwrap();
    let there = t.dir.join("there");
    git(&me, &["branch", "feature/empty"]);
    git(
        &me,
        &[
            "worktree",
            "add",
            "-q",
            there.to_str().unwrap(),
            "feature/empty",
        ],
    );
    commit(&me, "n.txt", "n\n", "new on main");
    let before = git(&me, &["rev-parse", "feature/empty"]);
    let r = rule(Action::MergeBase, "feature/*", Some("main"));
    let done = evaluate(&repo, &r, true).unwrap();
    assert_eq!(find(&done, "feature/empty").code, "in_worktree");
    assert!(find(&done, "feature/empty").blocked);
    assert_eq!(git(&me, &["rev-parse", "feature/empty"]), before);
    assert!(git(&there, &["status", "--short"]).is_empty());

    // With work of its own (a real merge) the same.
    commit(&there, "own.txt", "x\n", "own work");
    let done = evaluate(&repo, &r, true).unwrap();
    assert_eq!(find(&done, "feature/empty").code, "in_worktree");

    // Without that folder it works as usual.
    std::fs::remove_dir_all(&there).unwrap();
    let done = evaluate(&repo, &r, true).unwrap();
    assert_eq!(find(&done, "feature/empty").code, "merged");
}

/// Azure DevOps and GitHub can squash a pull request: one new commit on main.
#[test]
fn squash_merged_branches_are_cleaned_up_too() {
    let t = Temp::new("squash");
    let (me, _) = setup(&t);
    let repo = Repo::open(&me).unwrap();
    for name in ["feature/squashed", "feature/open", "feature/undone"] {
        git(&me, &["switch", "-q", "-c", name, "main"]);
        let file = format!("{}.txt", name.replace('/', "-"));
        commit(&me, &file, "1\n", "one");
        commit(&me, &file, "1\n2\n", "two");
        git(&me, &["push", "-q", "-u", "origin", name]);
    }
    // Everything taken back again: no change of its own, but never merged either.
    git(&me, &["rm", "-q", "feature-undone.txt"]);
    git(&me, &["commit", "-q", "-m", "take back"]);
    git(&me, &["switch", "-q", "main"]);
    git(&me, &["merge", "-q", "--squash", "feature/squashed"]);
    git(&me, &["commit", "-q", "-m", "Merged PR 12"]);
    commit(&me, "later.txt", "x\n", "work after that");
    git(&me, &["push", "-q"]);
    git(
        &me,
        &[
            "push",
            "-q",
            "origin",
            "--delete",
            "feature/squashed",
            "feature/open",
            "feature/undone",
        ],
    );

    let tip = git(&me, &["rev-parse", "feature/squashed"]);
    let r = rule(Action::DeleteMerged, "feature/*", Some("main"));
    let dry = evaluate(&repo, &r, false).unwrap();
    assert_eq!(find(&dry, "feature/squashed").code, "would_delete_squashed");
    assert_eq!(find(&dry, "feature/open").code, "not_merged");
    assert_eq!(find(&dry, "feature/undone").code, "not_merged");

    let done = evaluate(&repo, &r, true).unwrap();
    let gone = find(&done, "feature/squashed");
    assert_eq!(gone.code, "deleted_squashed");
    assert_eq!(gone.tip.as_deref(), Some(tip.as_str()));
    // With that commit id the branch can come back.
    repo.create_branch("feature/squashed", &tip, false).unwrap();
    assert_eq!(git(&me, &["rev-parse", "feature/squashed"]), tip);

    // Main changed the same lines since: too uncertain, so the branch stays.
    git(&me, &["config", "branch.feature/squashed.remote", "origin"]);
    git(
        &me,
        &[
            "config",
            "branch.feature/squashed.merge",
            "refs/heads/feature/squashed",
        ],
    );
    commit(&me, "feature-squashed.txt", "other\n", "changed since");
    let dry = evaluate(&repo, &r, false).unwrap();
    assert_eq!(find(&dry, "feature/squashed").code, "not_merged");
}
