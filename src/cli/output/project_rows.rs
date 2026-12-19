use super::CliOutput;
use super::CliOutputValue;
use super::FacetCliOutput;
use super::OutputFormat;
use std::env;
use std::io::Write;
use teamy_cancellation::CancellationScope;
use teamy_git_projects::CatalogueEntry;
use teamy_git_projects::DiscoveredProject;
use teamy_git_projects::MarkerKind;

struct ProjectRows {
    values: FacetCliOutput<Vec<DiscoveredProject>>,
    git: Vec<bool>,
}

impl CliOutput {
    pub(crate) fn projects(entries: Vec<CatalogueEntry>) -> Self {
        let (value, git) = entries
            .into_iter()
            .map(|e| {
                let is_repo = e
                    .markers
                    .iter()
                    .any(|m| m.kind != MarkerKind::CargoManifest);
                (e.project, is_repo)
            })
            .unzip();
        Self(
            Some(Box::new(ProjectRows {
                values: FacetCliOutput { value },
                git,
            })),
            None,
        )
    }
}

impl CliOutputValue for ProjectRows {
    fn write_to(
        &self,
        format: OutputFormat,
        output_is_terminal: bool,
        writer: &mut dyn Write,
        cancellation: &CancellationScope,
    ) -> eyre::Result<()> {
        if format != OutputFormat::Text {
            return self
                .values
                .write_to(format, output_is_terminal, writer, cancellation);
        }
        let color = env::var_os("NO_COLOR").is_none()
            && (output_is_terminal
                || env::var("CLICOLOR_FORCE").is_ok_and(|v| !v.is_empty() && v != "0"));
        for (project, is_repo) in self.values.value.iter().zip(&self.git) {
            let path = &project.path_on_disk;
            if color {
                let ink = if *is_repo { "36" } else { "38;5;208" };
                writeln!(writer, "\x1b[{ink}m{path}\x1b[0m")?;
            } else {
                writeln!(writer, "{path}")?;
            }
        }
        Ok(())
    }
}
