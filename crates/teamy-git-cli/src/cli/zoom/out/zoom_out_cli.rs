use crate::cli::output::CliOutput;
use crate::paths::AppHome;
use arbitrary::Arbitrary;
use facet::Facet;
use teamy_git_review::content_zoom::ContentZoom;
use teamy_git_review::content_zoom::ZoomChange;

/// Decrease the content font size by one point.
#[derive(Arbitrary, Debug, Facet, PartialEq)]
#[facet(rename_all = "kebab-case")]
pub struct ZoomOutArgs;

impl ZoomOutArgs {
    /// # Errors
    /// Returns validation and operation errors.
    pub fn invoke(self) -> eyre::Result<CliOutput> {
        Ok(CliOutput::facet(ContentZoom::apply(
            &AppHome::resolve()?,
            ZoomChange::Step(-1),
        )?)
        .prefer_json())
    }
}
