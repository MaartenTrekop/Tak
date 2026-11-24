use super::*;

fn r(owner: &str, name: &str) -> Option<RepoRef> {
    Some(RepoRef {
        owner: owner.into(),
        name: name.into(),
    })
}

#[test]
fn recognises_github_remotes() {
    assert_eq!(
        repo_from_remote("https://github.com/MaartenTrekop/git-client-rust.git"),
        r("MaartenTrekop", "git-client-rust")
    );
    assert_eq!(repo_from_remote("https://github.com/a/b"), r("a", "b"));
    assert_eq!(
        repo_from_remote("https://user@github.com/a/b.git/"),
        r("a", "b")
    );
    assert_eq!(repo_from_remote("git@github.com:a/b.git"), r("a", "b"));
    assert_eq!(repo_from_remote("ssh://git@github.com/a/b"), r("a", "b"));
    assert_eq!(
        repo_from_remote("ssh://git@github.com:22/a/b.git"),
        r("a", "b")
    );
    assert_eq!(repo_from_remote("git@github.com-werk:a/b.git"), r("a", "b"));
    assert_eq!(repo_from_remote("https://GitHub.com/a/b.git"), r("a", "b"));
}

#[test]
fn ignores_other_servers_and_odd_paths() {
    assert_eq!(
        repo_from_remote("https://dev.azure.com/org/proj/_git/repo"),
        None
    );
    assert_eq!(repo_from_remote("git@gitlab.com:a/b.git"), None);
    assert_eq!(repo_from_remote("https://github.com/a"), None);
    assert_eq!(repo_from_remote("https://github.com/a/b/c"), None);
    assert_eq!(repo_from_remote("https://github.com/../b"), None);
    assert_eq!(repo_from_remote("https://github.com/a/b%20c"), None);
    assert_eq!(repo_from_remote("/path/to/repo"), None);
}

#[test]
fn reads_dispatch_inputs() {
    let yaml = "name: Deploy\non:\n  push:\n  workflow_dispatch:\n    inputs:\n      environment:\n        description: Where to\n        required: true\n        type: choice\n        options: [test, acceptance]\n        default: test\n      quick:\n        type: boolean\n        default: false\n      version:\n        description: Version\njobs: {}\n";
    let inputs = dispatch_inputs(yaml).unwrap().unwrap();
    assert_eq!(inputs.len(), 3);
    assert_eq!(inputs[0].name, "environment");
    assert!(inputs[0].required);
    assert_eq!(inputs[0].default.as_deref(), Some("test"));
    assert_eq!(
        inputs[0].kind,
        InputKind::Choice(vec!["test".into(), "acceptance".into()])
    );
    assert_eq!(inputs[1].kind, InputKind::Boolean);
    assert_eq!(inputs[1].default.as_deref(), Some("false"));
    assert_eq!(inputs[2].kind, InputKind::String);
    assert!(!inputs[2].required);
}

#[test]
fn recognises_all_forms_of_on() {
    assert_eq!(
        dispatch_inputs("on: workflow_dispatch\n").unwrap(),
        Some(vec![])
    );
    assert_eq!(
        dispatch_inputs("on: [push, workflow_dispatch]\n").unwrap(),
        Some(vec![])
    );
    assert_eq!(
        dispatch_inputs("on:\n  workflow_dispatch:\n").unwrap(),
        Some(vec![])
    );
    assert_eq!(dispatch_inputs("on: push\n").unwrap(), None);
    assert_eq!(
        dispatch_inputs("on:\n  push:\n    tags: ['v*']\n").unwrap(),
        None
    );
    assert!(dispatch_inputs("on: [\n").is_err());
}

#[test]
fn makes_a_log_readable() {
    let text = "2026-11-17T10:00:00.1234567Z ##[group]Run cargo test\r\n2026-11-17T10:00:00.2Z [command]cargo test\n\u{1b}[36;1mcoloured\u{1b}[0m\n##[endgroup]\n2026-11-17T10:00:01.0000000Z ##[error]Process completed with exit code 101.\n##[warning]watch out\n";
    let log = parse_log(text);
    assert!(!log.truncated);
    let kinds: Vec<_> = log
        .lines
        .iter()
        .map(|l| (l.kind, l.text.as_str()))
        .collect();
    assert_eq!(
        kinds,
        vec![
            (LogKind::Group, "Run cargo test"),
            (LogKind::Command, "cargo test"),
            (LogKind::Normal, "coloured"),
            (LogKind::Error, "Process completed with exit code 101."),
            (LogKind::Warning, "watch out"),
        ]
    );
    let long = (0..1000).map(|i| format!("line {i}\n")).collect::<String>();
    let log = parse_log(&long);
    assert!(log.truncated);
    assert_eq!(log.lines.len(), LOG_LINES);
    assert_eq!(log.lines.last().unwrap().text, "line 999");
}

#[test]
fn encodes_and_decodes() {
    assert_eq!(encode("feature/team x"), "feature%2Fteam%20x");
    assert_eq!(
        decode_base64("b246IHdv\ncmtmbG93X2Rpc3BhdGNo\n").unwrap(),
        b"on: workflow_dispatch"
    );
    assert_eq!(decode_base64("YQ==").unwrap(), b"a".to_vec());
    assert!(decode_base64("!!").is_none());
}

#[test]
fn error_codes_without_token() {
    let e = ApiError::Status {
        status: 422,
        message: "No ref found for: x".into(),
    };
    assert_eq!(e.code(), "gh_failed");
    assert_eq!(e.arg().as_deref(), Some("422: No ref found for: x"));
    let client = Client::new("ghp_secret");
    assert!(!format!("{client:?}").contains("secret"));
}
