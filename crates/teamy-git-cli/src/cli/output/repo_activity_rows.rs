use super::CliOutput;
use super::CliOutputValue;
use super::FacetCliOutput;
use super::OutputFormat;
use chrono::DateTime;
use chrono::Local;
use chrono::SecondsFormat;
use chrono::Utc;
use std::env;
use std::io;
use std::io::Write;
use teamy_cancellation::CancellationScope;
use teamy_git_review::domain::CheckoutKind;
use teamy_git_review::operations::ReposActivityReport;

struct RepoActivityRows(FacetCliOutput<ReposActivityReport>);

impl CliOutput {
    pub(crate) fn repo_activity(value: ReposActivityReport) -> Self {
        Self(
            Some(Box::new(RepoActivityRows(FacetCliOutput { value }))),
            None,
        )
    }
}

fn write_csv_row(writer: &mut dyn Write, fields: &[&str]) -> io::Result<()> {
    for (index, field) in fields.iter().enumerate() {
        if index != 0 {
            writer.write_all(b",")?;
        }
        let guard = if field.trim_start().starts_with(['=', '+', '-', '@'])
            || field.starts_with(['\t', '\r', '\n'])
        {
            "'"
        } else {
            ""
        };
        write!(writer, "\"{guard}{}\"", field.replace('"', "\"\""))?;
    }
    writeln!(writer)
}

fn format_optional_rfc3339(timestamp: Option<DateTime<Utc>>) -> String {
    timestamp.map_or_else(String::new, |ts| {
        ts.to_rfc3339_opts(SecondsFormat::Secs, true)
    })
}

fn format_optional_usize(value: Option<usize>) -> String {
    value.map_or_else(String::new, |count| count.to_string())
}

fn ansi_enabled(output_is_terminal: bool) -> bool {
    env::var_os("NO_COLOR").is_none()
        && (output_is_terminal
            || env::var("CLICOLOR_FORCE").is_ok_and(|value| !value.is_empty() && value != "0"))
}

fn write_text(
    report: &ReposActivityReport,
    output_is_terminal: bool,
    writer: &mut dyn Write,
    cancellation: &CancellationScope,
) -> eyre::Result<()> {
    let color = ansi_enabled(output_is_terminal);
    let window_label = report
        .since
        .as_deref()
        .map_or_else(|| "all time".to_owned(), |since| format!("since {since}"));
    let mut filters = Vec::new();
    if report.dirty_only {
        filters.push("dirty only");
    }
    if report.unpushed_only {
        filters.push("unpushed only");
    }
    let filter_suffix = if filters.is_empty() {
        String::new()
    } else {
        format!(", {}", filters.join(", "))
    };
    let count_label = if report.repositories.len() < report.total_matching {
        format!(
            "showing {} of {} matching",
            report.repositories.len(),
            report.total_matching
        )
    } else {
        format!("{} matching", report.total_matching)
    };
    writeln!(
        writer,
        "Repos activity ({window_label}{filter_suffix}; {count_label}, {} inspected via {})",
        report.inspected_count, report.discovery_source
    )?;
    if report.repositories.is_empty() {
        writeln!(writer, "No repositories matched.")?;
        return Ok(());
    }
    for repo in &report.repositories {
        cancellation.bail_if_cancelled()?;
        let age = repo.format_relative_age(report.generated_at);
        let timestamp = repo.last_activity_at.map_or_else(
            || "—".to_owned(),
            |ts| {
                ts.with_timezone(&Local)
                    .format("%Y-%m-%d %H:%M")
                    .to_string()
            },
        );
        let worktree_badge = if repo.checkout_kind == CheckoutKind::LinkedWorktree {
            " [worktree]"
        } else {
            ""
        };
        let sync_text = repo.sync.summary_label();
        let dirty_text = repo.dirty.summary_label();
        let commits_text = match (
            repo.recent_commit_count,
            repo.latest_commit_subject.as_deref(),
        ) {
            (Some(count), Some(subject)) => format!("{count} · {subject}"),
            (Some(count), None) => format!("{count}"),
            (None, Some(subject)) => subject.to_owned(),
            (None, None) => "no commits".to_owned(),
        };
        let path_text = repo.path.display();
        if color {
            let sync_color = if repo.sync.is_unpushed() { "33" } else { "32" };
            let dirty_color = if repo.dirty.is_dirty { "33" } else { "90" };
            writeln!(
                writer,
                "\x1b[1m{}\x1b[0m{worktree_badge}  \x1b[36m{age}\x1b[0m \x1b[90m({timestamp})\x1b[0m  branch:\x1b[35m{}\x1b[0m  sync:\x1b[{sync_color}m{sync_text}\x1b[0m  status:\x1b[{dirty_color}m{dirty_text}\x1b[0m  commits:{commits_text}",
                repo.name, repo.branch
            )?;
            writeln!(writer, "  \x1b[90m{path_text}\x1b[0m")?;
        } else {
            writeln!(
                writer,
                "{}{worktree_badge}  {age} ({timestamp})  branch:{}  sync:{sync_text}  status:{dirty_text}  commits:{commits_text}",
                repo.name, repo.branch
            )?;
            writeln!(writer, "  {path_text}")?;
        }
    }
    Ok(())
}

fn write_csv(
    report: &ReposActivityReport,
    writer: &mut dyn Write,
    cancellation: &CancellationScope,
) -> eyre::Result<()> {
    writeln!(
        writer,
        "name,path,checkout_kind,branch,is_detached,head_short_sha,last_activity_at,latest_commit_at,dirty_modified_at,recent_commit_count,is_dirty,staged_count,unstaged_count,untracked_count,has_remote,has_upstream,upstream_branch,ahead,behind,latest_commit_subject"
    )?;
    for repo in &report.repositories {
        cancellation.bail_if_cancelled()?;
        let path_text = repo.path.display().to_string();
        let last_activity = format_optional_rfc3339(repo.last_activity_at);
        let latest_commit = format_optional_rfc3339(repo.latest_commit_at);
        let dirty_modified = format_optional_rfc3339(repo.dirty.dirty_modified_at);
        let recent_commits = format_optional_usize(repo.recent_commit_count);
        let staged = repo.dirty.staged_count.to_string();
        let unstaged = repo.dirty.unstaged_count.to_string();
        let untracked = repo.dirty.untracked_count.to_string();
        let ahead = repo.sync.ahead.to_string();
        let behind = repo.sync.behind.to_string();
        write_csv_row(
            writer,
            &[
                &repo.name,
                &path_text,
                repo.checkout_kind.as_str(),
                &repo.branch,
                if repo.is_detached { "true" } else { "false" },
                repo.head_short_sha.as_deref().unwrap_or_default(),
                &last_activity,
                &latest_commit,
                &dirty_modified,
                &recent_commits,
                if repo.dirty.is_dirty { "true" } else { "false" },
                &staged,
                &unstaged,
                &untracked,
                if repo.sync.has_remote {
                    "true"
                } else {
                    "false"
                },
                if repo.sync.has_upstream {
                    "true"
                } else {
                    "false"
                },
                repo.sync.upstream_branch.as_deref().unwrap_or_default(),
                &ahead,
                &behind,
                repo.latest_commit_subject.as_deref().unwrap_or_default(),
            ],
        )?;
    }
    Ok(())
}

impl CliOutputValue for RepoActivityRows {
    fn write_to(
        &self,
        format: OutputFormat,
        output_is_terminal: bool,
        writer: &mut dyn Write,
        cancellation: &CancellationScope,
    ) -> eyre::Result<()> {
        match format {
            OutputFormat::Json => {
                self.0
                    .write_to(format, output_is_terminal, writer, cancellation)?;
            }
            OutputFormat::Text => {
                write_text(&self.0.value, output_is_terminal, writer, cancellation)?;
            }
            OutputFormat::Csv => write_csv(&self.0.value, writer, cancellation)?,
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;
    use teamy_cancellation::CancellationToken;
    use teamy_git_review::domain::RepoDirtySummary;
    use teamy_git_review::domain::RepoSyncStatus;
    use teamy_git_review::operations::RepoActivityDiscoverySource;
    use teamy_git_review::operations::RepoActivityEntry;

    fn sample_report() -> ReposActivityReport {
        let now = DateTime::parse_from_rfc3339("2026-12-30T10:00:00Z")
            .unwrap()
            .with_timezone(&Utc);
        let earlier = DateTime::parse_from_rfc3339("2026-12-30T08:00:00Z")
            .unwrap()
            .with_timezone(&Utc);
        ReposActivityReport {
            generated_at: now,
            discovery_source: RepoActivityDiscoverySource::ExplicitRoots,
            since: Some("48h".to_owned()),
            cutoff_at: Some(earlier),
            dirty_only: false,
            unpushed_only: false,
            discovered_count: 1,
            inspected_count: 1,
            skipped_count: 0,
            total_matching: 1,
            repositories: vec![RepoActivityEntry {
                name: "demo-repo".to_owned(),
                path: PathBuf::from(r"C:\Repos\demo-repo"),
                checkout_kind: CheckoutKind::Main,
                branch: "main".to_owned(),
                is_detached: false,
                head_short_sha: Some("1a2b3c4".to_owned()),
                latest_commit_at: Some(earlier),
                latest_commit_subject: Some("Add activity view".to_owned()),
                recent_commit_count: Some(2),
                sync: RepoSyncStatus {
                    has_remote: true,
                    has_upstream: true,
                    upstream_branch: Some("origin/main".to_owned()),
                    ahead: 1,
                    behind: 0,
                },
                dirty: RepoDirtySummary {
                    staged_count: 1,
                    unstaged_count: 2,
                    untracked_count: 0,
                    is_dirty: true,
                    dirty_modified_at: Some(now),
                },
                last_activity_at: Some(now),
            }],
        }
    }

    #[test]
    fn renders_text_json_and_csv_formats() {
        let report = sample_report();
        CancellationToken::new()
            .with_scope(|cancel| {
                let mut text_buf = Vec::new();
                CliOutput::repo_activity(report.clone()).emit_to(
                    &mut text_buf,
                    Some(OutputFormat::Text),
                    false,
                    &cancel,
                )?;
                let text = String::from_utf8(text_buf)?;
                assert!(text.contains("demo-repo"), "{text}");
                assert!(text.contains("branch:main"), "{text}");
                assert!(text.contains("sync:↑1 ahead"), "{text}");
                assert!(text.contains("status:1 staged, 2 unstaged"), "{text}");
                assert!(text.contains("commits:2 · Add activity view"), "{text}");
                assert!(text.contains(r"C:\Repos\demo-repo"), "{text}");

                let mut json_buf = Vec::new();
                CliOutput::repo_activity(report.clone()).emit_to(
                    &mut json_buf,
                    Some(OutputFormat::Json),
                    false,
                    &cancel,
                )?;
                let decoded: ReposActivityReport = facet_json::from_slice(&json_buf)?;
                assert_eq!(decoded, report);

                let mut csv_buf = Vec::new();
                CliOutput::repo_activity(report).emit_to(
                    &mut csv_buf,
                    Some(OutputFormat::Csv),
                    false,
                    &cancel,
                )?;
                let csv = String::from_utf8(csv_buf)?;
                assert!(csv.starts_with("name,path,checkout_kind,branch,"));
                assert!(csv.contains("\"demo-repo\""), "{csv}");
                assert!(csv.contains("\"Add activity view\""), "{csv}");
                eyre::Ok(())
            })
            .unwrap();
    }
}
