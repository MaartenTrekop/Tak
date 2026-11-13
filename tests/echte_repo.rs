//! Draait de git-laag tegen een echte, tijdelijke repository.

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
fn lege_repository_heeft_lege_historie() {
    let t = TempRepo::new("leeg");
    git(&t.dir, &["init", "-q", "-b", "main"]);
    let repo = Repo::open(&t.dir).unwrap();
    assert!(repo.log(10).unwrap().is_empty());
    assert!(repo.branches().unwrap().is_empty());
    let s = repo.status().unwrap();
    assert_eq!(s.branch.as_deref(), Some("main"));
    assert!(s.is_clean());
}

#[test]
fn map_zonder_repository_geeft_fout() {
    let t = TempRepo::new("geen-repo");
    assert!(Repo::open(&t.dir).is_err());
}

#[test]
fn status_branches_en_log_op_een_kloon() {
    let t = TempRepo::new("kloon");
    let origin = t.sub("origin");
    let work = t.sub("werk");

    // Een "remote" met twee commits op main.
    git(&origin, &["init", "-q", "-b", "main"]);
    write(&origin, "a.txt", "een\n");
    git(&origin, &["add", "."]);
    git(&origin, &["commit", "-q", "-m", "eerste commit"]);
    git(&origin, &["tag", "v1.0"]);
    write(&origin, "a.txt", "een\ntwee\n");
    git(&origin, &["commit", "-q", "-am", "tweede commit"]);

    // Klonen en lokaal verder werken op een feature-branch.
    git(&t.dir, &["clone", "-q", origin.to_str().unwrap(), "werk"]);
    git(
        &work,
        &["switch", "-q", "-c", "feature/x", "--track", "origin/main"],
    );
    write(&work, "b met spatie.txt", "nieuw\n");
    git(&work, &["add", "."]);
    git(&work, &["commit", "-q", "-m", "werk op feature"]);

    // Ondertussen komt er op de remote een commit bij.
    write(&origin, "c.txt", "remote\n");
    git(&origin, &["add", "."]);
    git(&origin, &["commit", "-q", "-m", "derde commit"]);
    git(&work, &["fetch", "-q"]);

    // Lokale wijzigingen: één gestaged, één niet, één onbekend, één hernoemd.
    write(&work, "a.txt", "een\ntwee\ndrie\n");
    write(&work, "gestaged.txt", "x\n");
    git(&work, &["add", "gestaged.txt"]);
    git(&work, &["mv", "b met spatie.txt", "b hernoemd.txt"]);
    write(&work, "los.txt", "y\n");

    let repo = Repo::open(&work).unwrap();

    let s = repo.status().unwrap();
    assert_eq!(s.branch.as_deref(), Some("feature/x"));
    assert_eq!(s.upstream.as_deref(), Some("origin/main"));
    assert_eq!((s.ahead, s.behind), (1, 1));
    let find = |p: &str| {
        s.changes
            .iter()
            .find(|c| c.path == p)
            .unwrap_or_else(|| panic!("{p} ontbreekt"))
    };
    assert_eq!(find("a.txt").unstaged, Some(ChangeKind::Modified));
    assert_eq!(find("a.txt").staged, None);
    assert_eq!(find("gestaged.txt").staged, Some(ChangeKind::Added));
    assert_eq!(find("los.txt").unstaged, Some(ChangeKind::Untracked));
    let renamed = find("b hernoemd.txt");
    assert_eq!(renamed.staged, Some(ChangeKind::Renamed));
    assert_eq!(renamed.original_path.as_deref(), Some("b met spatie.txt"));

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
    assert_eq!(head.subject, "werk op feature");
    assert_eq!(head.branches, vec!["feature/x"]);
    assert_eq!(head.parents.len(), 1);
    let first = log.iter().find(|c| c.subject == "eerste commit").unwrap();
    assert_eq!(first.tags, vec!["v1.0"]);
    assert!(first.parents.is_empty());
    let third = log.iter().find(|c| c.subject == "derde commit").unwrap();
    assert!(third.branches.contains(&"origin/main".to_string()));
    assert_eq!(repo.log(2).unwrap().len(), 2);
}

#[test]
fn conflict_wordt_herkend() {
    let t = TempRepo::new("conflict");
    git(&t.dir, &["init", "-q", "-b", "main"]);
    write(&t.dir, "a.txt", "basis\n");
    git(&t.dir, &["add", "."]);
    git(&t.dir, &["commit", "-q", "-m", "basis"]);
    git(&t.dir, &["switch", "-q", "-c", "ander"]);
    write(&t.dir, "a.txt", "ander\n");
    git(&t.dir, &["commit", "-q", "-am", "ander"]);
    git(&t.dir, &["switch", "-q", "main"]);
    write(&t.dir, "a.txt", "main\n");
    git(&t.dir, &["commit", "-q", "-am", "main"]);
    // De merge mislukt bewust; dat levert het conflict op.
    // De identiteit gaat expliciet mee: zonder globale git-config (zoals in CI) stopt
    // git anders al vóór de merge.
    let merge = Command::new("git")
        .arg("-C")
        .arg(&t.dir)
        .args([
            "-c",
            "user.name=Test",
            "-c",
            "user.email=test@example.invalid",
        ])
        .args(["merge", "-q", "ander"])
        .output()
        .unwrap();
    assert!(
        !merge.status.success(),
        "de merge hoort op een conflict te stoppen"
    );
    assert!(
        String::from_utf8_lossy(&merge.stdout).contains("CONFLICT"),
        "onverwachte uitvoer: {}{}",
        String::from_utf8_lossy(&merge.stdout),
        String::from_utf8_lossy(&merge.stderr)
    );

    let s = Repo::open(&t.dir).unwrap().status().unwrap();
    assert_eq!(s.changes.len(), 1);
    assert!(s.changes[0].conflicted);
    assert_eq!(s.changes[0].path, "a.txt");
}
