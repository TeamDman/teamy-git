use crate::domain::Revision;
use crate::domain::SessionId;
use crate::operations::DraftExportReport;
use eyre::WrapErr;
use facet::Facet;
use std::fs;
use std::fs::OpenOptions;
use std::io::Write;

#[derive(Debug, Facet)]
pub(super) struct DraftExportReceipt {
    session_id: SessionId,
    session_revision: Revision,
    output_path: String,
    byte_len: usize,
    exported_count: usize,
    stale_count: usize,
}

impl DraftExportReceipt {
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
