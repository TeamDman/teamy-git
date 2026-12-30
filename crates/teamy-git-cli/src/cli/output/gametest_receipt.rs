use super::CliOutput;
use super::CliOutputValue;
use super::FacetCliOutput;
use super::OutputFormat;
use std::io;
use std::io::Write;
use teamy_cancellation::CancellationScope;
use teamy_git_review::test_run::TestOutcome;
use teamy_git_review::test_run::TestReceipt;

struct GametestReceiptOutput(FacetCliOutput<TestReceipt>);

impl CliOutput {
    pub(crate) fn gametest_receipt(value: TestReceipt) -> Self {
        Self(
            Some(Box::new(GametestReceiptOutput(FacetCliOutput { value }))),
            None,
        )
    }
}

fn csv_row(writer: &mut dyn Write, fields: &[&str]) -> io::Result<()> {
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

impl CliOutputValue for GametestReceiptOutput {
    fn write_to(
        &self,
        format: OutputFormat,
        output_is_terminal: bool,
        writer: &mut dyn Write,
        cancellation: &CancellationScope,
    ) -> eyre::Result<()> {
        let receipt = &self.0.value;
        match format {
            OutputFormat::Json => {
                self.0
                    .write_to(format, output_is_terminal, writer, cancellation)?;
            }
            OutputFormat::Text => {
                let exit = receipt
                    .exit_code
                    .map_or_else(|| "none".to_owned(), |code| code.to_string());
                writeln!(
                    writer,
                    "{} · {} · exit {} · {}ms · {} · filter {}",
                    receipt.status.label(),
                    receipt.mode.label(),
                    exit,
                    receipt.duration_ms,
                    receipt.projection,
                    receipt.filter
                )?;
                if receipt.working_tree_differs {
                    writeln!(
                        writer,
                        "Warning: Working tree differs from reviewed blob — ran against current working tree"
                    )?;
                }
                writeln!(writer, "Command: {}", receipt.invocation.display_command())?;
                if !receipt.output.is_empty() {
                    writeln!(writer)?;
                    for line in &receipt.output {
                        writeln!(writer, "{}", line.text)?;
                    }
                }
            }
            OutputFormat::Csv => {
                writeln!(
                    writer,
                    "status,exit_code,duration_ms,mode,projection,filter,working_tree_differs,repo_root,command"
                )?;
                let exit = receipt
                    .exit_code
                    .map_or_else(String::new, |code| code.to_string());
                let duration = receipt.duration_ms.to_string();
                let differs = receipt.working_tree_differs.to_string();
                let command = receipt.invocation.display_command();
                csv_row(
                    writer,
                    &[
                        receipt.status.label(),
                        &exit,
                        &duration,
                        receipt.mode.subcommand(),
                        &receipt.projection,
                        &receipt.filter,
                        &differs,
                        &receipt.repo_root,
                        &command,
                    ],
                )?;
            }
        }
        Ok(())
    }

    fn command_result(&self) -> eyre::Result<()> {
        let receipt = &self.0.value;
        match receipt.status {
            TestOutcome::Passed => Ok(()),
            TestOutcome::Failed => {
                let exit = receipt.exit_code.map_or_else(
                    || "unknown exit code".to_owned(),
                    |c| format!("exit code {c}"),
                );
                eyre::bail!("GameTest failed ({exit}) for filter {}", receipt.filter);
            }
            TestOutcome::Cancelled => {
                eyre::bail!("GameTest cancelled for filter {}", receipt.filter);
            }
        }
    }
}
