//! Commit details, search, file history and blame against a real, temporary repository.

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

/// Runs git with a fixed author and a fixed time, so the order is deterministic.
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

/// main: first → second (Sanne, with a binary file) → rename → merge of 'side' (Daan).
/// 'loose' has a commit that is not merged anywhere.
fn build(dir: &Path) -> Ids {
    let t = 1_800_000_000;
    git_at(dir, "Test", t, &["init", "-q", "-b", "main"]);
    write(dir, "a.txt", b"one\ntwo\nthree\n");
    write(
        dir,
        "src/b.rs",
        b"fn b() {}\nfn c() {}\nfn d() {}\nfn e() {}\n",
    );
    git_at(dir, "Test", t, &["add", "."]);
    git_at(dir, "Test", t, &["commit", "-q", "-m", "initial setup"]);
    let first = git_at(dir, "Test", t, &["rev-parse", "HEAD"]);

    write(dir, "a.txt", b"one\n2\nthree\nfour\n");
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
            "Show status",
            "-m",
            "Longer explanation\nacross two lines.",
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
    git_at(dir, "Test", t + 120, &["commit", "-q", "-m", "b to lib"]);
    let rename = git_at(dir, "Test", t, &["rev-parse", "HEAD"]);

    git_at(
        dir,
        "Test",
        t + 180,
        &["switch", "-q", "-c", "side", &first],
    );
    write(dir, "interest.rs", b"pub fn interest() -> f64 { 0.04 }\n");
    git_at(dir, "Daan", t + 180, &["add", "."]);
    git_at(
        dir,
        "Daan",
        t + 180,
        &["commit", "-q", "-m", "Calculate interest"],
    );
    let side = git_at(dir, "Test", t, &["rev-parse", "HEAD"]);
    git_at(dir, "Test", t + 240, &["switch", "-q", "main"]);
    git_at(
        dir,
        "Test",
        t + 240,
        &["merge", "-q", "--no-ff", "-m", "merge side branch", "side"],
    );
    let merge = git_at(dir, "Test", t, &["rev-parse", "HEAD"]);

    git_at(dir, "Test", t + 300, &["switch", "-q", "-c", "loose"]);
    write(dir, "trial.txt", b"trial\n");
    git_at(dir, "Test", t + 300, &["add", "."]);
    git_at(dir, "Test", t + 300, &["commit", "-q", "-m", "Loose trial"]);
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
fn commit_details_of_commits() {
    let temp = Temp::new("details");
    let ids = build(&temp.0);
    let repo = Repo::open(&temp.0).unwrap();

    // The very first commit: everything new, compared to an empty tree.
    let first = repo.commit_details(&ids.first).unwrap();
    assert!(first.parents.is_empty());
    assert_eq!(first.subject, "initial setup");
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

    // A short hash works too; message, author, email, time and a binary file.
    let second = repo.commit_details(&ids.second[..8]).unwrap();
    assert_eq!(second.id, ids.second);
    assert_eq!(second.author, "Sanne");
    assert_eq!(second.email, "sanne@example.invalid");
    assert_eq!(second.time, 1_800_000_060);
    assert_eq!(second.body, "Longer explanation\nacross two lines.");
    assert_eq!(second.parents, std::slice::from_ref(&ids.first));
    let a = second.files.iter().find(|f| f.path == "a.txt").unwrap();
    assert_eq!(
        (a.status, a.added, a.removed),
        (FileStatus::Modified, Some(2), Some(1))
    );
    let logo = second.files.iter().find(|f| f.path == "logo.png").unwrap();
    assert_eq!((logo.status, logo.added), (FileStatus::Added, None));

    // A rename keeps track of the old path.
    let rename = repo.commit_details(&ids.rename).unwrap();
    assert_eq!(rename.files.len(), 1);
    let moved = &rename.files[0];
    assert_eq!(moved.status, FileStatus::Renamed);
    assert_eq!(moved.path, "src/lib/b.rs");
    assert_eq!(moved.old_path.as_deref(), Some("src/b.rs"));
    assert_eq!((moved.added, moved.removed), (Some(1), Some(0)));

    // A merge: what it brought in compared to the first parent; tags and HEAD.
    let merge = repo.commit_details(&ids.merge).unwrap();
    assert_eq!(merge.parents.len(), 2);
    assert_eq!(
        merge
            .files
            .iter()
            .map(|f| f.path.as_str())
            .collect::<Vec<_>>(),
        ["interest.rs"]
    );
    assert_eq!(merge.tags, ["v1.0"]);
    assert!(merge.is_head);
    assert!(merge.branches.contains(&"main".to_string()));
}

#[test]
fn diff_of_a_file_in_a_commit() {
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
    assert!(changes.contains(&(LineKind::Removed, "two")));
    assert!(changes.contains(&(LineKind::Added, "2")));
    assert!(changes.contains(&(LineKind::Added, "four")));
    // First commit against the empty tree.
    let root = repo.commit_diff(&ids.first, "a.txt", None).unwrap();
    assert_eq!(root.added, 3);
    // Rename with the old path: only the new line, not the whole file.
    let moved = repo
        .commit_diff(&ids.rename, "src/lib/b.rs", Some("src/b.rs"))
        .unwrap();
    assert_eq!((moved.added, moved.removed), (1, 0));
    // Binary file.
    assert!(
        repo.commit_diff(&ids.second, "logo.png", None)
            .unwrap()
            .binary
    );
}

#[test]
fn search_history() {
    let temp = Temp::new("search");
    let ids = build(&temp.0);
    let repo = Repo::open(&temp.0).unwrap();
    let found = |q: &str, field: SearchField, all: bool| -> Vec<String> {
        repo.search(q, field, all, 100)
            .unwrap()
            .into_iter()
            .map(|c| c.subject)
            .collect()
    };
    // Message, case-insensitive; also merged commits from another branch.
    assert_eq!(
        found("INTEREST", SearchField::Message, false),
        ["Calculate interest"]
    );
    // A commit that only exists on another branch: only with all branches.
    assert!(found("loose", SearchField::Message, false).is_empty());
    assert_eq!(found("loose", SearchField::Message, true), ["Loose trial"]);
    // Author.
    assert_eq!(
        found("daan", SearchField::Author, false),
        ["Calculate interest"]
    );
    // File, also inside a directory and from before the rename.
    assert_eq!(
        found("b.rs", SearchField::File, false),
        ["b to lib", "initial setup"]
    );
    assert_eq!(found("lib", SearchField::File, false), ["b to lib"]);
    // All: author Sanne, newest first, without duplicates.
    assert_eq!(found("sanne", SearchField::All, false), ["Show status"]);
    let all = found("e", SearchField::All, true);
    let mut unique = all.clone();
    unique.dedup();
    assert_eq!(all, unique);
    assert_eq!(all.first().map(String::as_str), Some("Loose trial"));
    // Characters that mean something in a pattern are plain characters.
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
fn file_history_across_a_rename() {
    let temp = Temp::new("history");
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
        ["Show status", "initial setup"]
    );
    assert_eq!(
        repo.file_history("../outside", 10).unwrap_err().code(),
        "bad_path"
    );
}

#[test]
fn blame_per_line() {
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
            (1, ids.first.as_str(), "one"),
            (2, ids.second.as_str(), "2"),
            (3, ids.first.as_str(), "three"),
            (4, ids.second.as_str(), "four"),
        ]
    );
    assert_eq!(blame.commits.len(), 2);
    let sanne = blame.commits.iter().find(|c| c.id == ids.second).unwrap();
    assert_eq!(
        (sanne.author.as_str(), sanne.time, sanne.summary.as_str()),
        ("Sanne", 1_800_000_060, "Show status")
    );
    assert!(!sanne.uncommitted);
    assert!(repo.blame("does-not-exist.txt").is_err());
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
