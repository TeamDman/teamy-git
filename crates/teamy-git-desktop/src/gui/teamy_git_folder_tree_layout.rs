/// Declarative responsive column layout for [`super::teamy_git_folder_tree_table::TeamyGitFolderTreeTable`].
///
/// `File / Folder` is always the leftmost primary column so the folder tree stays
/// anchored while secondary metadata columns peel off from the right as the pane narrows.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct TeamyGitFolderTreeLayout {
    /// Total width consumed by the rendered columns (matches available pane width).
    pub total_width: f32,
    /// Primary `File / Folder` tree column (always shown, absorbs all remaining width).
    pub name_width: f32,
    /// Optional `Change` column (`None` on narrow and skinny panes).
    pub change_width: Option<f32>,
    /// Optional `Review state` column (`None` on skinny panes).
    pub state_width: Option<f32>,
    /// Optional `Added` line count column (`None` unless full width).
    pub added_width: Option<f32>,
    /// Optional `Removed` line count column (`None` unless full width).
    pub removed_width: Option<f32>,
    /// Optional combined `Diff stat` column (`None` by default unless enabled in `Manage columns`).
    pub diff_stat_width: Option<f32>,
    /// Per-level tree indentation step (tightens on skinny panes so nested filenames stay readable).
    pub indent_step: f32,
    /// Horizontal slot before leaf file icons so they align cleanly inside their parent folder.
    pub chevron_slot: f32,
}

impl TeamyGitFolderTreeLayout {
    pub(super) const CELL_PAD_X: f32 = 6.0;
    pub(super) const TREE_ITEM_GAP: f32 = 6.0;
    pub(super) const CHEVRON_WIDTH: f32 = 12.0;

    /// Minimum width reserved for `File / Folder` before enabling optional metadata columns.
    const NAME_PRIORITY_MIN: f32 = 260.0;
    const CHANGE_COL_WIDTH: f32 = 96.0;
    const STATE_COL_WIDTH: f32 = 116.0;
    const ADDED_COL_WIDTH: f32 = 62.0;
    const REMOVED_COL_WIDTH: f32 = 68.0;
    const DIFF_STAT_COL_WIDTH: f32 = 96.0;
    const SKINNY_INDENT_THRESHOLD: f32 = 380.0;

    /// Compute a non-overflowing column plan that prioritizes `File / Folder` readability.
    #[cfg(test)]
    #[must_use]
    pub(super) fn for_width(available_width: f32) -> Self {
        Self::for_width_with_columns(available_width, true, true, true, true, false)
    }

    /// Compute a non-overflowing column plan honoring user-toggled column visibility
    /// from `Manage columns` while keeping `File / Folder` anchored on the left.
    #[expect(
        clippy::fn_params_excessive_bools,
        reason = "Explicit visibility flags for the five optional secondary columns avoid a parameter bag"
    )]
    #[must_use]
    pub(super) fn for_width_with_columns(
        available_width: f32,
        show_change: bool,
        show_state: bool,
        show_added: bool,
        show_removed: bool,
        show_diff_stat: bool,
    ) -> Self {
        let total_width = available_width.max(120.0);
        let mut remaining = (total_width - Self::NAME_PRIORITY_MIN).max(0.0);

        // Allocate optional columns in priority order after reserving NAME_PRIORITY_MIN
        // for the File / Folder column:
        //   1. Review state (interactive Pending / Reviewed toggle)
        //   2. Change (M Modified / folder file count)
        //   3. Added + Removed (paired when both enabled, independent otherwise)
        //   4. Diff stat (optional combined summary column)
        let state_width = (show_state && remaining >= Self::STATE_COL_WIDTH).then(|| {
            remaining -= Self::STATE_COL_WIDTH;
            Self::STATE_COL_WIDTH
        });
        let change_width = (show_change && remaining >= Self::CHANGE_COL_WIDTH).then(|| {
            remaining -= Self::CHANGE_COL_WIDTH;
            Self::CHANGE_COL_WIDTH
        });
        let (added_width, removed_width) = if show_added && show_removed {
            let delta_pair = Self::ADDED_COL_WIDTH + Self::REMOVED_COL_WIDTH;
            if remaining >= delta_pair {
                remaining -= delta_pair;
                (Some(Self::ADDED_COL_WIDTH), Some(Self::REMOVED_COL_WIDTH))
            } else {
                (None, None)
            }
        } else {
            let added = (show_added && remaining >= Self::ADDED_COL_WIDTH).then(|| {
                remaining -= Self::ADDED_COL_WIDTH;
                Self::ADDED_COL_WIDTH
            });
            let removed = (show_removed && remaining >= Self::REMOVED_COL_WIDTH).then(|| {
                remaining -= Self::REMOVED_COL_WIDTH;
                Self::REMOVED_COL_WIDTH
            });
            (added, removed)
        };
        let diff_stat_width =
            (show_diff_stat && remaining >= Self::DIFF_STAT_COL_WIDTH).then(|| {
                remaining -= Self::DIFF_STAT_COL_WIDTH;
                Self::DIFF_STAT_COL_WIDTH
            });

        let secondary_total = state_width.unwrap_or(0.0)
            + change_width.unwrap_or(0.0)
            + added_width.unwrap_or(0.0)
            + removed_width.unwrap_or(0.0)
            + diff_stat_width.unwrap_or(0.0);
        let name_width = (total_width - secondary_total).max(0.0);

        let (indent_step, chevron_slot) = if total_width < Self::SKINNY_INDENT_THRESHOLD {
            (14.0, 16.0)
        } else {
            (20.0, Self::CHEVRON_WIDTH + Self::TREE_ITEM_GAP)
        };

        Self {
            total_width,
            name_width,
            change_width,
            state_width,
            added_width,
            removed_width,
            diff_stat_width,
            indent_step,
            chevron_slot,
        }
    }

    #[must_use]
    pub(super) const fn has_hidden_metadata(&self) -> bool {
        self.change_width.is_none()
            || self.state_width.is_none()
            || self.added_width.is_none()
            || self.removed_width.is_none()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn skinny_panes_devote_full_width_to_file_names_and_tighten_indentation() {
        let skinny = TeamyGitFolderTreeLayout::for_width(260.0);
        assert!((skinny.total_width - 260.0).abs() < f32::EPSILON);
        assert!((skinny.name_width - 260.0).abs() < f32::EPSILON);
        assert!(skinny.change_width.is_none());
        assert!(skinny.state_width.is_none());
        assert!(skinny.added_width.is_none());
        assert!(skinny.removed_width.is_none());
        assert!(skinny.indent_step < 20.0);
    }

    #[test]
    fn columns_peel_off_in_priority_order_while_preserving_name_minimum() {
        let compact = TeamyGitFolderTreeLayout::for_width(400.0);
        assert!(compact.name_width >= 260.0);
        assert!(compact.state_width.is_some());
        assert!(compact.change_width.is_none());
        assert!(compact.added_width.is_none());
        assert!(compact.removed_width.is_none());

        let medium = TeamyGitFolderTreeLayout::for_width(500.0);
        assert!(medium.name_width >= 260.0);
        assert!(medium.state_width.is_some());
        assert!(medium.change_width.is_some());
        assert!(medium.added_width.is_none());
        assert!(medium.removed_width.is_none());

        let wide = TeamyGitFolderTreeLayout::for_width(720.0);
        assert!(wide.name_width >= 260.0);
        assert!(wide.state_width.is_some());
        assert!(wide.change_width.is_some());
        assert!(wide.added_width.is_some());
        assert!(wide.removed_width.is_some());
        let sum = wide.name_width
            + wide.change_width.unwrap()
            + wide.state_width.unwrap()
            + wide.added_width.unwrap()
            + wide.removed_width.unwrap();
        assert!((sum - wide.total_width).abs() < 0.01);
        assert!(wide.diff_stat_width.is_none());
    }

    #[test]
    fn hidden_columns_free_width_and_diff_stat_allocates_when_enabled() {
        let layout = TeamyGitFolderTreeLayout::for_width_with_columns(
            460.0, false, false, true, false, true,
        );
        assert!(layout.name_width >= 260.0);
        assert!(layout.change_width.is_none());
        assert!(layout.state_width.is_none());
        assert!(layout.added_width.is_some());
        assert!(layout.removed_width.is_none());
        assert!(layout.diff_stat_width.is_some());
        let sum = layout.name_width + layout.added_width.unwrap() + layout.diff_stat_width.unwrap();
        assert!((sum - layout.total_width).abs() < 0.01);
    }
}
