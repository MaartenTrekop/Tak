//! The Azure DevOps client against a fake server on 127.0.0.1: the request it sends
//! and what it does with the answers.
#![cfg(feature = "azure")]

use std::io::{BufRead, BufReader, Write};
use std::net::TcpListener;
use std::sync::{Arc, Mutex};
use std::thread;

use tak::azure::{ApiError, Client, Directory, PrRole, PrState, Vote};

/// Request line and Authorization header of each request.
type Seen = Arc<Mutex<Vec<(String, String)>>>;

/// Starts a server that answers every request with `(status, content type, body)`
/// and records the request line and the Authorization header.
fn server(status: u16, content_type: &'static str, body: &'static str) -> (String, Seen) {
    routed(status, content_type, move |_| body)
}

/// Like `server`, with the body chosen by the request line.
fn routed(
    status: u16,
    content_type: &'static str,
    route: impl Fn(&str) -> &'static str + Send + 'static,
) -> (String, Seen) {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let base = format!("http://{}", listener.local_addr().unwrap());
    let seen = Arc::new(Mutex::new(Vec::new()));
    let log = seen.clone();
    thread::spawn(move || {
        for stream in listener.incoming() {
            let Ok(mut stream) = stream else { return };
            let mut reader = BufReader::new(stream.try_clone().unwrap());
            let mut first = String::new();
            if reader.read_line(&mut first).is_err() || first.is_empty() {
                continue;
            }
            let mut auth = String::new();
            loop {
                let mut line = String::new();
                reader.read_line(&mut line).unwrap();
                let line = line.trim_end();
                if line.is_empty() {
                    break;
                }
                if let Some((k, v)) = line.split_once(':') {
                    if k.eq_ignore_ascii_case("authorization") {
                        auth = v.trim().to_string();
                    }
                }
            }
            log.lock()
                .unwrap()
                .push((first.trim_end().to_string(), auth));
            let body = route(first.trim_end());
            let mut out = format!(
                "HTTP/1.1 {status} X\r\nContent-Length: {}\r\nConnection: close\r\n",
                body.len()
            );
            if status == 302 {
                out.push_str("Location: https://login.example.invalid/\r\n");
            }
            out.push_str(&format!("Content-Type: {content_type}\r\n\r\n{body}"));
            let _ = stream.write_all(out.as_bytes());
        }
    });
    (base, seen)
}

const LIST: &str = r#"{"count":1,"value":[{"id":"1","name":"api","project":{"name":"Shop"},
"remoteUrl":"https://contoso@dev.azure.com/contoso/Shop/_git/api",
"sshUrl":"git@ssh.dev.azure.com:v3/contoso/Shop/api","defaultBranch":"refs/heads/main"}]}"#;

#[test]
fn lists_repositories_with_basic_auth() {
    let (base, seen) = server(200, "application/json; charset=utf-8", LIST);
    let repos = Client::with_base(&base, "contoso", "secret")
        .repos()
        .unwrap();
    assert_eq!(repos.len(), 1);
    assert_eq!(repos[0].full_name(), "Shop/api");
    let seen = seen.lock().unwrap();
    assert_eq!(
        seen[0].0,
        "GET /contoso/_apis/git/repositories?api-version=7.1 HTTP/1.1"
    );
    assert_eq!(seen[0].1, "Basic OnNlY3JldA==");
}

#[test]
fn a_sign_in_page_means_the_token_was_not_accepted() {
    let (base, _) = server(203, "text/html", "<html>sign in</html>");
    assert_eq!(
        Client::with_base(&base, "contoso", "bad").repos(),
        Err(ApiError::Unauthorized)
    );
    let (base, seen) = server(302, "text/html", "");
    assert_eq!(
        Client::with_base(&base, "contoso", "bad").repos(),
        Err(ApiError::Unauthorized)
    );
    assert_eq!(
        seen.lock().unwrap().len(),
        1,
        "the redirect is not followed"
    );
}

#[test]
fn unknown_organization_and_missing_permission() {
    let (base, _) = server(404, "application/json", "{}");
    assert_eq!(
        Client::with_base(&base, "nobody", "t").repos(),
        Err(ApiError::NotFound)
    );
    let (base, _) = server(403, "application/json", r#"{"message":"no access"}"#);
    assert_eq!(
        Client::with_base(&base, "contoso", "t").repos(),
        Err(ApiError::Forbidden("no access".into()))
    );
    // An invalid name never leaves the computer.
    let (base, seen) = server(200, "application/json", LIST);
    assert_eq!(
        Client::with_base(&base, "../x", "t").repos(),
        Err(ApiError::NotFound)
    );
    assert!(seen.lock().unwrap().is_empty());
}

const TWO_PROJECTS: &str = r#"{"count":2,"value":[
{"id":"r1","name":"api","project":{"name":"My Shop"},
 "remoteUrl":"https://contoso@dev.azure.com/contoso/My%20Shop/_git/api","sshUrl":"git@ssh.dev.azure.com:v3/contoso/My%20Shop/api"},
{"id":"r2","name":"site","project":{"name":"Web"},
 "remoteUrl":"https://contoso@dev.azure.com/contoso/Web/_git/site","sshUrl":"git@ssh.dev.azure.com:v3/contoso/Web/site"}]}"#;

const ME: &str = r#"{"authenticatedUser":{"id":"user-1","providerDisplayName":"Maarten"}}"#;

const SHOP_PULLS: &str = r#"{"value":[{"pullRequestId":7,"title":"Old","status":"active",
"creationDate":"2026-12-01T08:00:00Z","sourceRefName":"refs/heads/a","targetRefName":"refs/heads/main",
"repository":{"id":"r1","name":"api","project":{"name":"My Shop"}}}]}"#;

const WEB_PULLS: &str = r#"{"value":[{"pullRequestId":9,"title":"New","status":"active",
"creationDate":"2026-12-08T08:00:00Z","sourceRefName":"refs/heads/b","targetRefName":"refs/heads/main",
"repository":{"id":"r2","name":"site","project":{"name":"Web"}}}]}"#;

#[test]
fn my_pull_requests_from_every_project() {
    let (base, seen) = routed(200, "application/json", |line| {
        if line.contains("/_apis/git/repositories") {
            TWO_PROJECTS
        } else if line.contains("/_apis/connectionData") {
            ME
        } else if line.contains("/My%20Shop/") {
            SHOP_PULLS
        } else {
            WEB_PULLS
        }
    });
    let client = Client::with_base(&base, "contoso", "secret");
    let directory = client.directory().unwrap();
    let pulls = client
        .pulls(&directory, PrRole::Mine, PrState::Active)
        .unwrap();
    assert!(pulls.skipped.is_empty());
    let pulls = pulls.pulls;
    let ids: Vec<u64> = pulls.iter().map(|p| p.id).collect();
    assert_eq!(ids, [9, 7], "newest first");
    assert_eq!(
        pulls[1].web_url,
        "https://dev.azure.com/contoso/My%20Shop/_git/api/pullrequest/7"
    );
    assert_eq!(
        pulls[0].ssh_url,
        "git@ssh.dev.azure.com:v3/contoso/Web/site"
    );
    let seen = seen.lock().unwrap();
    let lines: Vec<&str> = seen.iter().map(|(l, _)| l.as_str()).collect();
    assert!(lines.contains(
        &"GET /contoso/My%20Shop/_apis/git/pullrequests?searchCriteria.creatorId=user-1&searchCriteria.status=active&$top=100&api-version=7.1 HTTP/1.1"
    ), "{lines:?}");
    assert!(seen.iter().all(|(_, auth)| auth == "Basic OnNlY3JldA=="));
    assert_eq!(seen.len(), 4, "repositories, user, one request per project");
}

#[test]
fn a_project_that_does_not_answer_is_skipped() {
    let shop_only = |shop: &'static str, web: &'static str| {
        let (base, _) = routed(200, "application/json", move |line| {
            if line.contains("/_apis/git/repositories") {
                TWO_PROJECTS
            } else if line.contains("/_apis/connectionData") {
                ME
            } else if line.contains("/My%20Shop/") {
                shop
            } else {
                web
            }
        });
        let client = Client::with_base(&base, "contoso", "secret");
        client.pulls(&client.directory().unwrap(), PrRole::Mine, PrState::Active)
    };
    let list = shop_only(SHOP_PULLS, "no json").unwrap();
    assert_eq!(list.pulls.iter().map(|p| p.id).collect::<Vec<_>>(), [7]);
    assert_eq!(list.skipped, ["Web"]);
    assert!(shop_only("no json", "no json").is_err(), "none answered");
}

#[test]
fn a_refused_token_stops_the_pull_requests() {
    let (base, _) = server(401, "application/json", "{}");
    assert_eq!(
        Client::with_base(&base, "contoso", "bad").directory(),
        Err(ApiError::Unauthorized)
    );
}

#[test]
fn pull_requests_to_review_with_my_own_vote() {
    const REVIEW: &str = r#"{"value":[
{"pullRequestId":11,"title":"Not voted","status":"active","creationDate":"2026-12-02T08:00:00Z",
 "repository":{"id":"r1","name":"api","project":{"name":"My Shop"}},
 "reviewers":[{"id":"USER-1","displayName":"Me","vote":0},{"id":"x","displayName":"Other","vote":10}]},
{"pullRequestId":10,"title":"Approved","status":"active","creationDate":"2026-12-01T08:00:00Z",
 "repository":{"id":"r1","name":"api","project":{"name":"My Shop"}},
 "reviewers":[{"id":"user-1","displayName":"Me","vote":10}]}]}"#;
    let (base, seen) = routed(200, "application/json", |line| {
        if line.contains("/My%20Shop/") {
            REVIEW
        } else {
            r#"{"value":[]}"#
        }
    });
    let directory = Directory {
        user: "user-1".into(),
        repos: tak::azure::parse_repos(TWO_PROJECTS).unwrap(),
    };
    let list = Client::with_base(&base, "contoso", "secret")
        .pulls(&directory, PrRole::Review, PrState::Active)
        .unwrap();
    let votes: Vec<_> = list.pulls.iter().map(|p| (p.id, p.my_vote)).collect();
    assert_eq!(votes, [(11, Some(Vote::None)), (10, Some(Vote::Approved))]);
    let seen = seen.lock().unwrap();
    assert_eq!(
        seen.len(),
        2,
        "with a known directory only one request per project"
    );
    assert!(seen
        .iter()
        .all(|(l, _)| l.contains("searchCriteria.reviewerId=user-1&")));
}
