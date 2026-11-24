//! The GitHub client against a fake server on 127.0.0.1: which requests
//! it sends, what it does with the responses, and that the token is not sent along
//! to a redirect.
#![cfg(feature = "github")]

use std::collections::HashMap;
use std::io::{BufRead, BufReader, Read, Write};
use std::net::TcpListener;
use std::sync::{Arc, Mutex};
use std::thread;

use tak::github::{ApiError, Client, InputKind, LogKind, RepoRef};

#[derive(Debug, Clone)]
struct Request {
    method: String,
    path: String,
    headers: HashMap<String, String>,
    body: String,
}

type Reply = (u16, Vec<(&'static str, String)>, String);

/// Starts a server that answers every request with `answer` and records everything.
fn server(
    answer: impl Fn(&Request) -> Reply + Send + 'static,
) -> (String, Arc<Mutex<Vec<Request>>>) {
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
            let mut parts = first.split_whitespace();
            let method = parts.next().unwrap_or_default().to_string();
            let path = parts.next().unwrap_or_default().to_string();
            let mut headers = HashMap::new();
            loop {
                let mut line = String::new();
                reader.read_line(&mut line).unwrap();
                let line = line.trim_end();
                if line.is_empty() {
                    break;
                }
                if let Some((k, v)) = line.split_once(':') {
                    headers.insert(k.trim().to_ascii_lowercase(), v.trim().to_string());
                }
            }
            let length: usize = headers
                .get("content-length")
                .and_then(|l| l.parse().ok())
                .unwrap_or(0);
            let mut body = vec![0; length];
            reader.read_exact(&mut body).unwrap();
            let request = Request {
                method,
                path,
                headers,
                body: String::from_utf8_lossy(&body).into_owned(),
            };
            let (status, extra, body) = answer(&request);
            log.lock().unwrap().push(request);
            let mut out = format!(
                "HTTP/1.1 {status} X\r\nContent-Length: {}\r\nConnection: close\r\n",
                body.len()
            );
            for (k, v) in extra {
                out.push_str(&format!("{k}: {v}\r\n"));
            }
            out.push_str("\r\n");
            out.push_str(&body);
            let _ = stream.write_all(out.as_bytes());
        }
    });
    (base, seen)
}

fn repo() -> RepoRef {
    RepoRef {
        owner: "o".into(),
        name: "r".into(),
    }
}

const RUNS: &str = r#"{"total_count":2,"workflow_runs":[
 {"id":11,"name":"CI","workflow_id":5,"display_title":"routes for application","run_number":411,"event":"push","status":"completed","conclusion":"failure","head_branch":"feature/x","head_sha":"7be03d1aaaaaaaa","actor":{"login":"maarten"},"created_at":"2026-11-17T09:00:00Z","run_started_at":"2026-11-17T09:00:05Z","updated_at":"2026-11-17T09:03:00Z","html_url":"https://github.com/o/r/actions/runs/11"},
 {"id":12,"name":"CI","workflow_id":5,"display_title":"show status","run_number":412,"event":"push","status":"in_progress","conclusion":null,"head_branch":"feature/x","head_sha":"a41c9e2bbbbbbbb","actor":{"login":"maarten"},"created_at":"2026-11-17T10:00:00Z","updated_at":"2026-11-17T10:01:00Z","html_url":"https://github.com/o/r/actions/runs/12"}
]}"#;

#[test]
fn runs_with_etag_and_token() {
    let (base, seen) = server(|req| {
        if req.headers.get("if-none-match").map(String::as_str) == Some("\"v1\"") {
            (304, vec![("ETag", "\"v1\"".into())], String::new())
        } else {
            (
                200,
                vec![
                    ("ETag", "\"v1\"".into()),
                    ("Content-Type", "application/json".into()),
                ],
                RUNS.into(),
            )
        }
    });
    let client = Client::with_base(&base, " tok123 \n");
    let runs = client.runs(&repo(), Some("feature/x"), 20).unwrap();
    assert_eq!(runs.len(), 2);
    assert_eq!(runs[0].title, "routes for application");
    assert_eq!(runs[0].conclusion.as_deref(), Some("failure"));
    assert_eq!(runs[0].sha, "7be03d1");
    assert_eq!(runs[0].actor, "maarten");
    assert!(!runs[0].active());
    assert!(runs[1].active());
    // Without run_started_at the creation time counts.
    assert_eq!(runs[1].started_at, "2026-11-17T10:00:00Z");

    // The second time the client asks with the ETag and gets the same from its cache.
    let again = client.runs(&repo(), Some("feature/x"), 20).unwrap();
    assert_eq!(again, runs);

    let seen = seen.lock().unwrap();
    assert_eq!(seen.len(), 2);
    assert_eq!(
        seen[0].path,
        "/repos/o/r/actions/runs?per_page=20&branch=feature%2Fx"
    );
    assert_eq!(seen[0].headers["authorization"], "Bearer tok123");
    assert_eq!(seen[0].headers["accept"], "application/vnd.github+json");
    assert!(seen[0].headers["user-agent"].starts_with("tak/"));
    assert_eq!(seen[0].headers.get("if-none-match"), None);
    assert_eq!(seen[1].headers["if-none-match"], "\"v1\"");
}

#[test]
fn error_codes() {
    let (base, _) = server(|req| match req.path.as_str() {
        "/user" => (401, vec![], r#"{"message":"Bad credentials"}"#.into()),
        "/repos/o/r/actions/workflows?per_page=100" => (
            403,
            vec![
                ("x-ratelimit-remaining", "0".into()),
                ("x-ratelimit-reset", "1800000000".into()),
            ],
            r#"{"message":"API rate limit exceeded"}"#.into(),
        ),
        "/repos/o/r/actions/runs/1/jobs?per_page=100" => (
            403,
            vec![("x-ratelimit-remaining", "4999".into())],
            r#"{"message":"Resource not accessible by personal access token"}"#.into(),
        ),
        "/repos/o/r/actions/runs/1/cancel" => (
            409,
            vec![],
            r#"{"message":"Cannot cancel a workflow run that is completed."}"#.into(),
        ),
        _ => (404, vec![], r#"{"message":"Not Found"}"#.into()),
    });
    let client = Client::with_base(&base, "s3cr3t-secret");
    assert_eq!(client.login().unwrap_err(), ApiError::Unauthorized);
    assert_eq!(
        client.workflows(&repo()).unwrap_err(),
        ApiError::RateLimited {
            reset: Some(1_800_000_000)
        }
    );
    assert_eq!(
        client.jobs(&repo(), 1).unwrap_err(),
        ApiError::Forbidden("Resource not accessible by personal access token".into())
    );
    assert_eq!(
        client.runs(&repo(), None, 5).unwrap_err(),
        ApiError::NotFound
    );
    let e = client.cancel(&repo(), 1).unwrap_err();
    assert_eq!(e.code(), "gh_failed");
    assert_eq!(
        e.arg().unwrap(),
        "409: Cannot cancel a workflow run that is completed."
    );
    // The token does not appear in any message.
    for e in [client.login().unwrap_err(), e] {
        assert!(
            !e.to_string().contains("s3cr3t") && !e.arg().unwrap_or_default().contains("s3cr3t")
        );
    }
}

#[test]
fn no_server_is_a_network_error() {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let base = format!("http://{}", listener.local_addr().unwrap());
    drop(listener);
    let e = Client::with_base(&base, "tok").login().unwrap_err();
    assert_eq!(e.code(), "gh_network");
}

#[test]
fn start_rerun_and_cancel() {
    let (base, seen) = server(|req| match (req.method.as_str(), req.path.as_str()) {
        ("POST", "/repos/o/r/actions/workflows/5/dispatches") => (204, vec![], String::new()),
        ("POST", _) => (201, vec![], "{}".into()),
        _ => (404, vec![], String::new()),
    });
    let client = Client::with_base(&base, "tok");
    client
        .dispatch(
            &repo(),
            5,
            "feature/x",
            &[
                ("environment".into(), "test".into()),
                ("quick".into(), "true".into()),
            ],
        )
        .unwrap();
    client.rerun(&repo(), 11, true).unwrap();
    client.rerun(&repo(), 11, false).unwrap();
    client.cancel(&repo(), 12).unwrap();
    let seen = seen.lock().unwrap();
    let body: serde_json::Value = serde_json::from_str(&seen[0].body).unwrap();
    assert_eq!(
        body,
        serde_json::json!({"ref": "feature/x", "inputs": {"environment": "test", "quick": "true"}})
    );
    assert_eq!(seen[0].headers["content-type"], "application/json");
    let paths: Vec<_> = seen[1..].iter().map(|r| r.path.as_str()).collect();
    assert_eq!(
        paths,
        [
            "/repos/o/r/actions/runs/11/rerun-failed-jobs",
            "/repos/o/r/actions/runs/11/rerun",
            "/repos/o/r/actions/runs/12/cancel"
        ]
    );
}

#[test]
fn log_via_redirect_without_token() {
    let (base, seen) = server(|req| {
        match req.path.as_str() {
        "/repos/o/r/actions/jobs/7/logs" => (302, vec![("Location", "/download/log.txt?sig=x".into())], String::new()),
        "/download/log.txt?sig=x" => (
            200,
            vec![("Content-Type", "text/plain".into())],
            "2026-11-17T10:00:00.0000000Z ##[group]Run cargo test\n2026-11-17T10:00:01.0000000Z test a ... ok\n2026-11-17T10:00:02.0000000Z ##[error]Process completed with exit code 101.\n".into(),
        ),
        _ => (404, vec![], String::new()),
    }
    });
    let log = Client::with_base(&base, "tok").job_log(&repo(), 7).unwrap();
    assert_eq!(log.lines.len(), 3);
    assert_eq!(log.lines[0].kind, LogKind::Group);
    assert_eq!(log.lines[1].text, "test a ... ok");
    assert_eq!(log.lines[2].kind, LogKind::Error);
    let seen = seen.lock().unwrap();
    assert_eq!(seen.len(), 2);
    assert_eq!(seen[0].headers["authorization"], "Bearer tok");
    assert_eq!(
        seen[1].headers.get("authorization"),
        None,
        "the token is not sent to the download link"
    );
}

#[test]
fn workflow_inputs_and_list() {
    let yaml = "on:\n  workflow_dispatch:\n    inputs:\n      environment:\n        type: choice\n        options: [test, acceptance]\n";
    let content = base64(yaml);
    let (base, seen) = server(move |req| {
        match req.path.as_str() {
        "/repos/o/r/actions/workflows?per_page=100" => (
            200,
            vec![],
            r#"{"total_count":1,"workflows":[{"id":5,"name":"Deploy","path":".github/workflows/deploy.yml","state":"active"}]}"#.into(),
        ),
        "/repos/o/r/contents/.github/workflows/deploy.yml?ref=feature%2Fx" => (200, vec![], format!(r#"{{"encoding":"base64","content":"{content}"}}"#)),
        _ => (404, vec![], String::new()),
    }
    });
    let client = Client::with_base(&base, "tok");
    let workflows = client.workflows(&repo()).unwrap();
    assert_eq!(workflows[0].name, "Deploy");
    assert_eq!(workflows[0].path, ".github/workflows/deploy.yml");
    let inputs = client
        .dispatch_inputs(&repo(), &workflows[0].path, "feature/x")
        .unwrap()
        .unwrap();
    assert_eq!(
        inputs[0].kind,
        InputKind::Choice(vec!["test".into(), "acceptance".into()])
    );
    assert_eq!(seen.lock().unwrap().len(), 2);
}

#[test]
fn repositories_across_multiple_pages() {
    let (base, seen) = server(|req| {
        let page: usize = req
            .path
            .rsplit("page=")
            .next()
            .and_then(|p| p.parse().ok())
            .unwrap_or(0);
        let count = if page == 1 { 100 } else { 3 };
        let items: Vec<String> = (0..count)
            .map(|i| {
                let name = if page == 2 && i == 0 { "../evil".to_string() } else { format!("repo-{page}-{i}") };
                format!(r#"{{"full_name":"maarten/{name}","name":"{name}","owner":{{"login":"maarten"}},"description":null,"private":{},"fork":false,"archived":false,"pushed_at":"2026-11-17T10:00:00Z"}}"#, i == 1)
            })
            .collect();
        (200, vec![], format!("[{}]", items.join(",")))
    });
    let repos = Client::with_base(&base, "tok").repos().unwrap();
    // 100 + 3, minus the name that is not a valid repository.
    assert_eq!(repos.len(), 102);
    assert_eq!(repos[0].full_name, "maarten/repo-1-0");
    assert_eq!(repos[0].description, "");
    assert!(repos[1].private);
    assert!(repos.iter().all(|r| !r.full_name.contains("..")));
    let seen = seen.lock().unwrap();
    assert_eq!(seen.len(), 2);
    assert_eq!(
        seen[0].path,
        "/user/repos?per_page=100&sort=pushed&affiliation=owner,collaborator,organization_member&page=1"
    );
}

/// Base64 with a line break every 60 characters, as GitHub provides it.
fn base64(s: &str) -> String {
    const T: &[u8] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::new();
    for chunk in s.as_bytes().chunks(3) {
        let b = [
            chunk[0],
            *chunk.get(1).unwrap_or(&0),
            *chunk.get(2).unwrap_or(&0),
        ];
        let n = (u32::from(b[0]) << 16) | (u32::from(b[1]) << 8) | u32::from(b[2]);
        for i in 0..4 {
            if i <= chunk.len() {
                out.push(T[((n >> (18 - 6 * i)) & 63) as usize] as char);
            } else {
                out.push('=');
            }
        }
        if out.len() % 61 == 60 {
            out.push_str("\\n");
        }
    }
    out
}
