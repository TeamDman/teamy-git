use super::CompareBrowser;
use super::ComparePicker;
use super::CompareResults;
use super::PendingScreen;
use super::Screen;
use super::VariantViewer;
use crate::domain::DiffLayout;
use crate::domain::DiffSettings;
use crate::domain::DiffSide;
use crate::domain::DiffUpdate;
use crate::domain::SessionId;
use crate::domain::WordWrap;
use crate::operations::ChangeVariant;
use crate::operations::ComparedPath;
use crate::operations::DiffOptions;
use crate::operations::FilesVariantsOperation;
use crate::operations::FilesVariantsRequest;
use crate::store::SessionStore;
use crate::window_ipc::VariantAction as Action;
use eframe::egui::Context;

impl CompareBrowser {
    fn results_mut(&mut self) -> eyre::Result<&mut CompareResults> {
        let Some(ComparePicker::Results(results)) = self.picker.as_deref_mut() else {
            eyre::bail!("Select a path in Compare reviews first with window compare.");
        };
        Ok(results)
    }

    pub(super) fn install_variants(&mut self, viewer: Box<VariantViewer>) -> eyre::Result<()> {
        let results = self.results_mut()?;
        eyre::ensure!(
            results
                .selected()
                .is_some_and(|item| item.path == viewer.info.path),
            "The selected path changed while reading the versions."
        );
        results.viewer = Some(viewer);
        self.error = None;
        Ok(())
    }

    pub(super) fn variants(
        &mut self,
        ctx: Context,
        store: SessionStore,
        action: Action,
    ) -> eyre::Result<Option<PendingScreen>> {
        let results = self.results_mut()?;
        let current = results.viewer.as_deref().map(|viewer| &viewer.info);
        let request = match action {
            Action::Show {
                path,
                left,
                right,
                side,
            } => {
                let item = results
                    .selected()
                    .ok_or_else(|| eyre::eyre!("Select a matching path first."))?;
                eyre::ensure!(
                    path.as_ref().is_none_or(|p| p == &item.path),
                    "The selected path changed. Select it with window compare."
                );
                let (left, right) = match (left, right) {
                    (Some(left), Some(right)) => (left, right),
                    (None, None) => {
                        if let Some(info) = current {
                            if side.is_none() {
                                return Ok(None);
                            }
                            (info.left.session_id.clone(), info.right.session_id.clone())
                        } else {
                            item_representatives(item)?
                        }
                    }
                    _ => {
                        eyre::bail!("Choose two versions together.");
                    }
                };
                let a = version(item, &left)?;
                let b = version(item, &right)?;
                let side = side.unwrap_or_else(|| {
                    if a.head_blob_id == b.head_blob_id && a.head_mode == b.head_mode && a != b {
                        DiffSide::Base
                    } else {
                        DiffSide::Head
                    }
                });
                (left, right, side)
            }
            Action::Set(update)
                if update
                    .eol
                    .is_some_and(|eol| current.is_some_and(|v| v.eol != eol)) =>
            {
                update.validate()?;
                let info = current.ok_or_else(|| eyre::eyre!("Open a version diff first."))?;
                let pair = (
                    info.left.session_id.clone(),
                    info.right.session_id.clone(),
                    info.side,
                );
                return results
                    .load_versions(ctx, store, pair, Some(update))
                    .map(Some);
            }
            Action::Swap => {
                let info = current.ok_or_else(|| eyre::eyre!("Open a version diff first."))?;
                (
                    info.right.session_id.clone(),
                    info.left.session_id.clone(),
                    info.side,
                )
            }
            Action::Dismiss => {
                eyre::ensure!(results.viewer.take().is_some(), "No version diff is open.");
                results.focus = true;
                return Ok(None);
            }
            action => {
                let viewer = results.viewer.as_deref_mut().ok_or_else(|| {
                    eyre::eyre!("Open a version diff first with window variants.")
                })?;
                viewer.navigate(&action)?;
                return Ok(None);
            }
        };
        results.load_versions(ctx, store, request, None).map(Some)
    }
}

fn item_representatives(item: &ComparedPath) -> eyre::Result<(SessionId, SessionId)> {
    let mut groups = item.variants.iter().filter_map(|v| v.sessions.first());
    let (Some(left), Some(right)) = (groups.next(), groups.next()) else {
        eyre::bail!("Choose a path with two distinct changes or specify both --left and --right.");
    };
    Ok((left.clone(), right.clone()))
}

fn version<'a>(item: &'a ComparedPath, id: &SessionId) -> eyre::Result<&'a ChangeVariant> {
    item.variants
        .iter()
        .find(|v| v.sessions.contains(id))
        .ok_or_else(|| {
            eyre::eyre!(
                "Choose a review with a change at {}. Review {id} is unavailable here.",
                item.path
            )
        })
}

impl CompareResults {
    fn load_versions(
        &self,
        ctx: Context,
        store: SessionStore,
        (left, right, side): (SessionId, SessionId, DiffSide),
        realign: Option<DiffUpdate>,
    ) -> eyre::Result<PendingScreen> {
        let path = self
            .selected()
            .ok_or_else(|| eyre::eyre!("Choose a path first."))?
            .path
            .clone();
        let pin = |id: &SessionId| {
            self.report
                .sessions
                .iter()
                .find(|s| s.session_id == *id)
                .map(|s| s.comparison.clone())
                .ok_or_else(|| eyre::eyre!("Unknown review {id}."))
        };
        let pins = [pin(&left)?, pin(&right)?];
        let mut settings = self.viewer.as_deref().map_or(
            DiffSettings {
                layout: DiffLayout::Split,
                context: Some(3),
                wrap: WordWrap::On,
                ..DiffSettings::default()
            },
            |v| v.rows.settings,
        );
        let target = realign.and_then(|update| {
            update.apply(&mut settings);
            let viewer = self.viewer.as_deref()?;
            viewer.cursor.target(&viewer.diff)
        });
        let request = FilesVariantsRequest {
            left,
            right,
            side,
            path,
            class: None,
            options: DiffOptions {
                syntax: true,
                inline: true,
                eol: settings.eol,
                ..DiffOptions::default()
            },
        };
        Ok(PendingScreen::start(
            ctx,
            "Comparing versions…",
            None,
            move || {
                let loaded = FilesVariantsOperation::load(&store, &request)?;
                let summary = loaded.summary;
                eyre::ensure!(
                    summary.left.comparison == pins[0] && summary.right.comparison == pins[1],
                    "A saved comparison changed. Refresh Compare reviews with Ctrl+R."
                );
                let mut viewer = VariantViewer::new(summary, loaded.diff, settings);
                if let Some(target) = target {
                    viewer.navigate(&Action::Jump(target))?;
                }
                Ok(Screen::Variants(Box::new(viewer)))
            },
        ))
    }
}
