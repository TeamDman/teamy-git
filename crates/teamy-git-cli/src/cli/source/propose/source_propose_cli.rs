use crate::CliHost;
use crate::cli::output::CliOutput;
use crate::operations::CloneLocationProposal;
use arbitrary::Arbitrary;
use facet::Facet;
use figue as args;

/// Propose a clone destination without creating files or contacting the remote.
#[derive(Arbitrary, Debug, Facet, PartialEq)]
#[facet(rename_all = "kebab-case")]
pub struct SourceProposeArgs {
    /// HTTPS, `ssh://git@host/path` or `git@host:path` repository URL.
    #[facet(args::named)]
    pub repo_url: String,
    /// Absolute destination root.
    #[facet(args::named)]
    pub clone_root: String,
}

impl SourceProposeArgs {
    /// # Errors
    /// Returns validation and operation errors.
    pub fn invoke(self, host: &CliHost) -> eyre::Result<CliOutput> {
        Ok(CliOutput::facet(CloneLocationProposal::propose(
            &self.repo_url,
            &self.clone_root,
            host.version,
            host.revision,
        )?))
    }
}
