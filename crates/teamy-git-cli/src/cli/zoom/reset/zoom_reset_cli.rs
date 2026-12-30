use crate::cli::output::CliOutput;
use crate::paths::AppHome;
use arbitrary::Arbitrary;
use facet::Facet;
use teamy_git_review::content_zoom::ContentZoom;
use teamy_git_review::content_zoom::ZoomChange;

/// Restore the built-in content font size.
#[derive(Arbitrary, Debug, Facet, PartialEq)]
#[facet(rename_all = "kebab-case")]
pub struct ZoomResetArgs;

impl ZoomResetArgs {
    /// # Errors
    /// Returns validation and operation errors.
    pub fn invoke(self) -> eyre::Result<CliOutput> {
        Ok(
            CliOutput::facet(ContentZoom::apply(&AppHome::resolve()?, ZoomChange::Reset)?)
                .prefer_json(),
        )
    }
}
