use crate::cli::output::CliOutput;
use arbitrary::Arbitrary;
use eyre::ensure;
use facet::Facet;
use figue as args;
use std::path::PathBuf;
use teamy_cancellation::CancellationScope;
use teamy_git_review::domain::ActivityWindow;
use teamy_git_review::operations::ReposActivityOperation;
use teamy_git_review::operations::ReposActivityRequest;

/// Inspect recent local Git activity across checkouts, including dirty and unpushed work.
#[derive(Arbitrary, Debug, Default, Facet, PartialEq)]
#[facet(rename_all = "kebab-case")]
pub struct ReposActivityArgs {
    /// Include repositories active within this duration (default `48h`, e.g. `24h`, `48h`, `7d`, `2w`, `30m`).
    #[facet(args::named)]
    pub since: Option<String>,
    /// Show all discovered repositories without a time cutoff.
    #[facet(args::named, default)]
    pub all: bool,
    /// Show only repositories with uncommitted changes.
    #[facet(args::named, default)]
    pub dirty_only: bool,
    /// Show only repositories ahead of upstream or missing upstream tracking.
    #[facet(args::named, default)]
    pub unpushed_only: bool,
    /// Scan explicit directory roots instead of machine-wide MFT discovery. Repeat for multiple roots.
    #[facet(args::named, default)]
    pub root: Vec<String>,
    /// Drive letter pattern passed to `teamy-mft` during indexed discovery (e.g. `*`, `G`, `C,G`).
    #[facet(args::named)]
    pub drive: Option<String>,
    /// Maximum number of repositories to return.
    #[facet(args::named)]
    pub limit: Option<usize>,
}

impl ReposActivityArgs {
    /// Validate invocation syntax and construct the typed domain request.
    ///
    /// # Errors
    /// Fails on conflicting flags (`--all` with `--since`, `--drive` with `--root`),
    /// invalid durations, empty root paths, or `--limit 0`.
    pub fn into_request(self) -> eyre::Result<ReposActivityRequest> {
        ensure!(
            !(self.all && self.since.is_some()),
            "Cannot combine `--all` with `--since`"
        );
        ensure!(self.limit != Some(0), "`--limit` must be at least 1");
        ensure!(
            self.root.is_empty() || self.drive.is_none(),
            "`--drive` only applies to MFT discovery and cannot be combined with `--root`"
        );
        let window = if self.all {
            None
        } else if let Some(raw) = self.since {
            Some(ActivityWindow::parse(&raw)?)
        } else {
            Some(ActivityWindow::default())
        };
        let mut roots = Vec::with_capacity(self.root.len());
        for raw_root in self.root {
            let trimmed = raw_root.trim();
            ensure!(!trimmed.is_empty(), "`--root` must not be empty");
            roots.push(PathBuf::from(trimmed));
        }
        let drive = self
            .drive
            .map(|raw| raw.trim().to_owned())
            .filter(|value| !value.is_empty());
        Ok(ReposActivityRequest {
            window,
            dirty_only: self.dirty_only,
            unpushed_only: self.unpushed_only,
            roots,
            drive,
            limit: self.limit,
            ..ReposActivityRequest::default()
        })
    }

    /// Execute the `repos activity` command and return structured CLI output.
    ///
    /// # Errors
    /// Returns validation, discovery, inspection, or cancellation errors.
    pub fn invoke(self, cancel: &CancellationScope) -> eyre::Result<CliOutput> {
        let request = self.into_request()?;
        let report = ReposActivityOperation::execute(&request, cancel)?;
        Ok(CliOutput::repo_activity(report))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    #[test]
    fn defaults_to_48h_window_and_maps_flags() {
        let request = ReposActivityArgs::default().into_request().unwrap();
        assert_eq!(
            request.window.map(|w| w.as_duration()),
            Some(Duration::from_hours(48))
        );
        assert!(!request.dirty_only);
        assert!(!request.unpushed_only);
        assert_eq!(request.roots, Vec::<PathBuf>::new());
        assert_eq!(request.limit, None);

        let all_request = ReposActivityArgs {
            all: true,
            dirty_only: true,
            unpushed_only: true,
            root: vec!["./workspace".to_owned()],
            limit: Some(10),
            ..ReposActivityArgs::default()
        }
        .into_request()
        .unwrap();
        assert_eq!(all_request.window, None);
        assert!(all_request.dirty_only);
        assert!(all_request.unpushed_only);
        assert_eq!(all_request.roots, vec![PathBuf::from("./workspace")]);
        assert_eq!(all_request.limit, Some(10));
    }

    #[test]
    fn rejects_conflicting_and_invalid_flag_combinations() {
        let _ = ReposActivityArgs {
            all: true,
            since: Some("7d".to_owned()),
            ..ReposActivityArgs::default()
        }
        .into_request()
        .unwrap_err();
        let _ = ReposActivityArgs {
            limit: Some(0),
            ..ReposActivityArgs::default()
        }
        .into_request()
        .unwrap_err();
        let _ = ReposActivityArgs {
            root: vec![".".to_owned()],
            drive: Some("G".to_owned()),
            ..ReposActivityArgs::default()
        }
        .into_request()
        .unwrap_err();
        let _ = ReposActivityArgs {
            since: Some("bad".to_owned()),
            ..ReposActivityArgs::default()
        }
        .into_request()
        .unwrap_err();
    }
}
