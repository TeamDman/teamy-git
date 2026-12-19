use crate::domain::BaseDeletionIndicator;
use crate::domain::LineRange;

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct FileHunkSummary {
    pub added_lines: Vec<LineRange>,
    pub deletions: Vec<BaseDeletionIndicator>,
}
