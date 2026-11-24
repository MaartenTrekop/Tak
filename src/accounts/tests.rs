use super::*;

fn account(id: &str, provider: Provider) -> Account {
    Account {
        id: id.into(),
        name: "Test Person".into(),
        email: "test@example.invalid".into(),
        provider,
        ssh_key: None,
        username: None,
    }
}

#[test]
fn detects_provider_from_url() {
    assert_eq!(
        Provider::from_url("https://github.com/user/repo.git"),
        Provider::GitHub
    );
    assert_eq!(
        Provider::from_url("git@github.com:user/repo.git"),
        Provider::GitHub
    );
    assert_eq!(
        Provider::from_url("ssh://git@github.com:22/user/repo.git"),
        Provider::GitHub
    );
    assert_eq!(
        Provider::from_url("https://org@dev.azure.com/org/project/_git/repo"),
        Provider::AzureDevOps
    );
    assert_eq!(
        Provider::from_url("git@ssh.dev.azure.com:v3/org/project/repo"),
        Provider::AzureDevOps
    );
    assert_eq!(
        Provider::from_url("https://org.visualstudio.com/project/_git/repo"),
        Provider::AzureDevOps
    );
    assert_eq!(
        Provider::from_url("https://gitlab.com/user/repo.git"),
        Provider::Other
    );
    // A host that only looks like github does not count.
    assert_eq!(
        Provider::from_url("https://github.com.example.org/user/repo.git"),
        Provider::Other
    );
    assert_eq!(Provider::from_url("/local/path/repo"), Provider::Other);
}

#[test]
fn rejects_invalid_fields() {
    assert!(account("work", Provider::GitHub).validate().is_ok());
    assert!(account("Werk", Provider::GitHub).validate().is_err());
    assert!(account("work place", Provider::GitHub).validate().is_err());
    assert!(account("-werk", Provider::GitHub).validate().is_err());
    let mut a = account("work", Provider::GitHub);
    a.email = "no-at-sign".into();
    assert!(a.validate().is_err());
    a.email = "a@b.example\nuser.name=x".into();
    assert!(a.validate().is_err());
    a.email = "a@b.example".into();
    a.name = "--global".into();
    assert!(a.validate().is_err());
}

#[test]
fn quotes_the_key_path_for_the_shell() {
    assert_eq!(
        shell_quote("/home/me/.ssh/id work"),
        "'/home/me/.ssh/id work'"
    );
    assert_eq!(shell_quote("/pad/o'brien"), r"'/pad/o'\''brien'");
    let mut a = account("work", Provider::GitHub);
    a.ssh_key = Some("/home/me/.ssh/id; rm -rf x".into());
    assert_eq!(
        a.ssh_command().unwrap(),
        "ssh -i '/home/me/.ssh/id; rm -rf x' -o IdentitiesOnly=yes"
    );
}

#[test]
fn suggests_accounts_by_provider() {
    let accounts = vec![
        account("work", Provider::AzureDevOps),
        account("personal", Provider::GitHub),
    ];
    let remotes = vec![
        (
            "upstream".to_string(),
            "https://dev.azure.com/org/p/_git/r".to_string(),
        ),
        (
            "origin".to_string(),
            "git@github.com:user/repo.git".to_string(),
        ),
    ];
    let found = suggest(&accounts, &remotes);
    assert_eq!(found.len(), 1);
    assert_eq!(found[0].id, "personal");
    assert!(suggest(&accounts, &[]).is_empty());
    assert!(suggest(
        &accounts,
        &[("origin".into(), "https://gitlab.com/x/y".into())]
    )
    .is_empty());
}
