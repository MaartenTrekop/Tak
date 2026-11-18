use super::*;

fn account(id: &str, provider: Provider) -> Account {
    Account {
        id: id.into(),
        name: "Test Persoon".into(),
        email: "test@example.invalid".into(),
        provider,
        ssh_key: None,
        username: None,
    }
}

#[test]
fn herkent_provider_uit_url() {
    assert_eq!(
        Provider::from_url("https://github.com/naam/repo.git"),
        Provider::GitHub
    );
    assert_eq!(
        Provider::from_url("git@github.com:naam/repo.git"),
        Provider::GitHub
    );
    assert_eq!(
        Provider::from_url("ssh://git@github.com:22/naam/repo.git"),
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
        Provider::from_url("https://gitlab.com/naam/repo.git"),
        Provider::Other
    );
    // Een host die alleen op github lijkt, telt niet.
    assert_eq!(
        Provider::from_url("https://github.com.example.org/naam/repo.git"),
        Provider::Other
    );
    assert_eq!(Provider::from_url("/lokaal/pad/repo"), Provider::Other);
}

#[test]
fn keurt_ongeldige_velden_af() {
    assert!(account("werk", Provider::GitHub).validate().is_ok());
    assert!(account("Werk", Provider::GitHub).validate().is_err());
    assert!(account("werk plek", Provider::GitHub).validate().is_err());
    assert!(account("-werk", Provider::GitHub).validate().is_err());
    let mut a = account("werk", Provider::GitHub);
    a.email = "geen-apenstaartje".into();
    assert!(a.validate().is_err());
    a.email = "a@b.example\nuser.name=x".into();
    assert!(a.validate().is_err());
    a.email = "a@b.example".into();
    a.name = "--global".into();
    assert!(a.validate().is_err());
}

#[test]
fn quote_het_sleutelpad_voor_de_shell() {
    assert_eq!(
        shell_quote("/home/ik/.ssh/id werk"),
        "'/home/ik/.ssh/id werk'"
    );
    assert_eq!(shell_quote("/pad/o'brien"), r"'/pad/o'\''brien'");
    let mut a = account("werk", Provider::GitHub);
    a.ssh_key = Some("/home/ik/.ssh/id; rm -rf x".into());
    assert_eq!(
        a.ssh_command().unwrap(),
        "ssh -i '/home/ik/.ssh/id; rm -rf x' -o IdentitiesOnly=yes"
    );
}

#[test]
fn stelt_accounts_voor_op_provider() {
    let accounts = vec![
        account("werk", Provider::AzureDevOps),
        account("prive", Provider::GitHub),
    ];
    let remotes = vec![
        (
            "upstream".to_string(),
            "https://dev.azure.com/org/p/_git/r".to_string(),
        ),
        (
            "origin".to_string(),
            "git@github.com:naam/repo.git".to_string(),
        ),
    ];
    let found = suggest(&accounts, &remotes);
    assert_eq!(found.len(), 1);
    assert_eq!(found[0].id, "prive");
    assert!(suggest(&accounts, &[]).is_empty());
    assert!(suggest(
        &accounts,
        &[("origin".into(), "https://gitlab.com/x/y".into())]
    )
    .is_empty());
}
