use crate::domain::Revision;
use crate::domain::SessionId;
use crate::operations::DraftExportReport;
use eyre::WrapErr;
use facet::Facet;
use std::fs;
use std::fs::OpenOptions;
use std::io::Write;

/// Receipt emitted by `teamy-git draft export --out <PATH>` when Markdown is written to disk.
#[derive(Debug, Clone, PartialEq, Eq, Facet)]
pub struct DraftExportReceipt {
    /// Saved session ID whose drafts were exported.
    pub session_id: SessionId,
    /// Session revision observed during export.
    pub session_revision: Revision,
    /// Destination file path written on disk.
    pub output_path: String,
    /// Number of UTF-8 bytes written.
    pub byte_len: usize,
    /// Number of fresh drafts exported.
    pub exported_count: usize,
    /// Number of stale drafts included or skipped.
    pub stale_count: usize,
}

impl DraftExportReceipt {
    /// Write exported Markdown to a new file and return its receipt.
    ///
    /// # Errors
    /// Fails if the destination already exists or cannot be created, written, or synced.
    pub fn write(output_path: String, report: DraftExportReport) -> eyre::Result<Self> {
        let mut options = OpenOptions::new();
        options.write(true).create_new(true);
        #[cfg(unix)]
        {
            use std::os::unix::fs::OpenOptionsExt;
            options.mode(0o600);
        }
        let mut file = options.open(&output_path).wrap_err_with(|| {
            format!("Cannot create {output_path}. Choose a new file in an existing folder.")
        })?;
        if let Err(e) = file
            .write_all(report.markdown.as_bytes())
            .and_then(|()| file.sync_all())
        {
            drop(file);
            let _ = fs::remove_file(&output_path);
            return Err(e).wrap_err_with(|| format!("Could not export to {output_path}"));
        }
        Ok(Self {
            session_id: report.session_id,
            session_revision: report.session_revision,
            output_path,
            byte_len: report.markdown.len(),
            exported_count: report.exported_count,
            stale_count: report.stale_count,
        })
    }
}
