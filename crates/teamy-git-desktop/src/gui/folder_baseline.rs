use super::SessionLauncherState;
use crate::domain::LauncherMode;
use crate::operations::ReviewPairsOperation;
use crate::operations::ReviewPairsReport;
use crate::operations::TagMatching;
use std::path::Path;

/// Only one of these choices may supply the baseline of a folder review.
#[derive(Clone, Debug, Default)]
pub enum FolderBaseline {
    #[default]
    Folder,
    Revision(String),
    Tags {
        tag: String,
        folder: String,
        selection: Option<TagMatching>,
    },
}

impl SessionLauncherState {
    pub(super) fn configure_base(
        &mut self,
        revision: Option<String>,
        prefix: Option<String>,
        tag: Option<String>,
        folder: Option<String>,
        clear: bool,
    ) -> eyre::Result<()> {
        let change = revision.is_some() || prefix.is_some() || tag.is_some() || folder.is_some();
        if !clear && !change {
            return Ok(());
        }
        eyre::ensure!(
            self.mode == LauncherMode::Folders,
            "Git baseline options require folder mode."
        );
        if clear {
            eyre::ensure!(!change, "Choose a Git base or clear it.");
            self.switch_baseline(FolderBaseline::Folder);
            return Ok(());
        }
        eyre::ensure!(
            revision.is_none() || (tag.is_none() && folder.is_none()),
            "Choose --base-commit or --tag-prefix."
        );
        if let Some(value) = revision {
            eyre::ensure!(!value.trim().is_empty(), "Choose a tag, branch or commit.");
            self.switch_baseline(FolderBaseline::Revision(value));
        }
        if let Some(tag) = tag {
            let folder = self
                .tag_prefixes()
                .map_or_else(String::new, |(_, f)| f.to_owned());
            self.switch_baseline(FolderBaseline::Tags {
                tag,
                folder,
                selection: None,
            });
        }
        if let Some(value) = folder {
            let FolderBaseline::Tags { folder, .. } = &mut self.folder_baseline else {
                eyre::bail!("--folder-prefix requires --tag-prefix.");
            };
            *folder = value;
        }
        if let Some(value) = prefix {
            eyre::ensure!(
                self.has_git_base(),
                "--base-prefix requires --base-commit or --tag-prefix."
            );
            self.folder_base_prefix = value;
        }
        if self.tag_prefixes().is_some() {
            self.tag_matching()?;
            self.clear_pairs();
        }
        Ok(())
    }

    pub(super) fn switch_baseline(&mut self, baseline: FolderBaseline) {
        if matches!(baseline, FolderBaseline::Folder) {
            self.folder_base_prefix.clear();
        }
        self.folder_baseline = baseline;
        self.clear_pairs();
    }

    pub(super) fn has_git_base(&self) -> bool {
        self.mode == LauncherMode::Folders
            && !matches!(self.folder_baseline, FolderBaseline::Folder)
    }

    pub(super) fn git_folder_base(&self) -> Option<&str> {
        match &self.folder_baseline {
            FolderBaseline::Revision(name) if self.mode == LauncherMode::Folders => Some(name),
            _ => None,
        }
    }

    pub(super) fn tag_prefixes(&self) -> Option<(&str, &str)> {
        match &self.folder_baseline {
            FolderBaseline::Tags { tag, folder, .. } if self.mode == LauncherMode::Folders => {
                Some((tag.trim(), folder.trim()))
            }
            _ => None,
        }
    }

    pub(super) fn git_folder_prefix(&self) -> Option<&str> {
        let prefix = self.folder_base_prefix.trim();
        (self.has_git_base() && !prefix.is_empty()).then_some(prefix)
    }

    fn tag_matching(&self) -> eyre::Result<Option<TagMatching>> {
        let Some((tag, folder)) = self.tag_prefixes() else {
            return Ok(None);
        };
        TagMatching::parse(Some(tag), Some(folder), self.git_folder_prefix())
    }

    pub(super) fn selected_tags(&self) -> eyre::Result<Option<&TagMatching>> {
        if self.mode == LauncherMode::Folders
            && let FolderBaseline::Tags { selection, .. } = &self.folder_baseline
        {
            eyre::ensure!(
                selection.is_some() && !self.folder_pairs.is_empty(),
                "Match tags and choose at least one folder before opening the review."
            );
            Ok(selection.as_ref())
        } else {
            Ok(None)
        }
    }

    pub(super) fn has_jar_patterns(&self) -> bool {
        self.mode == LauncherMode::Jars
            && (self.base_jar.contains('*') || self.head_jar.contains('*'))
    }

    pub(super) fn can_match(&self) -> bool {
        if self.mode == LauncherMode::Jars {
            return self.ready()
                && (self.has_jar_patterns()
                    || ReviewPairsOperation::jar_siblings(
                        Path::new(self.base_jar.trim()),
                        Path::new(self.head_jar.trim()),
                    )
                    .is_some());
        }
        self.mode == LauncherMode::Folders
            && !self.base_folder.trim().is_empty()
            && !self.head_folder.trim().is_empty()
            && self.git_folder_base().is_none()
            && self.tag_prefixes().is_none_or(|(tag, _)| !tag.is_empty())
    }

    pub(super) fn pairs(&self) -> eyre::Result<ReviewPairsReport> {
        if self.mode == LauncherMode::Jars {
            return ReviewPairsOperation::jars(
                Path::new(self.base_jar.trim()),
                Path::new(self.head_jar.trim()),
            );
        }
        eyre::ensure!(
            self.git_folder_base().is_none(),
            "Match two folders or use a tag prefix. Clear a single Git revision with --clear-base-commit."
        );
        ReviewPairsOperation::inspect(
            Path::new(self.base_folder.trim()),
            Path::new(self.head_folder.trim()),
            self.tag_matching()?.as_ref(),
        )
    }

    pub(super) fn clear_pairs(&mut self) {
        if self.mode == LauncherMode::Jars {
            self.jar_pairs.clear();
            return;
        }
        self.folder_pairs.clear();
        if let FolderBaseline::Tags { selection, .. } = &mut self.folder_baseline {
            *selection = None;
        }
    }

    pub(super) fn accept_pairs(
        &mut self,
        report: &ReviewPairsReport,
        keys: Vec<String>,
    ) -> eyre::Result<()> {
        if self.mode == LauncherMode::Jars {
            for key in &keys {
                report.require_jar(key)?;
            }
            self.jar_pairs = keys;
            return Ok(());
        }
        if let Some(tags) = self.tag_matching()?
            && let FolderBaseline::Tags { selection, .. } = &mut self.folder_baseline
        {
            *selection = Some(tags.expect_selection(report, &keys)?);
        }
        self.folder_pairs = keys;
        Ok(())
    }

    pub(super) fn select_pairs(
        &mut self,
        pair: Option<String>,
        batch: &[String],
        all: bool,
        clear: bool,
        shown: Option<&ReviewPairsReport>,
    ) -> eyre::Result<()> {
        let many = all || !batch.is_empty();
        if !clear && pair.is_none() && !many {
            return Ok(());
        }
        eyre::ensure!(
            matches!(self.mode, LauncherMode::Folders | LauncherMode::Jars),
            "Pair selection requires folder mode or JAR mode"
        );
        eyre::ensure!(
            !(clear && (many || pair.is_some()) || many && pair.is_some()),
            "Choose specific pairs, all matches or --clear-pair."
        );
        if clear {
            self.clear_pairs();
            return Ok(());
        }
        // Preserve the exact tag commits from a live picker. A separate CLI
        // invocation without a preview discovers the roots on demand.
        let fresh;
        let report = if let Some(report) = shown {
            report
        } else {
            fresh = self.pairs()?;
            &fresh
        };
        let keys = if self.mode == LauncherMode::Jars {
            if let Some(key) = pair {
                vec![key]
            } else {
                report.jar_keys(batch, all)?
            }
        } else if let Some(key) = pair {
            report.resolve(&key)?;
            vec![key.replace('\\', "/")]
        } else {
            report.batch_keys(batch, all)?
        };
        self.accept_pairs(report, keys)
    }
}
