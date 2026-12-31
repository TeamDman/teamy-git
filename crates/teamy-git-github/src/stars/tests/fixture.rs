use super::StarStore;
use reqwest::Url;
use std::fmt::Write as _;
use std::fs;
use std::io::BufRead;
use std::io::BufReader;
use std::io::Write;
use std::net::TcpListener;
use std::path::Path;
use std::thread;
use std::thread::JoinHandle;
use std::time::Duration;
use std::time::Instant;
use teamy_cancellation::CancellationToken;

pub(super) const LOGIN: &str = "test-account";
pub(super) const TIE: &str = "2026-12-01T00:00:00Z";
pub(super) const OLD: &str = "2026-11-30T23:59:59Z";
pub(super) const NEW: &str = "2026-12-02T00:00:00Z";

pub(super) fn row(id: u64, name: &str, at: &str) -> String {
    format!(
        r#"{{"starred_at":"{at}","repo":{{"id":{id},"full_name":"org/{name}","html_url":"https://github.com/org/{name}","description":"line 1, \"quoted\"\nline 2","language":"Rust","topics":["cli","catalog"],"created_at":"2004-01-01T00:00:00Z"}}}}"#
    )
}

pub(super) fn response(status: u16, headers: &str, body: &str) -> String {
    format!(
        "HTTP/1.1 {status} Fixture\r\nContent-Type: application/json\r\nConnection: close\r\nContent-Length: {}\r\n{headers}\r\n{body}",
        body.len()
    )
}

pub(super) fn page(rows: &[String], next: Option<u32>, tag: &str) -> String {
    let mut headers = String::new();
    if let Some(p) = next {
        headers = format!(
            "Link: <ORIGIN/users/{LOGIN}/starred?direction=desc&per_page=100&page={p}&sort=created>; rel=\"next\"\r\n"
        );
    }
    if !tag.is_empty() {
        write!(headers, "ETag: \"{tag}\"\r\n").unwrap();
    }
    response(200, &headers, &format!("[{}]", rows.join(",")))
}

pub(super) fn saved(home: &Path) -> Vec<u8> {
    fs::read(home.join("hub/stars/catalog.json")).unwrap()
}

pub(super) fn server(
    home: &Path,
    replies: Vec<String>,
    cancel: Option<CancellationToken>,
) -> (StarStore, JoinHandle<Vec<String>>) {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    listener.set_nonblocking(true).unwrap();
    let base = format!("http://{}", listener.local_addr().unwrap());
    let store = StarStore::fixture(home, Url::parse(&base).unwrap());
    let thread = thread::spawn(move || {
        let mut requests = Vec::new();
        for reply in replies {
            let start = Instant::now();
            let mut stream = loop {
                if let Ok((s, _)) = listener.accept() {
                    break s;
                }
                assert!(
                    start.elapsed() < Duration::from_secs(5),
                    "Fixture did not receive its expected request"
                );
                thread::sleep(Duration::from_millis(3));
            };
            // On Windows an accepted stream inherits the listener's nonblocking
            // mode. Give each fixture exchange a real bounded blocking read.
            stream.set_nonblocking(false).unwrap();
            stream
                .set_write_timeout(Some(Duration::from_secs(3)))
                .unwrap();
            stream
                .set_read_timeout(Some(Duration::from_secs(3)))
                .unwrap();
            let mut request = String::new();
            let mut read = BufReader::new(&stream);
            while !request.ends_with("\r\n\r\n") {
                assert!(request.len() < 16384 && read.read_line(&mut request).unwrap() > 0);
            }
            let lower = request.to_lowercase();
            assert!(lower.contains("accept: application/vnd.github.star+json\r\n"));
            assert!(lower.contains("x-github-api-version: 2022-11-28\r\n"));
            assert!(!lower.contains("authorization:") && !lower.contains("cookie:"));
            assert!(!lower.contains("since="));
            requests.push(lower);
            if reply == "CANCEL" {
                cancel
                    .as_ref()
                    .unwrap()
                    .request_cancel("fixture interrupted while reading page");
                thread::sleep(Duration::from_millis(40));
            } else {
                // Resolve a future primary reset when sending the response,
                // independent of how long generating earlier pages took.
                let reply = reply.replace("ORIGIN", &base);
                let reply = if reply.contains("FIXTURE_SOON") {
                    reply.replace(
                        "FIXTURE_SOON",
                        &(chrono::Utc::now().timestamp() + 1).to_string(),
                    )
                } else {
                    reply
                };
                stream.write_all(reply.as_bytes()).unwrap();
            }
        }
        requests
    });
    (store, thread)
}
