use super::FindBar;
use super::theme;
use eframe::egui::Color32;
use eframe::egui::text::ByteIndex;
use eframe::egui::text::LayoutJob;
use std::mem;

impl FindBar {
    /// Split the existing style runs only at match boundaries. Neither the
    /// document text nor the character-to-source mappings change.
    pub fn highlight(&self, row: usize, job: &mut LayoutJob) {
        let mut index = self.hits.partition_point(|hit| hit.row < row);
        if self.hits.get(index).is_none_or(|hit| hit.row != row) {
            return;
        }
        for section in mem::take(&mut job.sections) {
            let mut start = section.byte_range.start.0;
            let end = section.byte_range.end.0;
            if start == end {
                job.sections.push(section);
                continue;
            }
            while start < end {
                while self
                    .hits
                    .get(index)
                    .is_some_and(|h| h.row == row && h.bytes.end <= start)
                {
                    index += 1;
                }
                let mut piece = section.clone();
                if start != section.byte_range.start.0 {
                    piece.leading_space = 0.;
                }
                let mut stop = end;
                if let Some(hit) = self.hits.get(index).filter(|h| h.row == row) {
                    if hit.bytes.start > start {
                        stop = stop.min(hit.bytes.start);
                    } else {
                        stop = stop.min(hit.bytes.end);
                        if index == self.current {
                            piece.format.background = theme::WARNING;
                            piece.format.color = theme::INK;
                        } else {
                            piece.format.background = Color32::from_rgb(95, 73, 36);
                        }
                    }
                }
                piece.byte_range = ByteIndex(start)..ByteIndex(stop);
                job.sections.push(piece);
                start = stop;
            }
        }
    }
}

#[test]
fn highlighting_spans_existing_runs_and_preserves_the_draft_mark() {
    use crate::document::FindPattern;
    use crate::domain::FindOptions;
    use eframe::egui::FontId;
    use eframe::egui::Stroke;
    use eframe::egui::TextFormat;
    let text = "aé AB aé AB cd";
    let options = FindOptions {
        text: "é A".into(),
        ..FindOptions::default()
    };
    let hits = FindPattern::new(&options).unwrap().hits(1, text).collect();
    let mut job = LayoutJob::default();
    let mut marked = TextFormat::simple(FontId::monospace(14.), theme::ACCENT);
    marked.underline = Stroke::new(2., theme::WARNING);
    job.append("aé", 0., marked);
    job.append(&text[3..], 0., TextFormat::default());
    let bar = FindBar {
        hits,
        current: 0,
        ..FindBar::default()
    };
    let unchanged = job.clone();
    bar.highlight(0, &mut job);
    assert_eq!(job, unchanged);
    bar.highlight(1, &mut job);
    assert_eq!(job.text, text);
    let selected: String = job
        .sections
        .iter()
        .filter(|s| s.format.background == theme::WARNING)
        .map(|s| &text[s.byte_range.start.0..s.byte_range.end.0])
        .collect();
    assert_eq!(selected, "é A");
    assert_eq!(
        job.sections[1].format.underline,
        Stroke::new(2., theme::WARNING)
    );
    assert!(
        job.sections
            .windows(2)
            .all(|w| w[0].byte_range.end == w[1].byte_range.start)
    );
}
