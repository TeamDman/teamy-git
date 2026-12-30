use crate::cli::output::CliOutput;
use crate::paths::AppHome;
use arbitrary::Arbitrary;
use facet::Facet;
use figue as args;
use teamy_git_review::content_zoom::ContentZoom;
use teamy_git_review::content_zoom::ZoomChange;

/// Set the content font size to 8–40 logical points.
#[derive(Arbitrary, Debug, Facet, PartialEq)]
#[facet(rename_all = "kebab-case")]
pub struct ZoomSetArgs {
    /// Logical points, clamped to the supported range.
    #[facet(args::named)]
    pub size: u8,
}

impl ZoomSetArgs {
    /// # Errors
    /// Returns validation and operation errors.
    pub fn invoke(self) -> eyre::Result<CliOutput> {
        Ok(CliOutput::facet(ContentZoom::apply(
            &AppHome::resolve()?,
            ZoomChange::Set(self.size),
        )?)
        .prefer_json())
    }
}
