use super::AttachedReviewSession;
use super::PaneDivider;
use super::UiAction;
use super::teamy_git_route::TeamyGitRoute;
use super::theme;
use crate::domain::LayoutUpdate;
use cloud_terrastodon_ui_shell::shell_tab_open::ShellTabOpen;
use eframe::egui::Frame;
use eframe::egui::Id;
use eframe::egui::Margin;
use eframe::egui::Panel;
use eframe::egui::ScrollArea;
use eframe::egui::Ui;

impl AttachedReviewSession {
    pub(super) fn side_panels(
        &mut self,
        ui: &mut Ui,
        notice: &mut Option<String>,
    ) -> Option<ShellTabOpen<TeamyGitRoute>> {
        const MIN_READER: f32 = 386.;
        const MIN_DRAFTS: f32 = 200.;
        let area = ui.available_rect_before_wrap();
        let width = area.width();
        let view = &self.state.view;
        let explorer = PaneDivider::Explorer.ratio(view.split_ratios);
        let drafts = PaneDivider::Drafts.ratio(view.split_ratios);
        let revision = view.view_revision;
        let key = Id::new((&view.session_id, &view.view_id, revision));
        let mut update = LayoutUpdate::default();
        let mut shell_open = None;

        let palette = theme::palette(ui);
        if view.explorer_visible {
            let other = if view.drafts_visible { MIN_DRAFTS } else { 0. };
            let min = (width * 0.10).max(162.);
            let limit = (width * (0.85 - drafts).min(0.50))
                .min(width - other - MIN_READER)
                .max(min);
            let (size, change) = PaneDivider::Explorer.size(ui, key, area, explorer, min..=limit);
            update.explorer_percent = change;
            let (search, open) = Panel::left("explorer")
                .exact_size(size)
                .frame(
                    Frame::new()
                        .fill(palette.canvas_color())
                        .inner_margin(Margin::symmetric(12, 12)),
                )
                .resizable(false)
                .show(ui, |ui| self.explorer.show(ui, &mut self.state, notice))
                .inner;
            if search {
                self.action(UiAction::SearchFiles, notice);
            }
            shell_open = open;
        }
        if self.state.view.drafts_visible {
            let min = (width * 0.15).max(MIN_DRAFTS);
            let limit = (width * (0.85 - explorer).min(0.50))
                .min(ui.available_width() - MIN_READER)
                .max(min);
            let (size, change) = PaneDivider::Drafts.size(ui, key, area, drafts, min..=limit);
            update.drafts_percent = change;
            Panel::right("comments")
                .exact_size(size)
                .frame(
                    Frame::new()
                        .fill(palette.canvas_color())
                        .inner_margin(Margin::symmetric(16, 12)),
                )
                .resizable(false)
                .show(ui, |ui| {
                    ScrollArea::vertical()
                        .id_salt("drafts")
                        .show(ui, |ui| self.comments(ui, notice));
                });
        }
        if (update.explorer_percent.is_some() || update.drafts_percent.is_some())
            && let Err(error) = self.state.set_layout(update, revision)
        {
            *notice = Some(error.to_string());
        }
        shell_open
    }
}
