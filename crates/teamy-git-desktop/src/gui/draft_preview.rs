use super::theme;
use crate::domain::DraftId;
use crate::domain::DraftStaleness;
use crate::domain::RepoRelativePath;
use crate::operations::DraftSummary;
use crate::operations::ReviewSnapshot;
use core::fmt;
use eframe::egui::Frame;
use eframe::egui::Label;
use eframe::egui::RichText;
use eframe::egui::Sense;
use eframe::egui::Ui;
use eframe::egui::WidgetInfo;
use eframe::egui::WidgetType;
use std::collections::BTreeMap;

pub(super) type DraftGroups = BTreeMap<RepoRelativePath, Vec<DraftPreview>>;

/// Keep previews private to the reader and out of all draft summary reports.
pub(super) struct DraftPreview {
    summary: DraftSummary,
    quote: String,
    body: String,
}

impl fmt::Debug for DraftPreview {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("DraftPreview(<redacted>)")
    }
}

impl DraftPreview {
    pub(super) fn grouped(snapshot: &ReviewSnapshot) -> DraftGroups {
        let mut groups = DraftGroups::new();
        for (draft, summary) in snapshot.drafts.iter().zip(&snapshot.session.drafts) {
            debug_assert_eq!(draft.draft_id, summary.draft_id);
            groups.entry(summary.path.clone()).or_default().push(Self {
                summary: summary.clone(),
                quote: Self::preview(&draft.anchor.rendered_quote),
                body: Self::preview(&draft.body),
            });
        }
        for group in groups.values_mut() {
            group.sort_by_key(|d| d.summary.byte_range.start);
        }
        groups
    }

    fn preview(s: &str) -> String {
        let mut chars = s.trim().chars();
        let text: String = chars.by_ref().take(128).collect();
        let mut preview = text.split_whitespace().collect::<Vec<_>>().join(" ");
        if chars.next().is_some() {
            preview.push('…');
        }
        preview
    }

    pub(super) fn group(
        ui: &mut Ui,
        path: &RepoRelativePath,
        items: &[Self],
        active: Option<&DraftId>,
        current: bool,
    ) -> Option<DraftId> {
        let mut chosen = None;
        ui.add_space(9.);
        ui.separator();
        let heading = if current {
            "This file"
        } else {
            path.file_name()
        };
        ui.add(Label::new(theme::title(format!("{heading}  ·  {}", items.len()), 15.)).truncate())
            .on_hover_text(path.as_str());
        for item in items {
            if item.row(ui, active == Some(&item.summary.draft_id)) {
                chosen = Some(item.summary.draft_id.clone());
            }
        }
        chosen
    }

    fn row(&self, ui: &mut Ui, active: bool) -> bool {
        let palette = theme::palette(ui);
        let mut card = Frame::new().corner_radius(5).inner_margin(10.).begin(ui);
        let inner = &mut card.content_ui;
        inner.set_width(inner.available_width());
        let stale = match self.summary.staleness {
            DraftStaleness::Fresh => None,
            DraftStaleness::StaleComparisonChanged => Some("Previous comparison"),
            DraftStaleness::StaleBlobChanged => Some("File changed"),
            DraftStaleness::StaleRangeInvalid => Some("Selection changed"),
            DraftStaleness::StaleFileMissing => Some("File missing"),
        };
        if let Some(reason) = stale {
            inner.colored_label(palette.warning_color(), reason);
        }
        let side = self.summary.side;
        let text = match self.summary.lines {
            Some(lines) if lines.line_count() == 1 => {
                format!("{side:?} {}  ·  {}", lines.start_line, self.quote)
            }
            Some(lines) => format!(
                "{side:?} {}–{}  ·  {}",
                lines.start_line, lines.end_line, self.quote
            ),
            None => format!("{side:?}  ·  {}", self.quote),
        };
        let quote = theme::secondary(text).italics().color(if active {
            palette.accent_color()
        } else {
            palette.muted_color()
        });
        inner.add(Label::new(quote).selectable(false).truncate());
        inner.add(
            Label::new(RichText::new(&self.body).color(palette.text_color()))
                .selectable(false)
                .truncate(),
        );
        let response = card.allocate_space(ui).interact(Sense::click());
        response.widget_info(|| {
            WidgetInfo::selected(WidgetType::Button, ui.is_enabled(), active, &self.body)
        });
        card.frame.fill = if response.hovered() || response.has_focus() {
            palette.hover_color()
        } else if active {
            palette.selected_color()
        } else {
            palette.surface_color()
        };
        card.paint(ui);
        let range = self.summary.byte_range;
        response
            .on_hover_text(format!(
                "{}\n\n{} · {:?} bytes {}–{}\n{}",
                self.body,
                self.summary.path,
                self.summary.side,
                range.start,
                range.end,
                self.summary.draft_id
            ))
            .clicked()
    }
}

#[test]
fn preview_is_a_single_bounded_line() {
    assert_eq!(DraftPreview::preview("  one\n\ttwo  "), "one two");
    assert_eq!(
        DraftPreview::preview(&"🌳".repeat(500)),
        format!("{}…", "🌳".repeat(128))
    );
}
