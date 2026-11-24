use super::*;

/// Saving, reading and deleting in the real secret store. Runs on Windows
/// (Credential Manager); on Linux in CI there is no Secret Service.
#[test]
#[cfg(windows)]
fn token_in_the_secret_store() {
    let account = format!("tak-test-{}", std::process::id());
    assert!(matches!(read_token(&account), Ok(None)));
    entry(&account)
        .ok()
        .unwrap()
        .set_password("ghp_test_123")
        .unwrap();
    assert!(matches!(read_token(&account), Ok(Some(t)) if t == "ghp_test_123"));
    entry(&account).ok().unwrap().delete_credential().unwrap();
    assert!(matches!(read_token(&account), Ok(None)));
}

#[test]
fn clone_url_per_account() {
    assert_eq!(
        clone_url("o/r", true).ok().unwrap(),
        "git@github.com:o/r.git"
    );
    assert_eq!(
        clone_url("o/r", false).ok().unwrap(),
        "https://github.com/o/r.git"
    );
    for bad in ["o", "o/r/x", "../r", "o/r --upload-pack=x", ""] {
        assert!(clone_url(bad, false).is_err(), "{bad}");
    }
}

#[test]
fn an_odd_token_is_not_stored() {
    assert!(plausible_token("ghp_abcDEF123"));
    assert!(plausible_token("github_pat_11AAAA_bbbb"));
    for bad in ["", "ghp_a b", "ghp_a\nb", "ghp_é", &"x".repeat(1025)] {
        assert!(!plausible_token(bad), "{bad:?}");
    }
}
