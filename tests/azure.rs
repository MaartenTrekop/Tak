//! The Azure DevOps client against a fake server on 127.0.0.1: the request it sends
//! and what it does with the answers.
#![cfg(feature = "azure")]

use std::io::{BufRead, BufReader, Write};
use std::net::TcpListener;
use std::sync::{Arc, Mutex};
use std::thread;

use tak::azure::{ApiError, Client};

/// Request line and Authorization header of each request.
type Seen = Arc<Mutex<Vec<(String, String)>>>;

/// Starts a server that answers every request with `(status, content type, body)`
/// and records the request line and the Authorization header.
fn server(status: u16, content_type: &'static str, body: &'static str) -> (String, Seen) {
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
