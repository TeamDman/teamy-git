use super::StoreError;
use facet::Facet;

#[derive(Clone, Copy, Debug, Facet, PartialEq)]
#[facet(deny_unknown_fields)]
pub struct ViewSplitRatios {
    pub explorer_ratio: f32,
    pub comments_ratio: f32,
}

impl Default for ViewSplitRatios {
    fn default() -> Self {
        Self {
            explorer_ratio: 0.22,
            comments_ratio: 0.28,
        }
    }
}

impl ViewSplitRatios {
    /// # Errors
    /// Rejects non-finite or out-of-bounds panel sizes.
    pub fn validate(&self) -> Result<(), StoreError> {
        if !(0.10..=0.50).contains(&self.explorer_ratio)
            || !(0.15..=0.50).contains(&self.comments_ratio)
            || self.explorer_ratio + self.comments_ratio > 0.85
        {
            return Err(StoreError::invalid("invalid view split ratios"));
        }
        Ok(())
    }
}
