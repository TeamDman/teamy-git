use core::cmp::Ordering;
use core::fmt;
use facet::Facet;

/// Line-change summary for a changed file or rolled-up folder in review tables.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Facet)]
pub(super) struct TeamyGitDiffStat {
    pub added: usize,
    pub removed: usize,
}

impl TeamyGitDiffStat {
    #[must_use]
    pub(super) const fn new(added: usize, removed: usize) -> Self {
        Self { added, removed }
    }

    #[must_use]
    pub(super) const fn total(self) -> usize {
        self.added.saturating_add(self.removed)
    }

    #[must_use]
    pub(super) fn net_delta(self) -> i128 {
        i128::try_from(self.added).unwrap_or(i128::MAX)
            - i128::try_from(self.removed).unwrap_or(i128::MAX)
    }

    #[must_use]
    pub(super) fn compact_label(self) -> String {
        match (self.added, self.removed) {
            (0, 0) => "0".to_owned(),
            (added, 0) => format!("+{added}"),
            (0, removed) => format!("−{removed}"),
            (added, removed) => format!("+{added} / −{removed}"),
        }
    }

    #[must_use]
    pub(super) fn net_delta_label(self) -> String {
        let delta = self.net_delta();
        match delta.cmp(&0) {
            Ordering::Greater => format!("+{delta}"),
            Ordering::Less => format!("−{}", delta.unsigned_abs()),
            Ordering::Equal => "0".to_owned(),
        }
    }

    #[must_use]
    pub(super) fn total_lines_label(self) -> String {
        let total = self.total();
        if total == 1 {
            "1 line".to_owned()
        } else {
            format!("{total} lines")
        }
    }
}

impl fmt::Display for TeamyGitDiffStat {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.compact_label())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn formats_compact_net_delta_and_total_line_labels() {
        assert_eq!(TeamyGitDiffStat::new(0, 0).compact_label(), "0");
        assert_eq!(TeamyGitDiffStat::new(0, 0).net_delta_label(), "0");
        assert_eq!(TeamyGitDiffStat::new(0, 0).total_lines_label(), "0 lines");

        let mixed = TeamyGitDiffStat::new(17, 11);
        assert_eq!(mixed.compact_label(), "+17 / −11");
        assert_eq!(mixed.net_delta_label(), "+6");
        assert_eq!(mixed.total_lines_label(), "28 lines");

        let shrinking = TeamyGitDiffStat::new(3, 8);
        assert_eq!(shrinking.net_delta_label(), "−5");

        let single = TeamyGitDiffStat::new(1, 0);
        assert_eq!(single.compact_label(), "+1");
        assert_eq!(single.total_lines_label(), "1 line");

        let removed_only = TeamyGitDiffStat::new(0, 4);
        assert_eq!(removed_only.compact_label(), "−4");
        assert_eq!(removed_only.net_delta_label(), "−4");
    }
}
