use super::ReviewWindowState;
use super::UiAction;
use crate::domain::DiffLayout;
use crate::domain::DiffSettings;
use crate::domain::DiffUpdate;
use crate::domain::EolMode;
use crate::domain::WordWrap;
use crate::operations::OperationError;
use eframe::egui::Ui;

impl ReviewWindowState {
    pub(super) fn wrapping(&self) -> bool {
        self.view.diff.wrap.enabled(
            self.document
                .as_ref()
                .is_some_and(|doc| doc.path.is_markdown()),
        )
    }

    pub(super) fn toggle_diff(&mut self, action: UiAction) -> Result<(), OperationError> {
        if self.source_position().is_none() {
            return Ok(());
        }
        let update = toggle_change(action, self.view.diff, self.wrapping());
        self.set_diff(update, self.view.view_revision)
    }

    pub(super) fn diff_menu(&mut self, ui: &mut Ui, notice: &mut Option<String>) {
        if let Some(update) = options(ui, self.view.diff)
            && let Err(error) = self.set_diff(update, self.view.view_revision)
        {
            *notice = Some(error.to_string());
        }
    }
}

pub(super) fn toggle_change(action: UiAction, current: DiffSettings, wrapping: bool) -> DiffUpdate {
    match action {
        UiAction::ToggleSplit => DiffUpdate {
            layout: Some(current.layout.toggled()),
            ..DiffUpdate::default()
        },
        UiAction::ToggleWrap => DiffUpdate {
            wrap: Some(if wrapping {
                WordWrap::Off
            } else {
                WordWrap::On
            }),
            ..DiffUpdate::default()
        },
        UiAction::ToggleContext => DiffUpdate {
            context: current.context.is_none().then_some(3),
            full: current.context.is_some(),
            ..DiffUpdate::default()
        },
        _ => unreachable!("expected a source presentation action"),
    }
}

fn menu_label(current: DiffSettings) -> String {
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
    if current.eol.is_exact() {
        name
    } else {
        format!("{name} · EOL")
    }
}

pub(super) fn options(ui: &mut Ui, current: DiffSettings) -> Option<DiffUpdate> {
    let name = menu_label(current);
    let mut update = None;
    let alignment = if current.eol.is_exact() {
        "Compare exact line endings"
    } else {
        "Align CRLF and LF"
    };
    let menu = ui.menu_button(name, |ui| {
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
                    context,
                    full: context.is_none(),
                    ..DiffUpdate::default()
                });
            }
        }
        ui.separator();
        for (wrap, title) in [
            (WordWrap::Auto, "Wrap Markdown only"),
            (WordWrap::On, "Wrap all files"),
            (WordWrap::Off, "No word wrap"),
        ] {
            if ui
                .selectable_label(current.wrap == wrap, title)
                .on_hover_text("Toggle word wrap   Alt+Z")
                .clicked()
            {
                update = Some(DiffUpdate {
                    wrap: Some(wrap),
                    ..DiffUpdate::default()
                });
            }
        }
        ui.separator();
        let mut align = !current.eol.is_exact();
        let toggle = ui.checkbox(&mut align, "Align CRLF and LF");
        if toggle
            .on_hover_text(
                "Treat CRLF and LF as equal. Keep missing newlines and other whitespace changes.",
            )
            .changed()
        {
            let eol = if align {
                EolMode::IgnoreCrlf
            } else {
                EolMode::Exact
            };
            update = Some(DiffUpdate {
                eol: Some(eol),
                ..DiffUpdate::default()
            });
        }
        if update.is_some() {
            ui.close();
        }
    });
    menu.response.on_hover_text(format!(
        "Source layout   Ctrl+Shift+S\nUnchanged context   Ctrl+Shift+H\nWord wrap   Alt+Z\n{alignment}"
    ));
    update
}
