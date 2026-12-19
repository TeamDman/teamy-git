use crate::cli::files::FileFilterArgs;
use crate::cli::output::CliOutput;
use crate::domain::EolMode;
use crate::domain::RepoRelativePath;
use crate::domain::SessionId;
use crate::operations::CheckFocus;
use crate::operations::FilesChecksOperation;
use crate::paths::AppHome;
use crate::store::SessionStore;
use arbitrary::Arbitrary;
use facet::Facet;
use figue as args;
use teamy_git_checks::ReviewTopic;

/// List line-specific review questions in the pinned comparison.
#[derive(Arbitrary, Debug, Facet, PartialEq)]
#[facet(rename_all = "kebab-case")]
pub struct FilesChecksArgs {
    /// Saved session ID.
    #[facet(args::named)]
    pub session: String,
    /// Check exactly this changed file.
    #[facet(args::named)]
    pub path: Option<String>,
    #[facet(flatten, default)]
    pub filter: FileFilterArgs,
    /// Compare exact endings (default) or align CRLF with LF (ignore-crlf).
    #[facet(args::named)]
    pub eol: Option<EolMode>,
    /// Also flag throw statements in entirely new files.
    #[facet(args::named, default)]
    pub include_new_throws: bool,
    /// Show just this topic. Original check numbers are preserved.
    #[facet(args::named)]
    pub topic: Option<ReviewTopic>,
    /// Use the local model to suggest a topic for this text. No source is sent.
    #[facet(args::named)]
    pub focus: Option<String>,
}

impl FilesChecksArgs {
    /// # Errors
    /// Returns validation and operation errors.
    pub async fn invoke(self) -> eyre::Result<CliOutput> {
        eyre::ensure!(
            self.topic.is_none() || self.focus.is_none(),
            "Choose either --topic or --focus."
        );
        let filter = self.filter.into();
        let store = SessionStore::new(AppHome::resolve()?);
        let mut report = FilesChecksOperation::aligned(
            &store,
            SessionId::parse(self.session)?,
            filter,
            self.path.map(RepoRelativePath::parse).transpose()?,
            self.include_new_throws,
            self.eol.unwrap_or_default(),
        )?;
        if let Some(topic) = self.topic {
            report.checks.retain(|check| check.topic == topic);
        }
        if let Some(focus) = self.focus {
            report.focus = Some(CheckFocus::suggest(&focus).await?);
        }
        Ok(CliOutput::facet(report))
    }
}
