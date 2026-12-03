use super::*;
use crate::git::run::run_in;
use std::path::PathBuf;

fn temp(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("tak-clone-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

#[test]
fn only_https_and_ssh() {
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
fn safe_directory_names() {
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
fn clones_and_refuses_existing_directory() {
    let dir = temp("real");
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
            "first",
        ],
    )
    .unwrap();
    let url = source.to_str().unwrap();
    // A local path is not allowed through the public function.
    assert!(matches!(
        clone(url, &dir, "copy", &[]),
        Err(GitError::Refused(Refusal::CloneUrl))
    ));
    let repo = clone_to(url, &dir, "copy", &["core.autocrlf=false".to_string()], &[]).unwrap();
    assert_eq!(
        std::fs::read_to_string(repo.root().join("a.txt")).unwrap(),
        "hallo"
    );
    let again = clone_to(url, &dir, "copy", &[], &[]).unwrap_err();
    assert_eq!(again.code(), "clone_target");
    assert!(again.arg().unwrap().ends_with("copy"));
    assert_eq!(
        clone_to(url, &dir, "../out", &[], &[]).unwrap_err().code(),
        "clone_name"
    );
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn clone_passes_extra_environment_to_git() {
    let dir = temp("env");
    let source = dir.join("source");
    run_in(&dir, &["init", "--quiet", "source"]).unwrap();
    let url = format!(
        "file:///{}",
        source
            .to_str()
            .unwrap()
            .replace('\\', "/")
            .trim_start_matches('/')
    );
    // Configuration through the environment: forbidding the file protocol makes the clone fail,
    // which shows the variables reach git.
    let env = [
        ("GIT_CONFIG_COUNT", "1"),
        ("GIT_CONFIG_KEY_0", "protocol.file.allow"),
        ("GIT_CONFIG_VALUE_0", "never"),
    ];
    assert!(clone_to(&url, &dir, "blocked", &[], &env).is_err());
    assert!(!dir.join("blocked").join(".git").exists());
    clone_to(&url, &dir, "allowed", &[], &[]).unwrap();
    let _ = std::fs::remove_dir_all(&dir);
}
