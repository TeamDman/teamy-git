use super::CliOutput;
use super::CliOutputValue;
use super::FacetCliOutput;
use super::OutputFormat;
use crate::operations::DraftExportReport;
use std::io::Write;
use teamy_cancellation::CancellationScope;

struct DraftMarkdown(FacetCliOutput<DraftExportReport>);

impl CliOutput {
    pub(crate) fn draft_export(value: DraftExportReport) -> Self {
        Self(
            Some(Box::new(DraftMarkdown(FacetCliOutput { value }))),
            None,
        )
    }
}

impl CliOutputValue for DraftMarkdown {
    fn write_to(
        &self,
        format: OutputFormat,
        output_is_terminal: bool,
        writer: &mut dyn Write,
        cancellation: &CancellationScope,
    ) -> eyre::Result<()> {
        if format == OutputFormat::Text {
            writer.write_all(self.0.value.markdown.as_bytes())?;
            return Ok(());
        }
        self.0
            .write_to(format, output_is_terminal, writer, cancellation)
    }
}
