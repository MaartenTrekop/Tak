//! Commits opschonen (interactieve rebase), tegen echte repositories.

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

/// main: basis, dan A (a.txt), B (b.txt), C (c.txt, "WIP"), D (a.txt wijziging, "fixup! A").
fn sample(temp: &Temp, name: &str) -> (PathBuf, Repo, String, [String; 4]) {
    let dir = temp.sub(name);
    let repo = init(&dir);
    let base = commit(&dir, "basis.txt", "basis\n", "basis");
    let a = commit(&dir, "a.txt", "a1\n", "A toevoegen");
    let b = commit(&dir, "b.txt", "b1\n", "B toevoegen");
    let c = commit(&dir, "c.txt", "c1\n", "WIP");
    let d = commit(&dir, "a.txt", "a2\n", "fixup! A toevoegen");
    (dir, repo, base, [a, b, c, d])
}

#[test]
fn info_herkent_fixups_en_weigert_merges() {
    let temp = Temp::new("info");
    let (dir, repo, base, [a, b, _c, d]) = sample(&temp, "r");
    let info = repo.cleanup_info(&a).unwrap();
    assert_eq!(info.base, base);
    assert_eq!(info.branch, "main");
    assert_eq!(info.commits.len(), 4);
    assert_eq!(info.commits[0].id, d, "nieuwste eerst");
    assert_eq!(info.commits[0].fixup_of.as_deref(), Some(a.as_str()));
    assert!(!info.commits[0].squash);
    assert!(!info.dirty);
    // De allereerste commit kan niet mee.
    assert_eq!(
        refused(repo.cleanup_info(&base).unwrap_err()),
        "root_commit"
    );
    // Een merge in het bereik wordt geweigerd.
    git(&dir, &["checkout", "-q", "-b", "zij", &b]);
    commit(&dir, "z.txt", "z\n", "zij");
    git(&dir, &["checkout", "-q", "main"]);
    git(&dir, &["merge", "-q", "--no-edit", "--no-ff", "zij"]);
    assert_eq!(
        refused(repo.cleanup_info(&a).unwrap_err()),
        "merge_in_range"
    );
}

#[test]
fn opschonen_zonder_conflicten_in_een_stap_en_ongedaan_maken() {
    let temp = Temp::new("schoon");
    let (dir, repo, base, [a, b, c, d]) = sample(&temp, "r");
    let tip = d.clone();
    // A + fixup D, B met nieuw bericht, C (WIP) weglaten.
    let steps = vec![
        step(&a, CleanupAction::Pick),
        step(&d, CleanupAction::Fixup),
        CleanupStep {
            id: b.clone(),
            action: CleanupAction::Reword,
            message: Some("B toevoegen\n\nmet uitleg".into()),
        },
        step(&c, CleanupAction::Drop),
    ];
    let preview = repo.cleanup_preview(&base, &tip, &steps).unwrap();
    assert!(preview.changed);
    assert!(preview.conflict_at.is_none());
    assert!(!preview.same_files, "c.txt valt weg");
    assert!(!preview.rewrites_pushed);
    assert_eq!(preview.result.len(), 2);
    assert_eq!(preview.result[0].subject, "B toevoegen");
    assert_eq!(preview.result[1].ids, vec![a.clone(), d.clone()]);
    // Er is nog niets veranderd.
    assert_eq!(git(&dir, &["rev-parse", "HEAD"]), tip);
    let CleanupResult::Done { old_tip, new_tip } = repo.cleanup_apply(&base, &tip, &steps).unwrap()
    else {
        panic!("verwacht klaar");
    };
    assert_eq!(old_tip, tip);
    assert_eq!(
        subjects(&dir, &format!("{base}..HEAD")),
        vec!["B toevoegen", "A toevoegen"]
    );
    assert_eq!(
        git(&dir, &["log", "-1", "--format=%B", "HEAD"]),
        "B toevoegen\n\nmet uitleg"
    );
    assert_eq!(git(&dir, &["log", "-1", "--format=%an", "HEAD"]), "Test");
    assert_eq!(read(&dir, "a.txt"), "a2\n");
    assert!(!dir.join("c.txt").exists());
    // Ongedaan maken zet alles terug.
    repo.cleanup_undo(&old_tip, &new_tip).unwrap();
    assert_eq!(git(&dir, &["rev-parse", "HEAD"]), tip);
    assert_eq!(read(&dir, "c.txt"), "c1\n");
}

#[test]
fn alleen_volgorde_en_samenvoegen_laat_bestanden_gelijk() {
    let temp = Temp::new("volgorde");
    let (dir, repo, base, [a, b, c, d]) = sample(&temp, "r");
    let steps = vec![
        step(&b, CleanupAction::Pick),
        step(&c, CleanupAction::Squash),
        step(&a, CleanupAction::Pick),
        step(&d, CleanupAction::Fixup),
    ];
    let preview = repo.cleanup_preview(&base, &d, &steps).unwrap();
    assert!(preview.same_files);
    assert_eq!(preview.result[1].message, "B toevoegen\n\nWIP");
    // Ongewijzigd plan: niets te doen.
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
        vec!["A toevoegen", "B toevoegen"]
    );
    assert_eq!(
        git(&dir, &["log", "-1", "--skip=1", "--format=%B", "HEAD"]),
        "B toevoegen\n\nWIP"
    );
}

#[test]
fn plan_moet_kloppen() {
    let temp = Temp::new("plan");
    let (dir, repo, base, [a, b, c, d]) = sample(&temp, "r");
    // Samenvoegen als eerste: geen commit eronder.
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
    // Een commit vergeten.
    let short = vec![step(&a, CleanupAction::Pick), step(&b, CleanupAction::Pick)];
    assert_eq!(
        refused(repo.cleanup_preview(&base, &d, &short).unwrap_err()),
        "bad_plan"
    );
    // De branch is intussen veranderd.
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
    // Lokale wijzigingen.
    let mut all_e = all.clone();
    all_e.push(step(&e, CleanupAction::Pick));
    write(&dir, "a.txt", "lokaal\n");
    assert_eq!(
        refused(repo.cleanup_apply(&base, &e, &all_e).unwrap_err()),
        "local_changes"
    );
}

#[test]
fn conflict_voorspeld_en_via_rebase_opgelost() {
    let temp = Temp::new("conflict");
    let dir = temp.sub("r");
    let repo = init(&dir);
    let base = commit(&dir, "f.txt", "een\n", "basis");
    let x = commit(&dir, "f.txt", "twee\n", "X");
    let y = commit(&dir, "f.txt", "drie\n", "Y");
    // Y eerst: Y verwacht "twee" maar vindt "een".
    let steps = vec![
        CleanupStep {
            id: y.clone(),
            action: CleanupAction::Reword,
            message: Some("Y nieuw".into()),
        },
        step(&x, CleanupAction::Pick),
    ];
    let preview = repo.cleanup_preview(&base, &y, &steps).unwrap();
    assert_eq!(preview.conflict_at.as_deref(), Some(y.as_str()));
    assert_eq!(preview.conflict_files, vec!["f.txt"]);
    let CleanupResult::Conflicts(files) = repo.cleanup_apply(&base, &y, &steps).unwrap() else {
        panic!("verwacht conflicten");
    };
    assert_eq!(files, vec!["f.txt"]);
    let op = repo.operation().unwrap().unwrap();
    assert_eq!(op.kind, OperationKind::Rebase);
    // Oplossen: "drie" houden, dan verder; X geeft daarna weer een conflict.
    write(&dir, "f.txt", "drie\n");
    git(&dir, &["add", "f.txt"]);
    let next = repo.continue_operation().unwrap();
    if let tak::git::Outcome::Conflicts(_) = next {
        write(&dir, "f.txt", "twee\n");
        git(&dir, &["add", "f.txt"]);
        repo.continue_operation().unwrap();
    }
    assert!(repo.operation().unwrap().is_none());
    assert_eq!(
        subjects(&dir, &format!("{base}..HEAD")),
        vec!["X", "Y nieuw"]
    );
}

#[test]
fn fixup_commit_maken() {
    let temp = Temp::new("fixup");
    let (dir, repo, _base, [a, ..]) = sample(&temp, "r");
    assert_eq!(
        refused(repo.commit_fixup(&a).unwrap_err()),
        "nothing_staged"
    );
    write(&dir, "b.txt", "b2\n");
    git(&dir, &["add", "b.txt"]);
    repo.commit_fixup(&a).unwrap();
    assert_eq!(
        git(&dir, &["log", "-1", "--format=%s"]),
        "fixup! A toevoegen"
    );
    let info = repo.cleanup_info(&a).unwrap();
    assert_eq!(info.commits[0].fixup_of.as_deref(), Some(a.as_str()));
}

#[test]
fn gepushte_commits_herschrijven_wordt_gemeld() {
    let temp = Temp::new("gepusht");
    let (_remote, work, repo) = with_remote(&temp, "w");
    let p = commit(&work, "p.txt", "p\n", "gepusht");
    git(&work, &["push", "-q"]);
    let q = commit(&work, "q.txt", "q\n", "lokaal");
    let base = git(&work, &["rev-parse", &format!("{p}^")]);
    let info = repo.cleanup_info(&p).unwrap();
    assert!(info.commits[1].pushed);
    assert!(!info.commits[0].pushed);
    // Alleen de lokale commit aanpassen: gepushte blijven staan.
    let local_only = vec![
        step(&p, CleanupAction::Pick),
        CleanupStep {
            id: q.clone(),
            action: CleanupAction::Reword,
            message: Some("lokaal, beter".into()),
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
fn standaard_begin_is_de_oudste_ongepushte_commit() {
    let temp = Temp::new("begin");
    let (_remote, work, repo) = with_remote(&temp, "w");
    assert_eq!(repo.cleanup_default_from().unwrap(), None);
    let p = commit(&work, "p.txt", "p\n", "eerste lokaal");
    commit(&work, "q.txt", "q\n", "tweede lokaal");
    assert_eq!(repo.cleanup_default_from().unwrap(), Some(p));
}
