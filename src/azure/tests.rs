use super::*;

#[test]
fn organization_from_name_or_address() {
    assert_eq!(organization("contoso").as_deref(), Some("contoso"));
    assert_eq!(organization("  my-org ").as_deref(), Some("my-org"));
    assert_eq!(
        organization("https://dev.azure.com/contoso").as_deref(),
        Some("contoso")
    );
    assert_eq!(
        organization("https://dev.azure.com/contoso/Project/_git/repo").as_deref(),
        Some("contoso")
    );
    assert_eq!(
        organization("https://someone@dev.azure.com/contoso/").as_deref(),
        Some("contoso")
    );
    assert_eq!(
        organization("https://Contoso.visualstudio.com/Project").as_deref(),
        Some("contoso")
    );
    for bad in [
        "",
        "-org",
        "org-",
        "my org",
        "org/project",
        "../x",
        "https://github.com/contoso",
        "https://dev.azure.com/",
        "ab?c",
    ] {
        assert_eq!(organization(bad), None, "{bad}");
    }
    assert_eq!(organization(&"a".repeat(51)), None);
}

#[test]
fn base64_and_auth_header() {
    assert_eq!(base64(b""), "");
    assert_eq!(base64(b"f"), "Zg==");
    assert_eq!(base64(b"fo"), "Zm8=");
    assert_eq!(base64(b"foo"), "Zm9v");
    assert_eq!(base64(b"foobar"), "Zm9vYmFy");
    // Empty user name, the token as password.
    assert_eq!(basic_auth(" secret "), "Basic OnNlY3JldA==");
    let env = git_auth_env("secret");
    assert_eq!(env[0], ("GIT_CONFIG_COUNT", "1".to_string()));
    assert_eq!(env[1], ("GIT_CONFIG_KEY_0", "http.extraHeader".to_string()));
    assert_eq!(
        env[2],
        (
            "GIT_CONFIG_VALUE_0",
            "Authorization: Basic OnNlY3JldA==".to_string()
        )
    );
}

const LIST: &str = r#"{
  "count": 4,
  "value": [
    {"id": "2", "name": "web", "project": {"name": "Shop"},
     "remoteUrl": "https://contoso@dev.azure.com/contoso/Shop/_git/web",
     "sshUrl": "git@ssh.dev.azure.com:v3/contoso/Shop/web",
     "defaultBranch": "refs/heads/main", "size": 2048},
    {"id": "1", "name": "api", "project": {"name": "Shop"},
     "remoteUrl": "https://contoso@dev.azure.com/contoso/Shop/_git/api",
     "sshUrl": "git@ssh.dev.azure.com:v3/contoso/Shop/api"},
    {"id": "3", "name": "old", "project": {"name": "Shop"}, "isDisabled": true,
     "remoteUrl": "https://contoso@dev.azure.com/contoso/Shop/_git/old",
     "sshUrl": "git@ssh.dev.azure.com:v3/contoso/Shop/old"},
    {"id": "4", "name": "Mortgages", "project": {"name": "Big Project"},
     "remoteUrl": "https://contoso@dev.azure.com/contoso/Big%20Project/_git/Mortgages",
     "sshUrl": "git@ssh.dev.azure.com:v3/contoso/Big%20Project/Mortgages"}
  ]
}"#;

#[test]
fn reads_the_list_of_repositories() {
    let repos = parse_repos(LIST).unwrap();
    let names: Vec<String> = repos.iter().map(AzureRepo::full_name).collect();
    assert_eq!(names, ["Big Project/Mortgages", "Shop/api", "Shop/web"]);
    let web = &repos[2];
    assert_eq!(web.default_branch, "main");
    assert_eq!(web.size, 2048);
    assert_eq!(
        web.clone_url(false).as_deref(),
        Some("https://contoso@dev.azure.com/contoso/Shop/_git/web")
    );
    assert_eq!(
        web.clone_url(true).as_deref(),
        Some("git@ssh.dev.azure.com:v3/contoso/Shop/web")
    );
    // Spaces in a project name come encoded, so the address is still one word.
    assert!(repos[0].clone_url(false).is_some());
    assert!(parse_repos("{}").is_err());
    assert!(parse_repos("<html>").is_err());
}

#[test]
fn only_trusted_clone_addresses() {
    let mut repo = parse_repos(LIST).unwrap().remove(1);
    for bad in [
        "https://github.com/contoso/api",
        "https://evil.example/dev.azure.com/_git/x",
        "https://dev.azure.com/contoso/Shop/_git/a b",
        "-uhttps://dev.azure.com/contoso/Shop/_git/api",
        "https://dev.azure.com/contoso/Shop/api",
        "",
    ] {
        repo.remote_url = bad.to_string();
        assert_eq!(repo.clone_url(false), None, "{bad}");
    }
    for bad in [
        "git@github.com:v3/contoso/Shop/api",
        "git@ssh.dev.azure.com:contoso/Shop/api",
        "ssh.dev.azure.com:v3/contoso/Shop/api",
    ] {
        repo.ssh_url = bad.to_string();
        assert_eq!(repo.clone_url(true), None, "{bad}");
    }
    repo.ssh_url = "contoso@vs-ssh.visualstudio.com:v3/contoso/Shop/api".to_string();
    assert!(repo.clone_url(true).is_some());
}

#[test]
fn statuses_become_errors() {
    assert_eq!(check(200, true, "{}"), Ok(()));
    // A sign-in page instead of JSON means the token was not accepted.
    assert_eq!(check(200, false, "<html>"), Err(ApiError::Unauthorized));
    assert_eq!(check(203, false, "<html>"), Err(ApiError::Unauthorized));
    assert_eq!(check(302, false, ""), Err(ApiError::Unauthorized));
    assert_eq!(check(401, false, ""), Err(ApiError::Unauthorized));
    assert_eq!(
        check(403, true, r#"{"message":"TF401019"}"#),
        Err(ApiError::Forbidden("TF401019".into()))
    );
    assert_eq!(check(404, true, ""), Err(ApiError::NotFound));
    assert_eq!(check(500, true, "").unwrap_err().code(), "az_failed");
}

#[test]
fn token_never_in_debug_output() {
    let client = Client::new("contoso", "very-secret");
    assert!(!format!("{client:?}").contains("very-secret"));
    assert!(!plausible_token(""));
    assert!(!plausible_token("two words"));
    assert!(plausible_token("abc123"));
}
