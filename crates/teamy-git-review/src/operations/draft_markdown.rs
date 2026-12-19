use super::DraftExportRequest;
use super::DraftSummary;
use crate::domain::DiffSide;
use crate::domain::DraftStaleness;
use crate::domain::RepoRelativePath;
use crate::domain::ReviewAnchor;
use crate::store::StoredSession;
use percent_encoding::AsciiSet;
use percent_encoding::NON_ALPHANUMERIC;
use percent_encoding::utf8_percent_encode;
use teamy_git_github::GithubRepository;

#[derive(Debug)]
pub(super) struct DraftMarkdown;

impl DraftMarkdown {
    const PATH: &'static AsciiSet = &NON_ALPHANUMERIC
        .remove(b'/')
        .remove(b'.')
        .remove(b'-')
        .remove(b'_')
        .remove(b'~');

    fn clean(value: &str) -> String {
        value
            .replace("\r\n", "\n")
            .chars()
            .map(|c| match c {
                '\n' | '\t' => c,
                _ if c.is_control() => '�',
                _ => c,
            })
            .collect()
    }

    fn ticks(text: &str, min: usize) -> String {
        let longest = text.split(|c| c != '`').map(str::len).max().unwrap_or(0);
        "`".repeat(min.max(longest + 1))
    }

    fn path_code(path: &RepoRelativePath) -> String {
        let name = Self::clean(path.as_str());
        let fence = Self::ticks(&name, 1);
        if name.starts_with(['`', ' ']) || name.ends_with(['`', ' ']) {
            format!("{fence} {name} {fence}")
        } else {
            format!("{fence}{name}{fence}")
        }
    }

    fn quote(text: &str) -> String {
        let text = Self::clean(text);
        let fence = Self::ticks(&text, 3);
        let end = if text.ends_with('\n') { "" } else { "\n" };
        format!("{fence}text\n{text}{end}{fence}")
    }

    fn location(
        anchor: &ReviewAnchor,
        summary: &DraftSummary,
        repo: Option<&GithubRepository>,
    ) -> String {
        let (path, commit) = match anchor.side {
            DiffSide::Base => (
                anchor.old_path.as_ref().unwrap_or(&anchor.path),
                &anchor.comparison.merge_base,
            ),
            DiffSide::Head => (&anchor.path, &anchor.comparison.head),
        };
        let file = Self::path_code(path);
        let side = match anchor.side {
            DiffSide::Base => "Base",
            DiffSide::Head => "Head",
        };
        let Some(lines) = summary.lines else {
            let bytes = anchor.byte_range;
            let reason = match summary.staleness {
                DraftStaleness::StaleComparisonChanged => "Earlier comparison",
                DraftStaleness::StaleFileMissing => "File missing",
                DraftStaleness::StaleBlobChanged => "File changed",
                DraftStaleness::StaleRangeInvalid | DraftStaleness::Fresh => "Unverified selection",
            };
            return format!(
                "{file} · {reason} · {side} `{}` · bytes {}..{}",
                commit.short(),
                bytes.start,
                bytes.end
            );
        };
        let start = lines.start_line;
        let end = lines.end_line;
        let (label, fragment) = if start == end {
            (format!("{side} L{start}"), format!("L{start}"))
        } else {
            (format!("{side} L{start}–{end}"), format!("L{start}-L{end}"))
        };
        if let Some(repo) = repo {
            let url = repo.url();
            let encoded = utf8_percent_encode(path.as_str(), Self::PATH);
            format!("{file} · [{label}]({url}/blob/{commit}/{encoded}#{fragment})")
        } else {
            format!("{file} · {label}")
        }
    }

    pub fn render(
        session: &StoredSession,
        summaries: &[DraftSummary],
        options: &DraftExportRequest,
    ) -> String {
        let repo = session
            .source
            .remote_url
            .as_deref()
            .and_then(|url| GithubRepository::parse(url).ok());
        let heading = match (&repo, session.source.pr_number) {
            (Some(name), Some(number)) => format!(
                "# Review of [{name} #{number}]({}/pull/{number})",
                name.url()
            ),
            (Some(name), None) => format!("# Review of {name}"),
            (None, Some(number)) => format!("# Review of pull request #{number}"),
            (None, None) if session.source.jars.is_some() => "# JAR review".into(),
            (None, None) if session.source.folders.is_some() => "# Folder review".into(),
            (None, None) => "# Review notes".into(),
        };
        let pins = &session.comparison;
        let mut sections = vec![
            heading,
            format!(
                "Base `{}` → Head `{}`",
                pins.merge_base.short(),
                pins.head.short()
            ),
        ];
        let mut comments: Vec<_> = session.drafts.iter().zip(summaries).collect();
        // Keep original order for ties and group unverified notes at the end.
        comments.sort_by_key(|(d, s)| {
            (
                s.staleness != DraftStaleness::Fresh,
                &d.anchor.path,
                s.lines.map(|lines| lines.start_line),
                s.side == DiffSide::Head,
                s.byte_range.start,
            )
        });
        let mut earlier = false;
        for (i, (draft, summary)) in comments.iter().enumerate() {
            if !earlier && summary.staleness != DraftStaleness::Fresh {
                if !options.include_stale {
                    let skipped = comments.len() - i;
                    let notice = if skipped == 1 {
                        "1 stale comment omitted.".into()
                    } else {
                        format!("{skipped} stale comments omitted.")
                    };
                    sections.push(format!("_{notice}_"));
                    break;
                }
                sections.push("## Earlier or unverified comments".into());
                earlier = true;
            }
            let label = Self::location(&draft.anchor, summary, repo.as_ref());
            sections.push(format!("### {}. {label}", i + 1));
            if options.include_quotes {
                sections.push(Self::quote(&draft.anchor.rendered_quote));
            }
            sections.push(Self::clean(draft.body.trim_end_matches(['\n', '\r'])));
        }
        if comments.is_empty() {
            sections.push("No saved comments.".into());
        }
        sections.join("\n\n") + "\n"
    }
}

#[test]
fn quotes_and_paths_cannot_close_their_own_markdown_delimiters() {
    let path = RepoRelativePath::parse("`tab (1).rs").unwrap();
    assert_eq!(DraftMarkdown::path_code(&path), "`` `tab (1).rs ``");
    assert_eq!(
        DraftMarkdown::quote("first\r\n```\nnext\u{1b}[0m"),
        "````text\nfirst\n```\nnext�[0m\n````"
    );
}
