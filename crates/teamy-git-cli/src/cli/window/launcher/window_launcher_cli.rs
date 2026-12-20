use crate::cli::output::CliOutput;
use crate::cli::review::TagMatchingArgs;
use crate::domain::LauncherMode;
use crate::domain::LauncherPicker;
use crate::domain::WindowId;
use crate::paths::AppHome;
use crate::window_ipc::LauncherOptions;
use crate::window_ipc::WindowIpcClient;
use arbitrary::Arbitrary;
use facet::Facet;
use figue as args;

/// Return to Sessions in this window, keeping the saved review.
#[derive(Arbitrary, Debug, Facet, PartialEq)]
#[facet(rename_all = "kebab-case")]
#[expect(
    clippy::struct_excessive_bools,
    reason = "Independent CLI switches can update several fields in one launcher request."
)]
pub struct WindowLauncherArgs {
    /// Live window ID from window list.
    #[facet(args::named)]
    pub window: String,
    /// Select commits, folders, jars or github without starting a review.
    #[facet(args::named)]
    pub mode: Option<LauncherMode>,
    /// Set the session ID in More options.
    #[facet(args::named)]
    pub session: Option<String>,
    /// Optional pull request number for a commit comparison.
    #[facet(args::named)]
    pub pr: Option<u64>,
    /// Optional merge base for a commit comparison.
    #[facet(args::named)]
    pub merge_base: Option<String>,
    /// Public pull request link or repository name in GitHub mode.
    #[facet(args::named)]
    pub url: Option<String>,
    /// Fill in the repository path for a commit review.
    #[facet(args::named)]
    pub repo: Option<String>,
    /// Fill in the base revision, folder or JAR.
    #[facet(args::named)]
    pub base: Option<String>,
    /// Fill in the head revision, folder or JAR.
    #[facet(args::named)]
    pub head: Option<String>,
    /// Swap base and head after filling in commits, two folders or two JARs.
    #[facet(args::named, default)]
    pub swap: bool,
    /// In folder mode read --base as a Git repository at this commit, branch or tag.
    #[facet(args::named)]
    pub base_commit: Option<String>,
    #[facet(flatten, default)]
    pub tags: TagMatchingArgs,
    /// Clear a Git revision or tag match and return to comparing two folders.
    #[facet(args::named, default)]
    pub clear_base_commit: bool,
    /// Choose a name or src path from review pairs. Repeat for a batch.
    #[facet(args::named, default)]
    pub pair: Vec<String>,
    /// Select all shared src folders for a batch.
    #[facet(args::named, default)]
    pub all_sources: bool,
    /// Select every matching target in JAR mode. Use a * folder in each path or two builds of one target.
    #[facet(args::named, default)]
    pub all_jars: bool,
    /// Clear the selected pairs, keeping any tag prefixes.
    #[facet(args::named, default)]
    pub clear_pair: bool,
    /// Open a repository, workspace, indexed projects, pulls, pairs, revision, JAR or folder picker.
    #[facet(args::named)]
    pub picker: Option<LauncherPicker>,
    /// Filter choices in the selected picker.
    #[facet(args::named)]
    pub query: Option<String>,
}

impl WindowLauncherArgs {
    /// # Errors
    /// Returns validation and operation errors.
    pub async fn invoke(self) -> eyre::Result<CliOutput> {
        let client = WindowIpcClient::new(AppHome::resolve()?);
        let id = WindowId::parse(self.window)?;

        let (pair, batch) = if self.pair.len() == 1 {
            (self.pair.into_iter().next(), Vec::new())
        } else {
            (None, self.pair)
        };
        let options = LauncherOptions {
            mode: self.mode,
            url: self.url,
            pr: self.pr,
            merge_base: self.merge_base,
            session: self.session,
            repo: self.repo,
            base: self.base,
            head: self.head,
            swap: self.swap,
            base_commit: self.base_commit,
            base_prefix: self.tags.base_prefix,
            tag_prefix: self.tags.tag_prefix,
            folder_prefix: self.tags.folder_prefix,
            clear_base_commit: self.clear_base_commit,
            pair,
            batch,
            all_sources: self.all_sources,
            all_jars: self.all_jars,
            clear_pair: self.clear_pair,
            picker: self.picker,
            query: self.query,
        };
        Ok(CliOutput::facet(
            client.configure_launcher(&id, options).await?,
        ))
    }
}
