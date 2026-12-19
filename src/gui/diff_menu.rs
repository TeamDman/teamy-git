use super::ReviewWindowState;
use crate::domain::DiffLayout;
use crate::domain::DiffUpdate;
use crate::operations::OperationError;
use eframe::egui::Ui;

impl ReviewWindowState {
    pub(super) fn toggle_diff(&mut self, layout: bool) -> Result<(), OperationError> {
        if self.source_position().is_none() {
            return Ok(());
        }
        let current = self.view.diff;
        let update = if layout {
            DiffUpdate {
                layout: Some(current.layout.toggled()),
                ..DiffUpdate::default()
            }
        } else {
            DiffUpdate {
                context: current.context.is_none().then_some(3),
                full: current.context.is_some(),
                layout: None,
            }
        };
        self.set_diff(update, self.view.view_revision)
    }

    pub(super) fn diff_menu(&mut self, ui: &mut Ui, notice: &mut Option<String>) {
        let current = self.view.diff;
        let label = match current.layout {
            DiffLayout::Split => "Split",
            DiffLayout::Unified => "Unified",
        };
        let name = current.context.map_or_else(
            || label.to_owned(),
            |n| {
                if n < 1000 {
                    format!("{label} · {n}")
                } else {
                    format!("{label} · …")
                }
            },
        );
        let mut update = None;
        ui.menu_button(name, |ui| {
            for (layout, title) in [
                (DiffLayout::Unified, "Unified diff"),
                (DiffLayout::Split, "Side by side"),
            ] {
                if ui
                    .selectable_label(layout == current.layout, title)
                    .on_hover_text("Switch columns   Ctrl+Shift+S")
                    .clicked()
                {
                    update = Some(DiffUpdate {
                        layout: Some(layout),
                        ..DiffUpdate::default()
                    });
                }
            }
            ui.separator();
            for (context, title) in [
                (None, "Full file"),
                (Some(0), "Changes only"),
                (Some(3), "3 lines of context"),
                (Some(10), "10 lines of context"),
            ] {
                if ui
                    .selectable_label(current.context == context, title)
                    .on_hover_text("Toggle unchanged context   Ctrl+Shift+H")
                    .clicked()
                {
                    update = Some(DiffUpdate {
                        layout: None,
                        context,
                        full: context.is_none(),
                    });
                }
            }
            if update.is_some() {
                ui.close();
            }
        })
        .response
        .on_hover_text("Source layout   Ctrl+Shift+S\nUnchanged context   Ctrl+Shift+H");
        if let Some(change) = update
            && let Err(e) = self.set_diff(change, self.view.view_revision)
        {
            *notice = Some(e.to_string());
        }
    }
}
