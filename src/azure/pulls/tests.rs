use super::*;

const PULLS: &str = r#"{"count":2,"value":[
{"pullRequestId":4812,"title":"HYP-2231 Fixed rate per loan part","description":"Adds the period.",
 "status":"active","isDraft":false,"mergeStatus":"succeeded",
 "creationDate":"2026-12-09T07:02:00.123Z","closedDate":"0001-01-01T00:00:00",
 "sourceRefName":"refs/heads/feature/HYP-2231-rate","targetRefName":"refs/heads/main",
 "repository":{"id":"r1","name":"mortgage-api","project":{"id":"p1","name":"Mortgages"}},
 "reviewers":[
  {"displayName":"Jolijn","vote":10,"isRequired":false},
  {"displayName":"Ruben","vote":5},
  {"displayName":"Team Mortgages","vote":0,"isRequired":true,"isContainer":true},
  {"displayName":"Pim","vote":-5},
  {"displayName":"Sam","vote":-10}]},
{"pullRequestId":4790,"title":"Draft","status":"completed","isDraft":true,
 "creationDate":"2026-12-08T10:00:00Z","closedDate":"2026-12-08T12:00:00Z",
 "sourceRefName":"refs/heads/bugfix/x","targetRefName":"refs/heads/main",
 "repository":{"id":"r2","name":"portal","project":{"name":"Mortgages"}}},
{"title":"no id, left out"}]}"#;

#[test]
fn reads_pull_requests() {
    let pulls = parse_pulls(PULLS).unwrap();
    assert_eq!(pulls.len(), 2);
    let pr = &pulls[0];
    assert_eq!(pr.id, 4812);
    assert_eq!(pr.project, "Mortgages");
    assert_eq!(pr.repository, "mortgage-api");
    assert_eq!(pr.source_branch, "feature/HYP-2231-rate");
    assert_eq!(pr.target_branch, "main");
    assert_eq!(pr.merge_status, "succeeded");
    assert_eq!(pr.closed, None, "0001-01-01 means still open");
    let votes: Vec<Vote> = pr.reviewers.iter().map(|r| r.vote).collect();
    assert_eq!(
        votes,
        [
            Vote::Approved,
            Vote::ApprovedWithSuggestions,
            Vote::None,
            Vote::WaitingForAuthor,
            Vote::Rejected
        ]
    );
    assert!(pr.reviewers[2].required && pr.reviewers[2].group);
    assert!(pulls[1].draft);
    assert_eq!(pulls[1].closed.as_deref(), Some("2026-12-08T12:00:00Z"));
    assert!(pulls[1].reviewers.is_empty());
}

#[test]
fn bad_answers_are_parse_errors() {
    assert!(matches!(parse_pulls("{}"), Err(ApiError::Parse(_))));
    assert!(matches!(parse_pulls("<html>"), Err(ApiError::Parse(_))));
    assert!(matches!(
        parse_user_id(r#"{"authenticatedUser":{}}"#),
        Err(ApiError::Parse(_))
    ));
    assert_eq!(
        parse_user_id(r#"{"authenticatedUser":{"id":"abc-1"}}"#).unwrap(),
        "abc-1"
    );
}

#[test]
fn states_round_trip() {
    for s in [
        PrState::Active,
        PrState::Completed,
        PrState::Abandoned,
        PrState::All,
    ] {
        assert_eq!(PrState::parse(s.query()), Some(s));
    }
    assert_eq!(PrState::parse("open"), None);
}

#[test]
fn segments_are_encoded() {
    assert_eq!(encode_segment("My Project"), "My%20Project");
    assert_eq!(encode_segment("a/b?c&d"), "a%2Fb%3Fc%26d");
    assert_eq!(encode_segment("Hypotheken-2"), "Hypotheken-2");
}

#[test]
fn web_address_drops_the_user_name() {
    let repo = AzureRepo {
        id: "1".into(),
        name: "api".into(),
        project: "Shop".into(),
        remote_url: "https://contoso@dev.azure.com/contoso/Shop/_git/api".into(),
        ssh_url: String::new(),
        default_branch: "main".into(),
        size: 0,
    };
    assert_eq!(
        repo.web_url(),
        "https://dev.azure.com/contoso/Shop/_git/api"
    );
}

#[test]
fn the_same_repository_in_every_address_form() {
    let key = Some((
        "contoso".to_string(),
        "my project".to_string(),
        "api".to_string(),
    ));
    for url in [
        "https://contoso@dev.azure.com/contoso/My%20Project/_git/api",
        "https://dev.azure.com/Contoso/My%20Project/_git/API",
        "https://contoso.visualstudio.com/My%20Project/_git/api",
        "https://contoso.visualstudio.com/DefaultCollection/My%20Project/_git/api",
        "git@ssh.dev.azure.com:v3/contoso/My%20Project/api",
        "contoso@vs-ssh.visualstudio.com:v3/contoso/My%20Project/api",
    ] {
        assert_eq!(repo_key(url), key, "{url}");
    }
    assert_eq!(
        repo_key("https://dev.azure.com/contoso/_git/api"),
        Some(("contoso".into(), "api".into(), "api".into()))
    );
    for url in [
        "git@github.com:contoso/api.git",
        "https://github.com/contoso/api",
        "https://dev.azure.com/contoso/Shop/_git/api/extra",
        "https://dev.azure.com/contoso/Shop/api",
        "",
    ] {
        assert_eq!(repo_key(url), None, "{url}");
    }
}

#[test]
fn newest_first() {
    let mut pulls = parse_pulls(PULLS).unwrap();
    pulls.reverse();
    sort_newest_first(&mut pulls);
    assert_eq!(pulls[0].id, 4812);
}
