use crate::cli::output::CliOutput;
use crate::paths::AppHome;
use arbitrary::Arbitrary;
use facet::Facet;
use teamy_git_review::content_zoom::ContentZoom;

/// Read the current content font size in logical points.
#[derive(Arbitrary, Debug, Facet, PartialEq)]
#[facet(rename_all = "kebab-case")]
pub struct ZoomGetArgs;

impl ZoomGetArgs {
    /// # Errors
    /// Returns validation and operation errors.
    pub fn invoke(self) -> eyre::Result<CliOutput> {
        Ok(CliOutput::facet(ContentZoom::load(&AppHome::resolve()?)?).prefer_json())
    }
}
