use super::*;
use std::path::PathBuf;

fn temp(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("tak-clone-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

#[test]
fn alleen_https_en_ssh() {
    for ok in [
        "https://github.com/o/r.git",
        "ssh://git@github.com/o/r.git",
        "git@github.com:o/r.git",
        "git@ssh.dev.azure.com:v3/org/proj/repo",
    ] {
        assert!(clone_url_allowed(ok), "{ok}");
    }
    for bad in [
        "",
        "file:///etc",
        "/tmp/repo",
        "C:/repo",
        "ext::sh -c touch% /tmp/x",
        "-uhttps://x",
        "https://github.com/o/r .git",
        "http://github.com/o/r",
        "github.com:o/r",
    ] {
        assert!(!clone_url_allowed(bad), "{bad}");
    }
}

#[test]
fn veilige_mapnamen() {
    for ok in ["git-client-rust", "Repo_2", "a.b"] {
        assert!(clone_name_allowed(ok), "{ok}");
    }
    for bad in [
        "", ".", "..", ".git", "-x", "a/b", "a\\b", "a b", "con.", "é",
    ] {
        assert!(!clone_name_allowed(bad), "{bad}");
    }
}

#[test]
fn kloont_en_weigert_een_bestaande_map() {
    let dir = temp("echt");
    let source = dir.join("bron");
    std::fs::create_dir_all(&source).unwrap();
    run_in(&source, &["init", "--quiet", "-b", "main"]).unwrap();
    std::fs::write(source.join("a.txt"), "hallo").unwrap();
    run_in(&source, &["add", "a.txt"]).unwrap();
    run_in(
        &source,
        &[
            "-c",
            "user.name=T",
            "-c",
            "user.email=t@example.invalid",
            "commit",
            "--quiet",
            "-m",
            "eerste",
        ],
    )
    .unwrap();
    let url = source.to_str().unwrap();
    // Een lokaal pad mag niet via de openbare functie.
    assert!(matches!(
        clone(url, &dir, "kopie", &[]),
        Err(GitError::Refused(Refusal::CloneUrl))
    ));
    let repo = clone_to(url, &dir, "kopie", &["core.autocrlf=false".to_string()]).unwrap();
    assert_eq!(
        std::fs::read_to_string(repo.root().join("a.txt")).unwrap(),
        "hallo"
    );
    let again = clone_to(url, &dir, "kopie", &[]).unwrap_err();
    assert_eq!(again.code(), "clone_target");
    assert!(again.arg().unwrap().ends_with("kopie"));
    assert_eq!(
        clone_to(url, &dir, "../uit", &[]).unwrap_err().code(),
        "clone_name"
    );
    let _ = std::fs::remove_dir_all(&dir);
}
