//! Commitdetails, zoeken, bestandshistorie en blame tegen een echte, tijdelijke repository.

use std::path::{Path, PathBuf};
use std::process::Command;

use tak::git::{FileStatus, LineKind, Repo, SearchField};

struct Temp(PathBuf);

impl Temp {
    fn new(name: &str) -> Temp {
        let dir = std::env::temp_dir().join(format!("tak-inspect-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        Temp(dir)
    }
}

impl Drop for Temp {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// Voert git uit met een vaste auteur en een vast tijdstip, zodat de volgorde vastligt.
fn git_at(dir: &Path, author: &str, time: i64, args: &[&str]) -> String {
    let date = format!("@{time} +0100");
    let out = Command::new("git")
        .arg("-C")
        .arg(dir)
        .args(["-c", "commit.gpgsign=false", "-c", "core.autocrlf=false"])
        .args(args)
        .env("GIT_AUTHOR_NAME", author)
        .env(
            "GIT_AUTHOR_EMAIL",
            format!("{}@example.invalid", author.to_lowercase()),
        )
        .env("GIT_COMMITTER_NAME", author)
        .env(
            "GIT_COMMITTER_EMAIL",
            format!("{}@example.invalid", author.to_lowercase()),
        )
        .env("GIT_AUTHOR_DATE", &date)
        .env("GIT_COMMITTER_DATE", &date)
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "git {args:?}: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    String::from_utf8_lossy(&out.stdout).trim().to_string()
}

fn write(dir: &Path, name: &str, bytes: &[u8]) {
    let path = dir.join(name);
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(path, bytes).unwrap();
}

struct Ids {
    first: String,
    second: String,
    rename: String,
    side: String,
    merge: String,
    loose: String,
}

/// main: eerste → tweede (Sanne, met binair bestand) → hernoeming → merge van 'zijtak' (Daan).
/// 'los' heeft een commit die nergens gemerged is.
fn build(dir: &Path) -> Ids {
    let t = 1_800_000_000;
    git_at(dir, "Test", t, &["init", "-q", "-b", "main"]);
    write(dir, "a.txt", b"een\ntwee\ndrie\n");
    write(
        dir,
        "src/b.rs",
        b"fn b() {}\nfn c() {}\nfn d() {}\nfn e() {}\n",
    );
    git_at(dir, "Test", t, &["add", "."]);
    git_at(dir, "Test", t, &["commit", "-q", "-m", "eerste opzet"]);
    let first = git_at(dir, "Test", t, &["rev-parse", "HEAD"]);

    write(dir, "a.txt", b"een\n2\ndrie\nvier\n");
    write(dir, "logo.png", &[0x89, b'P', b'N', b'G', 0, 1, 2, 3]);
    git_at(dir, "Sanne", t + 60, &["add", "."]);
    git_at(
        dir,
        "Sanne",
        t + 60,
        &[
            "commit",
            "-q",
            "-m",
            "Status tonen",
            "-m",
            "Langere uitleg\nover twee regels.",
        ],
    );
    let second = git_at(dir, "Test", t, &["rev-parse", "HEAD"]);

    std::fs::create_dir_all(dir.join("src/lib")).unwrap();
    git_at(dir, "Test", t + 120, &["mv", "src/b.rs", "src/lib/b.rs"]);
    write(
        dir,
        "src/lib/b.rs",
        b"fn b() {}\nfn c() {}\nfn d() {}\nfn e() {}\nfn f() {}\n",
    );
    git_at(dir, "Test", t + 120, &["add", "."]);
    git_at(dir, "Test", t + 120, &["commit", "-q", "-m", "b naar lib"]);
    let rename = git_at(dir, "Test", t, &["rev-parse", "HEAD"]);

    git_at(
        dir,
        "Test",
        t + 180,
        &["switch", "-q", "-c", "zijtak", &first],
    );
    write(dir, "rente.rs", b"pub fn rente() -> f64 { 0.04 }\n");
    git_at(dir, "Daan", t + 180, &["add", "."]);
    git_at(
        dir,
        "Daan",
        t + 180,
        &["commit", "-q", "-m", "Rente berekenen"],
    );
    let side = git_at(dir, "Test", t, &["rev-parse", "HEAD"]);
    git_at(dir, "Test", t + 240, &["switch", "-q", "main"]);
    git_at(
        dir,
        "Test",
        t + 240,
        &["merge", "-q", "--no-ff", "-m", "zijtak mergen", "zijtak"],
    );
    let merge = git_at(dir, "Test", t, &["rev-parse", "HEAD"]);

    git_at(dir, "Test", t + 300, &["switch", "-q", "-c", "los"]);
    write(dir, "proef.txt", b"proef\n");
    git_at(dir, "Test", t + 300, &["add", "."]);
    git_at(dir, "Test", t + 300, &["commit", "-q", "-m", "Losse proef"]);
    let loose = git_at(dir, "Test", t, &["rev-parse", "HEAD"]);
    git_at(dir, "Test", t + 300, &["switch", "-q", "main"]);
    git_at(dir, "Test", t + 300, &["tag", "v1.0", &merge]);
    Ids {
        first,
        second,
        rename,
        side,
        merge,
        loose,
    }
}

#[test]
fn details_van_commits() {
    let temp = Temp::new("details");
    let ids = build(&temp.0);
    let repo = Repo::open(&temp.0).unwrap();

    // De allereerste commit: alles nieuw, vergeleken met een lege boom.
    let first = repo.commit_details(&ids.first).unwrap();
    assert!(first.parents.is_empty());
    assert_eq!(first.subject, "eerste opzet");
    let paths: Vec<_> = first
        .files
        .iter()
        .map(|f| (f.status, f.path.as_str(), f.added))
        .collect();
    assert_eq!(
        paths,
        [
            (FileStatus::Added, "a.txt", Some(3)),
            (FileStatus::Added, "src/b.rs", Some(4))
        ]
    );

    // Een korte hash werkt ook; bericht, auteur, e-mail, tijd en een binair bestand.
    let second = repo.commit_details(&ids.second[..8]).unwrap();
    assert_eq!(second.id, ids.second);
    assert_eq!(second.author, "Sanne");
    assert_eq!(second.email, "sanne@example.invalid");
    assert_eq!(second.time, 1_800_000_060);
    assert_eq!(second.body, "Langere uitleg\nover twee regels.");
    assert_eq!(second.parents, std::slice::from_ref(&ids.first));
    let a = second.files.iter().find(|f| f.path == "a.txt").unwrap();
    assert_eq!(
        (a.status, a.added, a.removed),
        (FileStatus::Modified, Some(2), Some(1))
    );
    let logo = second.files.iter().find(|f| f.path == "logo.png").unwrap();
    assert_eq!((logo.status, logo.added), (FileStatus::Added, None));

    // Een hernoeming houdt het oude pad bij.
    let rename = repo.commit_details(&ids.rename).unwrap();
    assert_eq!(rename.files.len(), 1);
    let moved = &rename.files[0];
    assert_eq!(moved.status, FileStatus::Renamed);
    assert_eq!(moved.path, "src/lib/b.rs");
    assert_eq!(moved.old_path.as_deref(), Some("src/b.rs"));
    assert_eq!((moved.added, moved.removed), (Some(1), Some(0)));

    // Een merge: wat hij binnenhaalde ten opzichte van de eerste ouder; tags en HEAD.
    let merge = repo.commit_details(&ids.merge).unwrap();
    assert_eq!(merge.parents.len(), 2);
    assert_eq!(
        merge
            .files
            .iter()
            .map(|f| f.path.as_str())
            .collect::<Vec<_>>(),
        ["rente.rs"]
    );
    assert_eq!(merge.tags, ["v1.0"]);
    assert!(merge.is_head);
    assert!(merge.branches.contains(&"main".to_string()));
}

#[test]
fn diff_van_een_bestand_in_een_commit() {
    let temp = Temp::new("diff");
    let ids = build(&temp.0);
    let repo = Repo::open(&temp.0).unwrap();
    let diff = repo.commit_diff(&ids.second, "a.txt", None).unwrap();
    let changes: Vec<_> = diff
        .lines
        .iter()
        .filter(|l| l.kind != LineKind::Context)
        .map(|l| (l.kind, l.text.as_str()))
        .collect();
    assert_eq!(changes[0].0, LineKind::Hunk);
    assert!(changes.contains(&(LineKind::Removed, "twee")));
    assert!(changes.contains(&(LineKind::Added, "2")));
    assert!(changes.contains(&(LineKind::Added, "vier")));
    // Eerste commit tegen de lege boom.
    let root = repo.commit_diff(&ids.first, "a.txt", None).unwrap();
    assert_eq!(root.added, 3);
    // Hernoeming met het oude pad: alleen de nieuwe regel, niet het hele bestand.
    let moved = repo
        .commit_diff(&ids.rename, "src/lib/b.rs", Some("src/b.rs"))
        .unwrap();
    assert_eq!((moved.added, moved.removed), (1, 0));
    // Binair bestand.
    assert!(
        repo.commit_diff(&ids.second, "logo.png", None)
            .unwrap()
            .binary
    );
}

#[test]
fn zoeken() {
    let temp = Temp::new("zoeken");
    let ids = build(&temp.0);
    let repo = Repo::open(&temp.0).unwrap();
    let found = |q: &str, field: SearchField, all: bool| -> Vec<String> {
        repo.search(q, field, all, 100)
            .unwrap()
            .into_iter()
            .map(|c| c.subject)
            .collect()
    };
    // Bericht, ongeacht hoofdletters; ook gemergede commits van een andere branch.
    assert_eq!(
        found("RENTE", SearchField::Message, false),
        ["Rente berekenen"]
    );
    // Een commit die alleen op een andere branch staat: alleen met alle branches.
    assert!(found("losse", SearchField::Message, false).is_empty());
    assert_eq!(found("losse", SearchField::Message, true), ["Losse proef"]);
    // Auteur.
    assert_eq!(
        found("daan", SearchField::Author, false),
        ["Rente berekenen"]
    );
    // Bestand, ook in een map en van voor de hernoeming.
    assert_eq!(
        found("b.rs", SearchField::File, false),
        ["b naar lib", "eerste opzet"]
    );
    assert_eq!(found("lib", SearchField::File, false), ["b naar lib"]);
    // Alles: auteur Sanne, nieuwste eerst, zonder dubbele.
    assert_eq!(found("sanne", SearchField::All, false), ["Status tonen"]);
    let all = found("e", SearchField::All, true);
    let mut unique = all.clone();
    unique.dedup();
    assert_eq!(all, unique);
    assert_eq!(all.first().map(String::as_str), Some("Losse proef"));
    // Tekens die in een patroon iets betekenen zijn gewone tekens.
    assert!(found("a*[", SearchField::All, true).is_empty());
    assert!(found("(", SearchField::Message, true).is_empty());
    assert_eq!(
        repo.search("  ", SearchField::All, true, 10)
            .unwrap_err()
            .code(),
        "bad_query"
    );
    let _ = (ids.side, ids.loose);
}

#[test]
fn historie_van_een_bestand_over_een_hernoeming() {
    let temp = Temp::new("historie");
    let ids = build(&temp.0);
    let repo = Repo::open(&temp.0).unwrap();
    let history = repo.file_history("src/lib/b.rs", 100).unwrap();
    let rows: Vec<_> = history
        .iter()
        .map(|h| {
            (
                h.commit.id.as_str(),
                h.path.as_str(),
                h.old_path.as_deref(),
                h.added,
            )
        })
        .collect();
    assert_eq!(
        rows,
        [
            (
                ids.rename.as_str(),
                "src/lib/b.rs",
                Some("src/b.rs"),
                Some(1)
            ),
            (ids.first.as_str(), "src/b.rs", None, Some(4)),
        ]
    );
    let a = repo.file_history("a.txt", 100).unwrap();
    assert_eq!(
        a.iter()
            .map(|h| h.commit.subject.as_str())
            .collect::<Vec<_>>(),
        ["Status tonen", "eerste opzet"]
    );
    assert_eq!(
        repo.file_history("../buiten", 10).unwrap_err().code(),
        "bad_path"
    );
}

#[test]
fn blame_per_regel() {
    let temp = Temp::new("blame");
    let ids = build(&temp.0);
    let repo = Repo::open(&temp.0).unwrap();
    let blame = repo.blame("a.txt").unwrap();
    let lines: Vec<_> = blame
        .lines
        .iter()
        .map(|l| (l.line, l.commit.as_str(), l.text.as_str()))
        .collect();
    assert_eq!(
        lines,
        [
            (1, ids.first.as_str(), "een"),
            (2, ids.second.as_str(), "2"),
            (3, ids.first.as_str(), "drie"),
            (4, ids.second.as_str(), "vier"),
        ]
    );
    assert_eq!(blame.commits.len(), 2);
    let sanne = blame.commits.iter().find(|c| c.id == ids.second).unwrap();
    assert_eq!(
        (sanne.author.as_str(), sanne.time, sanne.summary.as_str()),
        ("Sanne", 1_800_000_060, "Status tonen")
    );
    assert!(!sanne.uncommitted);
    assert!(repo.blame("bestaat-niet.txt").is_err());
    assert_eq!(repo.blame("/etc/passwd").unwrap_err().code(), "bad_path");
    assert_eq!(
        repo.commit_details("HEAD").unwrap_err().code(),
        "bad_commit"
    );
    assert_eq!(
        repo.commit_details("--all").unwrap_err().code(),
        "bad_commit"
    );
}
