//! Branches, remotes, opzijzetten, weggooien, stagen per regel, amend, force-push met
//! lease, reset, cherry-pick, revert, merge, rebase en conflicten, tegen echte repositories.

use std::path::{Path, PathBuf};
use std::process::Command;

use tak::git::{
    ConflictSegment, GitError, OperationKind, Outcome, Repo, ResetMode, Side, StashScope,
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

/// Een repository met een identiteit, zodat Tak zelf kan committen.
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

/// Een kale "remote" en een kloon daarvan.
fn with_remote(temp: &Temp, name: &str) -> (PathBuf, PathBuf, Repo) {
    let remote = temp.sub(&format!("{name}-remote.git"));
    git(&remote, &["init", "-q", "--bare", "-b", "main"]);
    let work = temp.sub(name);
    let repo = init(&work);
    commit(&work, "a.txt", "een\n", "eerste");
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
fn branches_maken_hernoemen_en_verwijderen() {
    let temp = Temp::new("branches");
    let (remote, work, repo) = with_remote(&temp, "w");

    // Maken zonder en met uitchecken; vanaf een remote branch zonder upstream.
    repo.create_branch("feature/team/x", "HEAD", false).unwrap();
    assert_eq!(repo.status().unwrap().branch.as_deref(), Some("main"));
    repo.create_branch("feature/team/y", "origin/main", true)
        .unwrap();
    assert_eq!(
        repo.status().unwrap().branch.as_deref(),
        Some("feature/team/y")
    );
    assert_eq!(
        repo.status().unwrap().upstream,
        None,
        "geen upstream naar main"
    );
    assert_eq!(
        refused(
            repo.create_branch("feature/team/x", "HEAD", false)
                .unwrap_err()
        ),
        "branch_exists"
    );
    for bad in ["", "-d", "a b", "a..b", "x~1", "kapot/"] {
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

    // Publiceren en op de remote hernoemen.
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

    // Verwijderen: eerst zien wat alleen hier staat, daarna terugzetten kan met de oude tip.
    git(&work, &["switch", "-q", "feature/team/x"]);
    let only = commit(&work, "b.txt", "b\n", "alleen hier");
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

    // Ook op de remote verwijderen, en een remote branch los verwijderen.
    repo.delete_branch("feature/team/z", true).unwrap();
    assert!(!git(&remote, &["branch", "--list"]).contains("feature/team/z"));
    repo.publish_branch("feature/team/x").unwrap();
    git(&work, &["fetch", "-q", "origin"]);
    repo.delete_remote_branch("origin/feature/team/x").unwrap();
    assert!(!git(&remote, &["branch", "--list"]).contains("feature/team/x"));
    assert_eq!(
        refused(
            repo.delete_remote_branch("origin/bestaat-niet")
                .unwrap_err()
        ),
        "unknown_branch"
    );
}

#[test]
fn remotes_beheren() {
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
        refused(repo.add_remote("lokaal", "/tmp/elders").unwrap_err()),
        "clone_url"
    );
    assert_eq!(
        refused(repo.add_remote("-x", "https://a/b").unwrap_err()),
        "bad_remote_name"
    );
    repo.set_remote_url("fork", "git@github.com:o/r.git")
        .unwrap();
    repo.rename_remote("fork", "boven").unwrap();
    let remotes = repo.remote_urls().unwrap();
    assert!(remotes.contains(&("boven".to_string(), "git@github.com:o/r.git".to_string())));
    repo.remove_remote("boven").unwrap();
    assert_eq!(
        refused(repo.remove_remote("boven").unwrap_err()),
        "unknown_remote"
    );
}

#[test]
fn amend_en_force_push_met_lease() {
    let temp = Temp::new("lease");
    let (remote, work, repo) = with_remote(&temp, "w");
    commit(&work, "a.txt", "twee\n", "tweede");
    git(&work, &["push", "-q"]);
    let (message, pushed) = repo.last_commit().unwrap();
    assert_eq!((message.as_str(), pushed), ("tweede", true));

    // Amend van een gepushte commit: daarna lopen lokaal en remote uiteen.
    write(&work, "c.txt", "c\n");
    repo.stage(&["c.txt"]).unwrap();
    repo.amend("tweede, verbeterd").unwrap();
    let state = repo.push_state().unwrap();
    assert!(state.needs_force);
    assert_eq!(
        state
            .overwritten
            .iter()
            .map(|c| c.subject.as_str())
            .collect::<Vec<_>>(),
        ["tweede"]
    );
    let expected = state.expected.clone().unwrap();

    // Iemand anders pusht intussen: de lease houdt de force-push tegen.
    let other = temp.0.join("ander");
    git(
        &temp.0,
        &[
            "clone",
            "-q",
            remote.to_str().unwrap(),
            other.to_str().unwrap(),
        ],
    );
    commit(&other, "d.txt", "d\n", "van iemand anders");
    git(&other, &["push", "-q"]);
    git(&work, &["fetch", "-q"]);
    assert_eq!(
        refused(repo.push_force_with_lease(&expected).unwrap_err()),
        "lease_changed"
    );
    assert!(git(&remote, &["log", "--format=%s", "main"]).contains("van iemand anders"));

    // Met de stand die de gebruiker nu ziet lukt het wel.
    let fresh = repo.push_state().unwrap().expected.unwrap();
    repo.push_force_with_lease(&fresh).unwrap();
    assert_eq!(
        git(&remote, &["log", "-1", "--format=%s", "main"]),
        "tweede, verbeterd"
    );
    assert!(!repo.push_state().unwrap().needs_force);
    assert_eq!(refused(repo.amend("  ").unwrap_err()), "empty_message");
}

#[test]
fn opzijzetten_en_weggooien_met_kopie() {
    let temp = Temp::new("stash");
    let work = temp.sub("w");
    let repo = init(&work);
    commit(&work, "a.txt", "een\n", "eerste");
    write(&work, "a.txt", "gewijzigd\n");
    write(&work, "nieuw.txt", "nieuw\n");
    assert!(repo
        .stash_push(
            "WIP: proef",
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
        list[0].message.ends_with("WIP: proef"),
        "{}",
        list[0].message
    );
    assert!(
        !repo
            .stash_push(
                "leeg",
                StashScope::All {
                    include_untracked: true,
                    keep_index: false
                }
            )
            .unwrap(),
        "niets om op te slaan"
    );
    // Een verouderde verwijzing wordt geweigerd.
    assert_eq!(
        refused(repo.stash_pop(0, &"0".repeat(40)).unwrap_err()),
        "stash_moved"
    );
    assert_eq!(repo.stash_pop(0, &list[0].id).unwrap(), Outcome::Done);
    assert_eq!(read(&work, "a.txt"), "gewijzigd\n");
    assert!(work.join("nieuw.txt").exists());

    // Weggooien van één bestand, ook een nieuw bestand; de kopie staat in de lijst.
    repo.discard(&["a.txt", "nieuw.txt"]).unwrap();
    assert_eq!(read(&work, "a.txt"), "een\n");
    assert!(!work.join("nieuw.txt").exists());
    let list = repo.stashes().unwrap();
    assert!(
        list[0]
            .message
            .contains("Discarded by Tak: a.txt, nieuw.txt"),
        "{}",
        list[0].message
    );
    repo.stash_pop(0, &list[0].id).unwrap();
    assert_eq!(read(&work, "a.txt"), "gewijzigd\n");
    // Alles weggooien, en de kopie weer weggooien.
    repo.discard_all().unwrap();
    assert!(repo.status().unwrap().changes.is_empty());
    let list = repo.stashes().unwrap();
    repo.stash_drop(0, &list[0].id).unwrap();
    assert!(repo.stashes().unwrap().is_empty());
    assert_eq!(refused(repo.discard_all().unwrap_err()), "nothing_to_save");
    assert_eq!(
        refused(repo.discard(&["../buiten"]).unwrap_err()),
        "bad_path"
    );
}

#[test]
fn stagen_unstagen_en_weggooien_per_regel() {
    let temp = Temp::new("regels");
    let work = temp.sub("w");
    let repo = init(&work);
    commit(&work, "a.txt", "een\ntwee\ndrie\nvier\n", "eerste");
    write(&work, "a.txt", "een\n2\ndrie\n4\n");
    let view = repo.diff_view("a.txt", false).unwrap();
    // 0 kop, 1 een, 2 -twee, 3 +2, 4 drie, 5 -vier, 6 +4
    let texts: Vec<_> = view.lines.iter().map(|l| l.text.as_str()).collect();
    assert_eq!(texts[1..], ["een", "twee", "2", "drie", "vier", "4"]);

    repo.stage_lines("a.txt", &[2, 3]).unwrap();
    assert_eq!(git(&work, &["show", ":a.txt"]), "een\n2\ndrie\nvier");
    let staged = repo.diff_view("a.txt", true).unwrap();
    assert_eq!((staged.added, staged.removed), (1, 1));
    let unstaged = repo.diff_view("a.txt", false).unwrap();
    assert_eq!((unstaged.added, unstaged.removed), (1, 1));

    // Unstagen vanuit de gestagede diff: alleen de toegevoegde regel terug.
    repo.unstage_lines("a.txt", &[2, 3]).unwrap();
    assert_eq!(git(&work, &["show", ":a.txt"]), "een\ntwee\ndrie\nvier");
    assert_eq!(
        read(&work, "a.txt"),
        "een\n2\ndrie\n4\n",
        "de werkmap blijft staan"
    );

    // Weggooien van één blok uit de werkmap; de kopie staat in de lijst.
    repo.discard_lines("a.txt", &[5, 6]).unwrap();
    assert_eq!(read(&work, "a.txt"), "een\n2\ndrie\nvier\n");
    assert!(repo.stashes().unwrap()[0]
        .message
        .contains("lines in a.txt"));
    assert_eq!(
        refused(repo.stage_lines("a.txt", &[1]).unwrap_err()),
        "nothing_selected"
    );

    // Een nieuw bestand: alleen de gekozen regels in de index.
    write(&work, "n.txt", "x\ny\nz\n");
    let view = repo.diff_view("n.txt", false).unwrap();
    assert_eq!(view.lines.len(), 4);
    repo.stage_lines("n.txt", &[1, 3]).unwrap();
    assert_eq!(git(&work, &["show", ":n.txt"]), "x\nz");
    // Binair bestand kan alleen in zijn geheel.
    std::fs::write(work.join("b.bin"), [0u8, 1, 2, 3]).unwrap();
    git(&work, &["add", "b.bin"]);
    git(&work, &["commit", "-q", "-m", "binair"]);
    std::fs::write(work.join("b.bin"), [0u8, 9, 9, 9]).unwrap();
    assert_eq!(
        refused(repo.stage_lines("b.bin", &[1]).unwrap_err()),
        "partial_not_possible"
    );
}

#[test]
fn reset_cherry_pick_en_revert() {
    let temp = Temp::new("reset");
    let (_remote, work, repo) = with_remote(&temp, "w");
    let first = git(&work, &["rev-parse", "HEAD"]);
    commit(&work, "a.txt", "twee\n", "tweede");
    git(&work, &["push", "-q"]);
    let third = commit(&work, "b.txt", "b\n", "derde");

    let check = repo.reset_check(&first).unwrap();
    assert_eq!(check.removed.len(), 2);
    assert_eq!(check.pushed, 1, "tweede is gepusht, derde niet");
    assert!(!check.dirty);

    // Harde reset met lokale wijzigingen: die gaan eerst opzij.
    write(&work, "a.txt", "lokaal\n");
    repo.reset(&first, ResetMode::Hard).unwrap();
    assert_eq!(read(&work, "a.txt"), "een\n");
    assert!(repo.stashes().unwrap()[0].message.contains("before reset"));

    // Cherry-pick zonder conflict, revert, en een cherry-pick met conflict die je afbreekt.
    assert!(repo.pick_check(&third, false).unwrap().is_empty());
    assert_eq!(repo.cherry_pick(&third).unwrap(), Outcome::Done);
    assert_eq!(read(&work, "b.txt"), "b\n");
    let picked = git(&work, &["rev-parse", "HEAD"]);
    assert_eq!(repo.revert(&picked).unwrap(), Outcome::Done);
    assert!(!work.join("b.txt").exists());

    let side = {
        git(&work, &["switch", "-q", "-c", "zij", &first]);
        let id = commit(&work, "a.txt", "zij\n", "zij");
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
fn mergen_met_conflict_en_oplossen() {
    let temp = Temp::new("merge");
    let work = temp.sub("w");
    let repo = init(&work);
    commit(&work, "a.txt", "begin\nmidden\neind\n", "basis");
    commit(&work, "weg.txt", "x\n", "weg");
    git(&work, &["switch", "-q", "-c", "zij"]);
    commit(&work, "a.txt", "begin\nzij\neind\n", "zij midden");
    write(&work, "weg.txt", "aangepast\n");
    git(&work, &["commit", "-q", "-am", "zij past weg aan"]);
    git(&work, &["switch", "-q", "main"]);
    commit(&work, "a.txt", "begin\nmain\neind\n", "main midden");
    git(&work, &["rm", "-q", "weg.txt"]);
    git(&work, &["commit", "-q", "-m", "main verwijdert weg"]);

    let check = repo.merge_check("zij").unwrap();
    assert_eq!(
        (check.incoming, check.outgoing, check.fast_forward),
        (2, 2, false)
    );
    assert_eq!(check.conflicts, ["a.txt", "weg.txt"]);

    let outcome = repo.merge("zij").unwrap();
    assert_eq!(
        outcome,
        Outcome::Conflicts(vec!["a.txt".into(), "weg.txt".into()])
    );
    let op = repo.operation().unwrap().unwrap();
    assert_eq!(op.kind, OperationKind::Merge);
    assert!(
        op.message.starts_with("Merge branch 'zij'"),
        "{}",
        op.message
    );
    assert_eq!(
        refused(repo.continue_operation().unwrap_err()),
        "unresolved_conflicts"
    );

    // Tekstconflict: per blok kiezen.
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
            assert_eq!((ours.as_str(), theirs.as_str()), ("main\n", "zij\n"));
            assert_eq!(
                (ours_label.as_str(), theirs_label.as_str()),
                ("HEAD", "zij")
            );
        }
        _ => unreachable!(),
    }
    assert_eq!(
        refused(repo.resolve_blocks("a.txt", &[]).unwrap_err()),
        "conflict_choices"
    );
    repo.resolve_blocks("a.txt", &[Side::Both]).unwrap();
    assert_eq!(read(&work, "a.txt"), "begin\nmain\nzij\neind\n");

    // Aan één kant verwijderd: geen tekstblokken, wel een kant kiezen.
    let gone = repo.conflict_file("weg.txt").unwrap();
    assert!(gone.segments.is_empty());
    assert!(!gone.has_ours && gone.has_theirs);
    repo.resolve_side("weg.txt", Side::Ours).unwrap();
    assert!(!work.join("weg.txt").exists());

    assert_eq!(repo.continue_operation().unwrap(), Outcome::Done);
    assert!(repo.operation().unwrap().is_none());
    assert_eq!(
        git(&work, &["log", "-1", "--format=%P"]).split(' ').count(),
        2,
        "een mergecommit"
    );
}

#[test]
fn rebasen_met_conflict_per_stap() {
    let temp = Temp::new("rebase");
    let work = temp.sub("w");
    let repo = init(&work);
    commit(&work, "a.txt", "a\n", "basis");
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
    // Bij een rebase is "ours" de basis (main) en "theirs" de eigen commit.
    repo.resolve_side("a.txt", Side::Theirs).unwrap();
    assert_eq!(read(&work, "a.txt"), "feature 1\n");
    assert_eq!(repo.continue_operation().unwrap(), Outcome::Done);
    assert!(repo.operation().unwrap().is_none());
    let subjects = git(&work, &["log", "--format=%s"]);
    assert_eq!(
        subjects.lines().collect::<Vec<_>>(),
        ["f2", "f1", "m1", "basis"]
    );
}

#[test]
fn controle_voor_verwijderen() {
    let temp = Temp::new("weg");
    let (_remote, work, repo) = with_remote(&temp, "w");
    let check = repo.remove_check().unwrap();
    assert_eq!(
        (check.changes, check.unpushed.len(), check.stashes),
        (0, 0, 0)
    );
    commit(&work, "a.txt", "twee\n", "niet gepusht");
    git(&work, &["switch", "-q", "-c", "los"]);
    commit(&work, "b.txt", "b\n", "ook niet");
    write(&work, "c.txt", "c\n");
    repo.stash_push(
        "bewaar",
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
        [("los".to_string(), 2), ("main".to_string(), 1)]
    );
}

#[test]
fn alleen_gestagede_wijzigingen_opzijzetten() {
    let temp = Temp::new("stash-staged");
    let work = temp.sub("w");
    let repo = init(&work);
    commit(&work, "a.txt", "een\n", "eerste");
    commit(&work, "b.txt", "twee\n", "tweede");
    write(&work, "a.txt", "gestaged\n");
    write(&work, "b.txt", "niet gestaged\n");
    assert!(
        !repo
            .stash_push("niets gestaged", StashScope::Staged)
            .unwrap(),
        "zonder gestagede wijzigingen gebeurt er niets"
    );
    repo.stage(&["a.txt"]).unwrap();
    assert!(repo.stash_push("alleen a", StashScope::Staged).unwrap());
    assert_eq!(read(&work, "a.txt"), "een\n");
    assert_eq!(read(&work, "b.txt"), "niet gestaged\n");
    let changes = repo.status().unwrap().changes;
    assert_eq!(changes.len(), 1);
    assert_eq!(changes[0].path, "b.txt");
    assert_eq!(repo.stashes().unwrap().len(), 1);
}
