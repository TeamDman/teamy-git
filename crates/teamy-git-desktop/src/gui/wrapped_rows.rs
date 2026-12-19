use super::display_row::DisplayRow;
use super::source_rows::SourceRows;
use crate::document::SourceDiff;
use eframe::egui::Vec2;
use std::ops::Range;

/// Pixel offsets of visual rows at one wrap width. Estimate the scroll extent
/// from byte lengths, then lay out text only for the viewport and jump targets.
/// Offscreen estimates are never used to place two adjacent visible lines.
#[derive(Debug, Default)]
pub(super) struct WrappedRows {
    size: Vec2,
    starts: Vec<f32>,
    measured: Vec<bool>,
}

impl WrappedRows {
    pub fn total(&self) -> f32 {
        self.starts.last().copied().unwrap_or_default()
    }

    pub fn top(&self, row: usize) -> f32 {
        self.starts[row]
    }

    pub fn height(&self, row: usize) -> f32 {
        self.top(row + 1) - self.top(row)
    }

    pub fn at(&self, y: f32) -> usize {
        self.starts
            .partition_point(|top| *top <= y)
            .saturating_sub(1)
            .min(self.measured.len().saturating_sub(1))
    }

    pub fn prepare(
        &mut self,
        size: Vec2,
        advance: f32,
        rows: &SourceRows,
        diff: &SourceDiff,
    ) -> bool {
        let bytes = |i: usize| diff.lines[i].text.len();
        self.prepare_lengths(size, advance, rows.len(), |row| match rows.row(row) {
            DisplayRow::Gap { .. } => 0,
            DisplayRow::Unified(i) => bytes(i),
            DisplayRow::Split(pair) => pair
                .base_index
                .map_or(0, bytes)
                .max(pair.head_index.map_or(0, bytes)),
        })
    }

    #[expect(
        clippy::cast_precision_loss,
        reason = "A scroll estimate in screen points"
    )]
    pub fn prepare_lengths(
        &mut self,
        size: Vec2,
        advance: f32,
        count: usize,
        bytes: impl Fn(usize) -> usize,
    ) -> bool {
        if self.size == size && self.measured.len() == count {
            return false;
        }
        let reflow = !self.starts.is_empty();
        self.size = size;
        self.measured.clear();
        self.measured.resize(count, false);
        self.starts.clear();
        self.starts.push(0.);
        let mut y = 0.;
        for row in 0..count {
            let lines = (bytes(row) as f32 * advance / size.x).ceil().max(1.);
            y += lines * size.y;
            self.starts.push(y);
        }
        reflow
    }

    /// Apply all height corrections in one pass. When the underlying measurements
    /// are cached this only visits the handful of visible rows.
    pub fn measure(&mut self, range: Range<usize>, mut measure: impl FnMut(usize) -> f32) {
        let mut correction = 0.;
        let mut top = self.top(range.start);
        for i in range.clone() {
            let next = self.top(i + 1);
            if !self.measured[i] {
                self.measured[i] = true;
                correction += measure(i).max(self.size.y) - (next - top);
            }
            self.starts[i + 1] += correction;
            top = next;
        }
        if correction != 0. {
            for offset in &mut self.starts[range.end + 1..] {
                *offset += correction;
            }
        }
    }

    #[expect(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        reason = "Visible row count is bounded by the viewport height"
    )]
    pub fn span(&self, height: f32) -> usize {
        (height / self.size.y).ceil() as usize + 2
    }
}

#[test]
fn measured_heights_change_later_offsets_once() {
    let mut heights = WrappedRows {
        size: Vec2::new(240., 20.),
        starts: vec![0., 20., 40., 100., 120., 140.],
        measured: vec![false; 5],
    };
    heights.measure(1..3, |i| if i == 1 { 82. } else { 37. });
    assert_eq!(heights.starts, [0., 20., 102., 139., 159., 179.]);
    heights.measure(0..4, |i| match i {
        0 => 25.,
        3 => 48.,
        _ => panic!("cached row measured again"),
    });
    assert_eq!(heights.starts, [0., 25., 107., 144., 192., 212.]);
    for (index, top) in heights.starts[..5].iter().enumerate() {
        assert_eq!(heights.at(*top), index);
        assert_eq!(heights.at(*top + heights.height(index) - 0.5), index);
    }
    assert_eq!(heights.at(1000.), 4);
}
