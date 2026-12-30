use super::CliOutput;
use super::CliOutputValue;
use super::FacetCliOutput;
use super::OutputFormat;
use std::io;
use std::io::Write;
use teamy_cancellation::CancellationScope;
use teamy_git_github::stars::RefreshReceipt;
use teamy_git_github::stars::StarList;

struct StarRows(FacetCliOutput<StarList>);
struct StarRefresh(FacetCliOutput<RefreshReceipt>);

impl CliOutput {
    pub(crate) fn stars(value: StarList) -> Self {
        Self(Some(Box::new(StarRows(FacetCliOutput { value }))), None)
    }

    pub(crate) fn star_refresh(value: RefreshReceipt) -> Self {
        Self(Some(Box::new(StarRefresh(FacetCliOutput { value }))), None)
    }
}

// Quote every data field, including embedded commas, CR/LF and double quotes.
// Prefix spreadsheet formulas in public metadata. JSON retains the source text.
fn csv(writer: &mut dyn Write, fields: &[&str]) -> io::Result<()> {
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

fn optional<T: ToString>(value: Option<T>) -> String {
    value.map_or_else(String::new, |v| v.to_string())
}

impl CliOutputValue for StarRows {
    fn write_to(
        &self,
        format: OutputFormat,
        output_is_terminal: bool,
        writer: &mut dyn Write,
        cancellation: &CancellationScope,
    ) -> eyre::Result<()> {
        let list = &self.0.value;
        let receipt = &list.refresh;
        match format {
            OutputFormat::Json => {
                self.0
                    .write_to(format, output_is_terminal, writer, cancellation)?;
            }
            OutputFormat::Text => {
                writeln!(
                    writer,
                    "{}   {} stars   {} refresh at {}",
                    receipt.user,
                    list.records.len(),
                    receipt.status.as_str(),
                    receipt.finished_at
                )?;
                if let Some(since) = receipt.since {
                    writeln!(
                        writer,
                        "Partial since {since}. Unobserved entries may be stale."
                    )?;
                }
                if let Some(since) = list.filtered_since {
                    writeln!(writer, "Showing stars since {since}")?;
                }
                for row in &list.records {
                    cancellation.bail_if_cancelled()?;
                    writeln!(writer, "{}  {}  {}", row.starred_at, row.full_name, row.url)?;
                }
            }
            OutputFormat::Csv => {
                writeln!(
                    writer,
                    "user,id,full_name,url,starred_at,observed_at,description,language,topics,coverage,refresh_since,last_complete_at"
                )?;
                for row in &list.records {
                    cancellation.bail_if_cancelled()?;
                    let topics =
                        facet_json::to_string(&row.topics).map_err(|e| eyre::eyre!("{e}"))?;
                    csv(
                        writer,
                        &[
                            receipt.user.as_str(),
                            &row.id.to_string(),
                            &row.full_name,
                            &row.url,
                            &row.starred_at.to_string(),
                            &row.observed_at.to_string(),
                            row.description.as_deref().unwrap_or_default(),
                            row.language.as_deref().unwrap_or_default(),
                            &topics,
                            receipt.status.as_str(),
                            &optional(receipt.since),
                            &optional(receipt.last_complete_at),
                        ],
                    )?;
                }
            }
        }
        Ok(())
    }
}

impl CliOutputValue for StarRefresh {
    fn write_to(
        &self,
        format: OutputFormat,
        output_is_terminal: bool,
        writer: &mut dyn Write,
        cancellation: &CancellationScope,
    ) -> eyre::Result<()> {
        let r = &self.0.value;
        match format {
            OutputFormat::Json => {
                self.0
                    .write_to(format, output_is_terminal, writer, cancellation)?;
            }
            OutputFormat::Text => {
                writeln!(
                    writer,
                    "{}   {}   {} observed   {} stored   {} removed   {} pages   {} requests",
                    r.user,
                    r.status.as_str(),
                    r.observed,
                    r.stored,
                    r.removed,
                    r.pages,
                    r.requests
                )?;
                if r.resumed_pages > 0 {
                    writeln!(
                        writer,
                        "Verified {} of {} checkpoint pages in this attempt",
                        r.rechecked_pages, r.resumed_pages
                    )?;
                }
                if let Some(required) = r.required_requests
                    && r.requests < required
                {
                    writeln!(writer, "This command needs {required} requests in total")?;
                }
                if let Some(remaining) = r.rate_remaining {
                    writeln!(
                        writer,
                        "GitHub last reported {remaining} requests remaining"
                    )?;
                }
                if let Some(deadline) = r.resume_until {
                    writeln!(writer, "Finish --resume by {deadline}")?;
                }
                if let Some(since) = r.since {
                    writeln!(writer, "Inclusive cutoff {since}")?;
                }
                if let Some(reason) = &r.error {
                    writeln!(writer, "{reason}")?;
                }
                if let Some(seconds) = r.retry_after_seconds {
                    writeln!(writer, "Retry after {seconds}s")?;
                }
                if let Some(epoch) = r.rate_reset_unix {
                    writeln!(writer, "Rate limit reset at Unix time {epoch}")?;
                }
            }
            OutputFormat::Csv => {
                writeln!(
                    writer,
                    "host,user,status,started_at,finished_at,since,pages,requests,rechecked_pages,duplicates,observed,stored,removed,newest_starred_at,last_complete_at,http_status,rate_remaining,rate_reset_unix,retry_after_seconds,error,rate_limit,required_requests,resumed_pages,resume_until"
                )?;
                csv(
                    writer,
                    &[
                        &r.host,
                        r.user.as_str(),
                        r.status.as_str(),
                        &r.started_at.to_string(),
                        &r.finished_at.to_string(),
                        &optional(r.since),
                        &r.pages.to_string(),
                        &r.requests.to_string(),
                        &r.rechecked_pages.to_string(),
                        &r.duplicates.to_string(),
                        &r.observed.to_string(),
                        &r.stored.to_string(),
                        &r.removed.to_string(),
                        &optional(r.newest_starred_at),
                        &optional(r.last_complete_at),
                        &optional(r.http_status),
                        &optional(r.rate_remaining),
                        &optional(r.rate_reset_unix),
                        &optional(r.retry_after_seconds),
                        r.error.as_deref().unwrap_or_default(),
                        &optional(r.rate_limit),
                        &optional(r.required_requests),
                        &r.resumed_pages.to_string(),
                        &optional(r.resume_until),
                    ],
                )?;
            }
        }
        Ok(())
    }

    fn command_result(&self) -> eyre::Result<()> {
        let r = &self.0.value;
        if !r.status.committed() {
            eyre::bail!(
                "Stars refresh for {} did not commit. {}",
                r.user,
                r.error.as_deref().unwrap_or_default()
            );
        }
        Ok(())
    }
}
