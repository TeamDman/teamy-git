use super::StoreError;
use crate::domain::LayoutUpdate;
use facet::Facet;

#[derive(Clone, Copy, Debug, Facet, PartialEq)]
#[facet(deny_unknown_fields)]
pub struct ViewSplitRatios {
    pub explorer_ratio: f32,
    pub comments_ratio: f32,
    #[facet(default = 0.5)]
    pub source_ratio: f32,
}

impl Default for ViewSplitRatios {
    fn default() -> Self {
        Self {
            explorer_ratio: 0.22,
            comments_ratio: 0.28,
            source_ratio: 0.5,
        }
    }
}

impl ViewSplitRatios {
    pub(crate) fn apply(&mut self, update: LayoutUpdate) {
        if update.reset {
            *self = Self::default();
        }
        if let Some(percent) = update.explorer_percent {
            self.explorer_ratio = f32::from(percent) / 100.;
        }
        if let Some(percent) = update.drafts_percent {
            self.comments_ratio = f32::from(percent) / 100.;
        }
        if let Some(percent) = update.source_percent {
            self.source_ratio = f32::from(percent) / 100.;
        }
    }

    /// # Errors
    /// Rejects non-finite or out-of-bounds panel sizes.
    pub fn validate(&self) -> Result<(), StoreError> {
        if !(0.10..=0.50).contains(&self.explorer_ratio)
            || !(0.15..=0.50).contains(&self.comments_ratio)
            || !(0.25..=0.75).contains(&self.source_ratio)
        {
            return Err(StoreError::invalid("invalid view split ratios"));
        }
        if self.explorer_ratio + self.comments_ratio > 0.85 + f32::EPSILON {
            return Err(StoreError::invalid(
                "Explorer and Drafts together cannot exceed 85 percent.",
            ));
        }
        Ok(())
    }
}
