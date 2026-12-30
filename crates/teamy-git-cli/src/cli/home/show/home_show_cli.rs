use super::home_show_report::HomeShowReport;
use crate::cli::output::CliOutput;
use crate::paths::APP_HOME;
use arbitrary::Arbitrary;
use eyre::Result;
use facet::Facet;

/// Show the home path.
#[derive(Facet, Arbitrary, Debug, PartialEq)]
pub struct HomeShowArgs;

impl HomeShowArgs {
    /// # Errors
    ///
    /// This function does not return any errors.
    pub fn invoke(self) -> Result<CliOutput> {
        Ok(CliOutput::facet(HomeShowReport {
            path: APP_HOME.display().to_string(),
        }))
    }
}
