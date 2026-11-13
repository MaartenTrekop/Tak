//! Draait de regels en het bestandsvoorbeeld tegen een echte remote met twee klonen.

use std::path::{Path, PathBuf};
use std::process::Command;

use tak::git::{LineKind, Repo};
use tak::rules::{evaluate, Action, Rule, RuleError, RuleStore, Step, Trigger};

struct Temp {
    dir: PathBuf,
}

impl Temp {
    fn new(name: &str) -> Temp {
        let dir = std::env::temp_dir().join(format!("tak-regels-{name}-{}", std::process::id()));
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
    commit(&seed, "a.txt", "een\ntwee\ndrie\n", "eerste commit");
    git(&seed, &["push", "-q", origin.to_str().unwrap(), "main"]);
    for name in ["ik", "collega"] {
        git(&t.dir, &["clone", "-q", origin.to_str().unwrap(), name]);
        identity(&t.dir.join(name));
    }
    (t.dir.join("ik"), t.dir.join("collega"))
}

fn rule(action: Action, pattern: &str, base: Option<&str>) -> Rule {
    Rule {
        id: "regel".into(),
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
        .unwrap_or_else(|| panic!("geen stap voor {branch}: {steps:?}"))
}

#[test]
fn regels_opslaan_in_de_git_map() {
    let t = Temp::new("store");
    let (ik, _) = setup(&t);
    let repo = Repo::open(&ik).unwrap();
    let store = RuleStore::for_repo(&repo).unwrap();
    assert!(store.list().unwrap().is_empty());

    let mut r = rule(Action::MergeBase, "feature/*", Some("main"));
    r.trigger = Trigger::AfterFetch;
    store.save(&r).unwrap();
    let mut ff = rule(Action::FastForward, "main", None);
    ff.id = "main-bij".into();
    ff.enabled = false;
    store.save(&ff).unwrap();
    assert_eq!(store.list().unwrap(), vec![r.clone(), ff.clone()]);

    // Het bestand staat in .git en komt dus niet in een commit of in de status.
    assert!(ik.join(".git").join("tak-rules").exists());
    assert!(repo.status().unwrap().is_clean());

    store.remove("regel").unwrap();
    assert_eq!(store.list().unwrap(), vec![ff]);
    assert!(matches!(store.remove("regel"), Err(RuleError::Unknown(_))));
    let mut bad = r;
    bad.pattern = "--all".into();
    assert_eq!(store.save(&bad).unwrap_err().code(), "rule_pattern");
}

#[test]
fn vooruitzetten_zonder_de_werkmap_aan_te_raken() {
    let t = Temp::new("ff");
    let (ik, collega) = setup(&t);
    let repo = Repo::open(&ik).unwrap();
    // Ik werk op een feature-branch; main is dus niet uitgecheckt.
    git(&ik, &["switch", "-q", "-c", "feature/x"]);
    write(&ik, "bezig.txt", "niet gecommit\n");

    commit(&collega, "c.txt", "x\n", "collega 1");
    commit(&collega, "c.txt", "y\n", "collega 2");
    git(&collega, &["push", "-q"]);
    repo.fetch().unwrap();

    let r = rule(Action::FastForward, "*", None);
    let before = git(&ik, &["rev-parse", "main"]);

    // Droogloop: zegt wat er zou gebeuren en verandert niets.
    let dry = evaluate(&repo, &r, false).unwrap();
    assert_eq!(find(&dry, "main").code, "would_fast_forward");
    assert_eq!(find(&dry, "main").count, 2);
    assert_eq!(find(&dry, "feature/x").code, "no_upstream");
    assert!(dry.iter().all(|s| !s.changed));
    assert_eq!(git(&ik, &["rev-parse", "main"]), before);

    let done = evaluate(&repo, &r, true).unwrap();
    assert_eq!(find(&done, "main").code, "fast_forwarded");
    assert!(find(&done, "main").changed);
    assert_eq!(
        git(&ik, &["rev-parse", "main"]),
        git(&ik, &["rev-parse", "origin/main"])
    );
    // Mijn branch en mijn niet-gecommitte bestand zijn onaangeroerd.
    assert_eq!(git(&ik, &["branch", "--show-current"]), "feature/x");
    assert_eq!(
        std::fs::read_to_string(ik.join("bezig.txt")).unwrap(),
        "niet gecommit\n"
    );

    assert_eq!(
        find(&evaluate(&repo, &r, true).unwrap(), "main").code,
        "up_to_date"
    );

    // Uiteengelopen: de regel stopt en verandert niets.
    git(&ik, &["switch", "-q", "main"]);
    commit(&ik, "d.txt", "z\n", "van mij");
    commit(&collega, "c.txt", "w\n", "collega 3");
    git(&collega, &["push", "-q"]);
    repo.fetch().unwrap();
    let head = git(&ik, &["rev-parse", "main"]);
    let stopped = evaluate(&repo, &r, true).unwrap();
    assert_eq!(find(&stopped, "main").code, "diverged");
    assert!(find(&stopped, "main").blocked);
    assert_eq!(git(&ik, &["rev-parse", "main"]), head);
}

#[test]
fn basis_mergen_zonder_uitchecken_en_stoppen_bij_conflict() {
    let t = Temp::new("merge");
    let (ik, _) = setup(&t);
    let repo = Repo::open(&ik).unwrap();

    git(&ik, &["switch", "-q", "-c", "feature/schoon"]);
    commit(&ik, "schoon.txt", "nieuw bestand\n", "werk zonder botsing");
    git(&ik, &["switch", "-q", "-c", "feature/botst", "main"]);
    commit(
        &ik,
        "a.txt",
        "een\nFEATURE\ndrie\n",
        "zelfde regel als main",
    );
    git(&ik, &["switch", "-q", "-c", "feature/leeg", "main"]);
    git(&ik, &["switch", "-q", "main"]);
    commit(&ik, "a.txt", "een\nMAIN\ndrie\n", "main wijzigt regel twee");
    write(&ik, "bezig.txt", "niet gecommit\n");

    let r = rule(Action::MergeBase, "feature/*", Some("main"));
    let tips = |names: &[&str]| -> Vec<String> {
        names.iter().map(|n| git(&ik, &["rev-parse", n])).collect()
    };
    let all = ["feature/schoon", "feature/botst", "feature/leeg"];
    let before = tips(&all);

    let dry = evaluate(&repo, &r, false).unwrap();
    assert_eq!(find(&dry, "feature/schoon").code, "would_merge");
    assert_eq!(find(&dry, "feature/leeg").code, "would_fast_forward");
    let conflict = find(&dry, "feature/botst");
    assert_eq!(conflict.code, "conflict");
    assert!(conflict.blocked);
    assert_eq!(conflict.files, vec!["a.txt"]);
    assert_eq!(tips(&all), before, "een droogloop verandert niets");

    let done = evaluate(&repo, &r, true).unwrap();
    assert_eq!(find(&done, "feature/schoon").code, "merged");
    assert_eq!(find(&done, "feature/leeg").code, "fast_forwarded");
    assert_eq!(find(&done, "feature/botst").code, "conflict");
    let after = tips(&all);
    assert_ne!(after[0], before[0]);
    assert_eq!(after[1], before[1], "de botsende branch is onaangeroerd");
    assert_eq!(after[2], git(&ik, &["rev-parse", "main"]));

    // De merge is een echte merge-commit met beide ouders en de inhoud van allebei.
    assert_eq!(
        git(&ik, &["log", "-1", "--format=%s", "feature/schoon"]),
        "Merge main into feature/schoon"
    );
    assert_eq!(
        git(&ik, &["rev-list", "--parents", "-1", "feature/schoon"])
            .split(' ')
            .count(),
        3
    );
    assert_eq!(
        git(&ik, &["show", "feature/schoon:a.txt"]),
        "een\nMAIN\ndrie"
    );
    assert_eq!(
        git(&ik, &["show", "feature/schoon:schoon.txt"]),
        "nieuw bestand"
    );

    // Ik sta nog op main en mijn werkmap is niet aangeraakt.
    assert_eq!(git(&ik, &["branch", "--show-current"]), "main");
    assert_eq!(
        std::fs::read_to_string(ik.join("bezig.txt")).unwrap(),
        "niet gecommit\n"
    );
    assert_eq!(
        find(&evaluate(&repo, &r, true).unwrap(), "feature/schoon").code,
        "up_to_date"
    );

    // Een basis die niet bestaat: de regel stopt meteen.
    let missing = evaluate(
        &repo,
        &rule(Action::MergeBase, "feature/*", Some("bestaat-niet")),
        true,
    )
    .unwrap();
    assert_eq!(missing[0].code, "base_missing");
}

#[test]
fn uitgecheckte_branch_mergen_alleen_met_schone_werkmap() {
    let t = Temp::new("head");
    let (ik, _) = setup(&t);
    let repo = Repo::open(&ik).unwrap();
    git(&ik, &["switch", "-q", "-c", "feature/x"]);
    commit(&ik, "x.txt", "x\n", "werk");
    git(&ik, &["switch", "-q", "main"]);
    commit(&ik, "m.txt", "m\n", "main verder");
    git(&ik, &["switch", "-q", "feature/x"]);
    let r = rule(Action::MergeBase, "feature/*", Some("main"));

    write(&ik, "x.txt", "gewijzigd, niet gecommit\n");
    let head = git(&ik, &["rev-parse", "HEAD"]);
    let stopped = evaluate(&repo, &r, true).unwrap();
    assert_eq!(find(&stopped, "feature/x").code, "dirty_worktree");
    assert!(find(&stopped, "feature/x").blocked);
    assert_eq!(git(&ik, &["rev-parse", "HEAD"]), head);

    git(&ik, &["checkout", "-q", "--", "x.txt"]);
    assert_eq!(
        find(&evaluate(&repo, &r, true).unwrap(), "feature/x").code,
        "merged"
    );
    assert!(ik.join("m.txt").exists());
}

#[test]
fn opruimen_van_gemergede_branches_zonder_upstream() {
    let t = Temp::new("opruimen");
    let (ik, collega) = setup(&t);
    let repo = Repo::open(&ik).unwrap();
    for name in ["feature/klaar", "feature/niet-klaar"] {
        git(&ik, &["switch", "-q", "-c", name, "main"]);
        commit(&ik, &format!("{}.txt", name.replace('/', "-")), "x\n", name);
        git(&ik, &["push", "-q", "-u", "origin", name]);
    }
    git(&ik, &["switch", "-q", "main"]);
    // feature/klaar wordt op de remote gemerged; daarna verdwijnen beide remote branches.
    git(&collega, &["fetch", "-q"]);
    git(
        &collega,
        &["merge", "-q", "--no-edit", "origin/feature/klaar"],
    );
    git(&collega, &["push", "-q"]);
    git(
        &collega,
        &[
            "push",
            "-q",
            "origin",
            "--delete",
            "feature/klaar",
            "feature/niet-klaar",
        ],
    );
    repo.fetch().unwrap();
    repo.pull().unwrap();

    let r = rule(Action::DeleteMerged, "feature/*", Some("main"));
    let dry = evaluate(&repo, &r, false).unwrap();
    assert_eq!(find(&dry, "feature/klaar").code, "would_delete");
    assert_eq!(find(&dry, "feature/niet-klaar").code, "not_merged");
    assert_eq!(
        repo.branches()
            .unwrap()
            .iter()
            .filter(|b| b.name.starts_with("feature/"))
            .count(),
        2
    );

    let done = evaluate(&repo, &r, true).unwrap();
    assert_eq!(find(&done, "feature/klaar").code, "deleted");
    let left: Vec<String> = repo
        .branches()
        .unwrap()
        .into_iter()
        .map(|b| b.name)
        .filter(|n| n.starts_with("feature/"))
        .collect();
    assert_eq!(
        left,
        vec!["feature/niet-klaar"],
        "werk dat niet gemerged is blijft staan"
    );
}

#[test]
fn voorbeeld_van_een_bestand() {
    let t = Temp::new("diff");
    let (ik, _) = setup(&t);
    let repo = Repo::open(&ik).unwrap();
    write(&ik, "a.txt", "een\ntwee\ndrie\nvier\n");
    std::fs::create_dir_all(ik.join("map")).unwrap();
    write(&ik, "map/nieuw.txt", "regel 1\nregel 2\n");
    write(&ik, "plaatje.bin", "PNG\0\0\0");
    git(&ik, &["mv", "a.txt", "b.txt"]);

    // Onbekende bestanden staan los in de lijst, niet als map.
    let status = repo.status().unwrap();
    assert!(status.changes.iter().any(|c| c.path == "map/nieuw.txt"));

    // Hernoemd en daarna een regel erbij: het voorbeeld toont alleen die regel, niet het hele bestand.
    let renamed = repo.diff("b.txt").unwrap();
    assert_eq!((renamed.added, renamed.removed), (1, 0));
    assert_eq!(renamed.lines[0].kind, LineKind::Hunk);
    assert!(renamed
        .lines
        .iter()
        .any(|l| l.kind == LineKind::Context && l.text == "twee"));
    assert!(renamed
        .lines
        .iter()
        .any(|l| l.kind == LineKind::Added && l.text == "vier"));

    let new = repo.diff("map/nieuw.txt").unwrap();
    assert_eq!((new.added, new.removed), (2, 0));
    assert!(repo.diff("plaatje.bin").unwrap().binary);

    // Een pad buiten de werkmap wordt niet gelezen.
    assert!(repo.diff("../seed/a.txt").unwrap().lines.is_empty());
    // Een bestand zonder wijzigingen geeft een leeg voorbeeld.
    git(&ik, &["add", "."]);
    git(&ik, &["commit", "-q", "-m", "alles"]);
    assert!(repo.diff("b.txt").unwrap().lines.is_empty());
}
