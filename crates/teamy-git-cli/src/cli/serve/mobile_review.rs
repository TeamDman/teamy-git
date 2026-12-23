use super::mobile_wire::ContextPage;
use super::mobile_wire::DiffPage;
use super::mobile_wire::File;
use super::mobile_wire::PageGap;
use super::mobile_wire::Review;
use super::mobile_wire::Row;
use super::review_serve_cli::ServeArgs;
use crate::domain::EolMode;
use crate::domain::FileChangeKind;
use crate::domain::SessionId;
use crate::operations::DiffOptions;
use crate::operations::FilesDiffOperation;
use crate::operations::FilesListOperation;
use crate::operations::FilesListRequest;
use crate::paths::AppHome;
use crate::store::SessionStore;
use eyre::Context;
use eyre::ensure;
use http_body_util::Full;
use hyper::Method;
use hyper::Request;
use hyper::Response;
use hyper::StatusCode;
use hyper::body::Bytes;
use hyper::header::AUTHORIZATION;
use hyper::header::CACHE_CONTROL;
use hyper::header::CONTENT_LENGTH;
use hyper::header::CONTENT_TYPE;
use hyper::header::TRANSFER_ENCODING;
use hyper::header::X_CONTENT_TYPE_OPTIONS;
use std::fmt::Display;
use std::fs;
use std::io::Read;
use std::ops::Range;
use subtle::ConstantTimeEq;

const PAGE_ROWS: usize = 100;
const CONTEXT_RADIUS: usize = 4;
const MAX_FILES: usize = 512;
const MAX_ROWS: usize = 65_536;
const MAX_TEXT: usize = 8 * 1024 * 1024;
const MAX_RESPONSE: usize = 1024 * 1024;

pub(super) struct MobileReview {
    token: [u8; 64],
    index: Review,
    diffs: Vec<MobileDiff>,
}

impl MobileReview {
    pub fn load(args: ServeArgs) -> eyre::Result<Self> {
        let mut token_file = Vec::with_capacity(67);
        fs::File::open(args.token_file)
            .wrap_err("could not open the bearer credential file")?
            .take(67)
            .read_to_end(&mut token_file)
            .wrap_err("could not read the bearer credential file")?;
        let token = parse_token(&token_file)?;
        let title = args.title.unwrap_or_else(|| "Teamy Git review".to_owned());
        ensure!(
            !title.is_empty() && title.len() <= 256 && !title.chars().any(char::is_control),
            "invalid review display title"
        );

        let store = SessionStore::new(AppHome::resolve()?);
        let id = SessionId::parse(args.session)?;
        let session = store.load_session(&id)?;
        ensure!(
            session.source.folders.is_some(),
            "this preview serves pinned folder reviews only"
        );
        let report = FilesListOperation::execute(
            &store,
            FilesListRequest {
                session_id: id.clone(),
            },
        )?;
        ensure!(
            report.session_revision == session.revision && report.comparison == session.comparison,
            "saved review changed while preparing the share"
        );
        ensure!(report.files.len() <= MAX_FILES, "too many changed files");

        let mut files = Vec::with_capacity(report.files.len());
        let mut diffs = Vec::with_capacity(report.files.len());
        let mut total_rows = 0;
        let mut total_text = 0;
        for (index, file) in report.files.into_iter().enumerate() {
            ensure!(file.path.as_str().len() <= 1024, "changed path is too long");
            let diff = FilesDiffOperation::with_options(
                &store,
                id.clone(),
                &file.path,
                DiffOptions {
                    context: None,
                    eol: EolMode::IgnoreCrlf,
                    ..DiffOptions::default()
                },
            )?;
            ensure!(
                diff.session_revision == session.revision,
                "saved review changed while preparing the share"
            );
            total_rows += diff.lines.len();
            ensure!(total_rows <= MAX_ROWS, "too many diff rows");
            let rows = diff
                .lines
                .into_iter()
                .map(|line| {
                    ensure!(
                        line.text.len() <= 1024,
                        "diff line exceeds the mobile limit"
                    );
                    total_text += line.text.len();
                    ensure!(total_text <= MAX_TEXT, "diff text exceeds the mobile limit");
                    let kind = match (line.base_line, line.head_line) {
                        (None, Some(_)) => "added",
                        (Some(_), None) => "deleted",
                        _ => "context",
                    };
                    Ok(Row {
                        kind,
                        base_line: line.base_line,
                        head_line: line.head_line,
                        text: line.text,
                    })
                })
                .collect::<eyre::Result<Vec<_>>>()?;
            let kind = match file.change_kind {
                FileChangeKind::Added => "added",
                FileChangeKind::Modified => "modified",
                FileChangeKind::Deleted => "deleted",
                FileChangeKind::Renamed => "renamed",
            };
            files.push(File {
                id: index,
                path: file.path.as_str().to_owned(),
                kind,
            });
            diffs.push(MobileDiff::new(rows));
        }
        let current = store.load_session(&id)?;
        ensure!(
            current.revision == session.revision
                && current.comparison == session.comparison
                && current.source == session.source,
            "saved review changed while preparing the share"
        );
        Ok(Self {
            token,
            index: Review { title, files },
            diffs,
        })
    }

    pub fn respond<B>(&self, request: &Request<B>) -> Response<Full<Bytes>> {
        if !self.authorized(request) {
            return failure(StatusCode::UNAUTHORIZED);
        }
        if request.method() != Method::GET {
            return failure(StatusCode::METHOD_NOT_ALLOWED);
        }
        if request.headers().contains_key(TRANSFER_ENCODING)
            || request
                .headers()
                .get_all(CONTENT_LENGTH)
                .iter()
                .any(|length| length.as_bytes() != b"0")
        {
            return failure(StatusCode::BAD_REQUEST);
        }
        let uri = request.uri();
        if uri.path() == "/v1/review" && uri.query().is_none() {
            return json(facet_json::to_vec(&self.index));
        }
        if let Some(path) = uri.path().strip_prefix("/v1/context/") {
            let Some((file, gap)) = path.split_once('/') else {
                return failure(StatusCode::NOT_FOUND);
            };
            let Some((diff, gap)) = decimal(file)
                .and_then(|id| self.diffs.get(id))
                .zip(decimal(gap))
            else {
                return failure(StatusCode::NOT_FOUND);
            };
            return match page_offset(uri.query()) {
                Some(offset) => diff.context(gap, offset),
                None => failure(StatusCode::BAD_REQUEST),
            };
        }
        let Some(id) = uri.path().strip_prefix("/v1/diff/").and_then(decimal) else {
            return failure(StatusCode::NOT_FOUND);
        };
        let Some(file) = self.index.files.get(id) else {
            return failure(StatusCode::NOT_FOUND);
        };
        let Some(diff) = self.diffs.get(id) else {
            return failure(StatusCode::NOT_FOUND);
        };
        match page_offset(uri.query()) {
            Some(offset) => diff.page(&file.path, offset),
            None => failure(StatusCode::BAD_REQUEST),
        }
    }

    fn authorized<B>(&self, request: &Request<B>) -> bool {
        let mut values = request.headers().get_all(AUTHORIZATION).iter();
        let Some(token) = values
            .next()
            .and_then(|value| value.as_bytes().strip_prefix(b"Bearer "))
        else {
            return false;
        };
        values.next().is_none() && bool::from(self.token.as_slice().ct_eq(token))
    }
}

struct MobileDiff {
    rows: Vec<Row>,
    visible: Vec<usize>,
    // Each hidden run is before the given index in the visible-row sequence.
    gaps: Vec<(usize, Range<usize>)>,
}

impl MobileDiff {
    fn new(rows: Vec<Row>) -> Self {
        let mut mask = vec![false; rows.len()];
        let mut through = 0;
        for (i, row) in rows.iter().enumerate() {
            if row.kind != "context" {
                let start = through.max(i.saturating_sub(CONTEXT_RADIUS));
                through = rows.len().min(i + CONTEXT_RADIUS + 1);
                mask[start..through].fill(true);
            }
        }
        let mut visible = Vec::new();
        let mut gaps = Vec::new();
        let mut start = 0;
        for (i, keep) in mask.into_iter().enumerate() {
            if keep {
                if start < i {
                    gaps.push((visible.len(), start..i));
                }
                visible.push(i);
                start = i + 1;
            }
        }
        if start < rows.len() {
            gaps.push((visible.len(), start..rows.len()));
        }
        Self {
            rows,
            visible,
            gaps,
        }
    }

    fn page(&self, path: &str, offset: usize) -> Response<Full<Bytes>> {
        let end = self.visible.len().min(offset.saturating_add(PAGE_ROWS));
        let Some(window) = self.visible.get(offset..end) else {
            return failure(StatusCode::BAD_REQUEST);
        };
        let rows: Vec<&Row> = window.iter().map(|&i| &self.rows[i]).collect();
        let final_page = end == self.visible.len();
        let gaps = self
            .gaps
            .iter()
            .enumerate()
            .filter(|(_, (before, _))| {
                offset <= *before && (*before < end || (final_page && *before == end))
            })
            .map(|(id, (before, range))| PageGap {
                id,
                before: before - offset,
                count: range.len(),
            })
            .collect();
        json(facet_json::to_vec(&DiffPage {
            path,
            rows: &rows,
            next_offset: (!final_page).then_some(end),
            gaps,
        }))
    }

    fn context(&self, id: usize, offset: usize) -> Response<Full<Bytes>> {
        let Some((_, range)) = self.gaps.get(id) else {
            return failure(StatusCode::NOT_FOUND);
        };
        if offset >= range.len() {
            return failure(StatusCode::BAD_REQUEST);
        }
        let end = range.len().min(offset.saturating_add(PAGE_ROWS));
        json(facet_json::to_vec(&ContextPage {
            rows: &self.rows[range.start + offset..range.start + end],
            next_offset: (end < range.len()).then_some(end),
        }))
    }
}

fn page_offset(query: Option<&str>) -> Option<usize> {
    match query {
        None => Some(0),
        Some(query) => query.strip_prefix("offset=").and_then(decimal),
    }
}

fn decimal(value: &str) -> Option<usize> {
    if value.is_empty() || !value.bytes().all(|byte| byte.is_ascii_digit()) {
        return None;
    }
    value.parse().ok()
}

fn parse_token(bytes: &[u8]) -> eyre::Result<[u8; 64]> {
    let bytes = bytes
        .strip_suffix(b"\r\n")
        .or_else(|| bytes.strip_suffix(b"\n"))
        .unwrap_or(bytes);
    ensure!(
        bytes.len() == 64 && bytes.iter().all(u8::is_ascii_hexdigit),
        "credential file must contain exactly 64 hex characters"
    );
    Ok(bytes.try_into()?)
}

fn json<E: Display>(encoded: Result<Vec<u8>, E>) -> Response<Full<Bytes>> {
    match encoded {
        Ok(body) if body.len() <= MAX_RESPONSE => response(StatusCode::OK, Bytes::from(body)),
        Ok(body) => {
            tracing::warn!(
                bytes = body.len(),
                max_bytes = MAX_RESPONSE,
                "Mobile review JSON response exceeded maximum response size"
            );
            failure(StatusCode::INTERNAL_SERVER_ERROR)
        }
        Err(error) => {
            tracing::warn!(%error, "Failed to encode mobile review JSON response");
            failure(StatusCode::INTERNAL_SERVER_ERROR)
        }
    }
}

fn failure(status: StatusCode) -> Response<Full<Bytes>> {
    response(
        status,
        Bytes::from_static(br#"{"error":"request rejected"}"#),
    )
}

fn response(status: StatusCode, body: Bytes) -> Response<Full<Bytes>> {
    Response::builder()
        .status(status)
        .header(CONTENT_TYPE, "application/json; charset=utf-8")
        .header(CACHE_CONTROL, "no-store")
        .header(X_CONTENT_TYPE_OPTIONS, "nosniff")
        .body(Full::new(body))
        .expect("constant response headers are valid")
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::str::from_utf8;

    fn request(uri: &str, token: bool) -> Request<()> {
        let mut request = Request::builder().uri(uri);
        if token {
            request = request.header(AUTHORIZATION, format!("Bearer {}", "a".repeat(64)));
        }
        request.body(()).unwrap()
    }

    #[tokio::test]
    async fn only_authorized_exact_routes_and_bounded_pages() {
        use http_body_util::BodyExt;
        let api = MobileReview {
            token: [b'a'; 64],
            index: Review {
                title: "Test".into(),
                files: vec![File {
                    id: 0,
                    path: "Hello.java".into(),
                    kind: "added",
                }],
            },
            diffs: vec![MobileDiff::new(
                (0..101)
                    .map(|_| Row {
                        kind: "added",
                        base_line: None,
                        head_line: Some(1),
                        text: "line".into(),
                    })
                    .collect(),
            )],
        };
        assert_eq!(
            api.respond(&request("/v1/review", false)).status(),
            StatusCode::UNAUTHORIZED
        );
        assert_eq!(
            api.respond(&request("/v1/diff/../secret", true)).status(),
            StatusCode::NOT_FOUND
        );
        assert_eq!(
            api.respond(&request("/v1/diff/0?offset=-1", true)).status(),
            StatusCode::BAD_REQUEST
        );
        assert_eq!(
            api.respond(&request("/v1/diff/0?offset=102", true))
                .status(),
            StatusCode::BAD_REQUEST
        );
        let response = api.respond(&request("/v1/diff/0", true));
        assert_eq!(response.status(), StatusCode::OK);
        assert_eq!(response.headers()[CACHE_CONTROL], "no-store");
        let body = response.into_body().collect().await.unwrap().to_bytes();
        let body = from_utf8(&body).unwrap();
        assert!(body.contains(r#""next_offset":100"#));
        assert_eq!(body.matches(r#""kind":"added""#).count(), PAGE_ROWS);
        let response = api.respond(&request("/v1/diff/0?offset=100", true));
        let body = response.into_body().collect().await.unwrap().to_bytes();
        let body = from_utf8(&body).unwrap();
        assert!(body.contains(r#""next_offset":null"#));
        assert_eq!(body.matches(r#""kind":"added""#).count(), 1);
    }

    #[tokio::test]
    async fn expands_eleven_pinned_lines_and_does_not_treat_pagination_as_a_gap() {
        use http_body_util::BodyExt;
        let context = |base: usize, head: usize, text: &str| Row {
            kind: "context",
            base_line: Some(base),
            head_line: Some(head),
            text: text.to_owned(),
        };
        let add = |head: usize| Row {
            kind: "added",
            base_line: None,
            head_line: Some(head),
            text: "added".into(),
        };
        let rows = (1..=11)
            .map(|i| context(i, i, "early"))
            .chain([add(12), add(13)])
            .chain((12..=30).map(|i| {
                context(
                    i,
                    i + 2,
                    if i == 26 {
                        "static void handle("
                    } else {
                        "shared"
                    },
                )
            }))
            .chain([add(33)])
            .chain((31..=40).map(|i| context(i, i + 3, "tail")))
            .collect();
        let diff = MobileDiff::new(rows);
        assert_eq!(diff.gaps[1].1.len(), 11);
        let api = MobileReview {
            token: [b'a'; 64],
            index: Review {
                title: "fixture".into(),
                files: vec![
                    File {
                        id: 0,
                        path: "Example.java".into(),
                        kind: "modified",
                    },
                    File {
                        id: 1,
                        path: "Long.java".into(),
                        kind: "added",
                    },
                ],
            },
            diffs: vec![diff, MobileDiff::new((1..=101).map(add).collect())],
        };
        let encode = |uri: &str| api.respond(&request(uri, true));
        let body = encode("/v1/diff/1?offset=100")
            .into_body()
            .collect()
            .await
            .unwrap()
            .to_bytes();
        assert!(from_utf8(&body).unwrap().contains(r#""gaps":[]"#));
        assert_eq!(
            api.respond(&request("/v1/context/0/1", false)).status(),
            StatusCode::UNAUTHORIZED
        );
        assert_eq!(encode("/v1/context/0/999").status(), StatusCode::NOT_FOUND);
        assert_eq!(
            encode("/v1/context/0/1?offset=-1").status(),
            StatusCode::BAD_REQUEST
        );
        let body = encode("/v1/context/0/1")
            .into_body()
            .collect()
            .await
            .unwrap()
            .to_bytes();
        let body = from_utf8(&body).unwrap();
        assert_eq!(body.matches(r#""kind":"context""#).count(), 11);
        assert!(body.contains(r#""base_line":16,"head_line":18"#));
        assert!(body.contains(r#""base_line":26,"head_line":28,"text":"static void handle(""#));
    }

    #[test]
    fn rejects_invalid_credential_shape() {
        parse_token(&[b'a'; 64]).unwrap();
        assert!(
            parse_token(&[b'a'; 65])
                .unwrap_err()
                .to_string()
                .contains("64 hex characters")
        );
        assert!(
            parse_token(&[b'q'; 64])
                .unwrap_err()
                .to_string()
                .contains("64 hex characters")
        );
    }
}
