use super::teamy_git_diff_stat::TeamyGitDiffStat;
use super::teamy_git_route::TeamyGitRoute;
use super::theme;
use crate::domain::RepoRelativePath;
use cloud_terrastodon_ui_shell::reflected_table_semantics::ReflectedTableSemantics;
use cloud_terrastodon_ui_shell::reflected_value::ReflectedValue;
use cloud_terrastodon_ui_shell::reflected_value_presentation_descriptor::ReflectedValuePresentationDescriptor;
use cloud_terrastodon_ui_shell::shell_tab_open::ShellTabOpen;
use facet::Facet;
use facet::Shape;
use jiff::Timestamp;

/// Git-domain value formatting, sorting, and custom Facet presentations shared by
/// Teamy Git's `Change list` (`ReflectedTable`) and `Change tree` column controls.
#[derive(Clone, Copy, Debug, Default)]
pub(super) struct TeamyGitTableSemantics;

impl TeamyGitTableSemantics {
    pub(super) const PATH_FILE_NAME: &'static str = "teamy_git.repo_path.file_name";
    pub(super) const PATH_PARENT_AND_NAME: &'static str = "teamy_git.repo_path.parent_and_name";
    pub(super) const PATH_COMPACT: &'static str = "teamy_git.repo_path.compact";
    pub(super) const PATH_FULL: &'static str = "teamy_git.repo_path.full";

    pub(super) const DIFF_COMPACT: &'static str = "teamy_git.diff_stat.compact";
    pub(super) const DIFF_NET_DELTA: &'static str = "teamy_git.diff_stat.net_delta";
    pub(super) const DIFF_TOTAL_LINES: &'static str = "teamy_git.diff_stat.total_lines";

    const COMPACT_PATH_CHAR_LIMIT: usize = 34;

    #[must_use]
    pub(super) fn path_presentations() -> Vec<ReflectedValuePresentationDescriptor> {
        vec![
            ReflectedValuePresentationDescriptor {
                id: Self::PATH_FILE_NAME,
                label: "File name only",
            },
            ReflectedValuePresentationDescriptor {
                id: Self::PATH_PARENT_AND_NAME,
                label: "Parent + name",
            },
            ReflectedValuePresentationDescriptor {
                id: Self::PATH_COMPACT,
                label: "Compact path",
            },
            ReflectedValuePresentationDescriptor {
                id: Self::PATH_FULL,
                label: "Full repo path",
            },
        ]
    }

    #[must_use]
    pub(super) fn diff_stat_presentations() -> Vec<ReflectedValuePresentationDescriptor> {
        vec![
            ReflectedValuePresentationDescriptor {
                id: Self::DIFF_COMPACT,
                label: "Compact (+/−)",
            },
            ReflectedValuePresentationDescriptor {
                id: Self::DIFF_NET_DELTA,
                label: "Net delta",
            },
            ReflectedValuePresentationDescriptor {
                id: Self::DIFF_TOTAL_LINES,
                label: "Total lines",
            },
        ]
    }

    #[must_use]
    pub(super) fn format_path(path: &RepoRelativePath, presentation_id: &str) -> Option<String> {
        match presentation_id {
            Self::PATH_FILE_NAME => Some(path.file_name().to_owned()),
            Self::PATH_PARENT_AND_NAME => Some(parent_and_name(path.as_str())),
            Self::PATH_COMPACT => Some(theme::compact_repo_path(
                path.as_str(),
                Self::COMPACT_PATH_CHAR_LIMIT,
            )),
            Self::PATH_FULL => Some(path.as_str().to_owned()),
            _ => None,
        }
    }

    #[must_use]
    pub(super) fn format_diff_stat(
        stat: TeamyGitDiffStat,
        presentation_id: &str,
    ) -> Option<String> {
        match presentation_id {
            Self::DIFF_COMPACT => Some(stat.compact_label()),
            Self::DIFF_NET_DELTA => Some(stat.net_delta_label()),
            Self::DIFF_TOTAL_LINES => Some(stat.total_lines_label()),
            _ => None,
        }
    }
}

fn parent_and_name(raw: &str) -> String {
    let Some((dir, name)) = raw.rsplit_once('/') else {
        return raw.to_owned();
    };
    let parent = dir.rsplit('/').next().unwrap_or(dir);
    format!("{parent}/{name}")
}

impl ReflectedTableSemantics<ShellTabOpen<TeamyGitRoute>> for TeamyGitTableSemantics {
    fn table_text(&self, value: ReflectedValue<'_>) -> Option<String> {
        let inner = value.table_value()?;
        if let Some(path) = inner.get::<RepoRelativePath>() {
            return Some(path.as_str().to_owned());
        }
        if let Some(&stat) = inner.get::<TeamyGitDiffStat>() {
            return Some(stat.compact_label());
        }
        value.table_text()
    }

    fn custom_presentations_for_shape(
        &self,
        shape: &'static Shape,
    ) -> Vec<ReflectedValuePresentationDescriptor> {
        if shape == RepoRelativePath::SHAPE {
            Self::path_presentations()
        } else if shape == TeamyGitDiffStat::SHAPE {
            Self::diff_stat_presentations()
        } else {
            Vec::new()
        }
    }

    fn format_custom_presentation(
        &self,
        value: ReflectedValue<'_>,
        presentation_id: &str,
        _now: Timestamp,
    ) -> Option<String> {
        let inner = value.table_value()?;
        if let Some(path) = inner.get::<RepoRelativePath>() {
            return Self::format_path(path, presentation_id);
        }
        if let Some(&stat) = inner.get::<TeamyGitDiffStat>() {
            return Self::format_diff_stat(stat, presentation_id);
        }
        None
    }

    fn table_sort_key(&self, value: ReflectedValue<'_>) -> (Option<i128>, String) {
        if let Some(inner) = value.table_value() {
            if let Some(&stat) = inner.get::<TeamyGitDiffStat>() {
                let total = i128::try_from(stat.total()).unwrap_or(i128::MAX);
                return (Some(total), stat.compact_label());
            }
            if let Some(path) = inner.get::<RepoRelativePath>() {
                return (None, path.as_str().to_ascii_lowercase());
            }
        }
        value.table_sort_key()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use cloud_terrastodon_ui_shell::reflected_table::ReflectedTable;
    use cloud_terrastodon_ui_shell::reflected_table_column::ReflectedTableColumn;
    use cloud_terrastodon_ui_shell::reflected_table_column_preference::ReflectedTableColumnPreference;
    use cloud_terrastodon_ui_shell::reflected_table_columns_state::ReflectedTableColumnsState;
    use cloud_terrastodon_ui_shell::reflected_value_presentation::ReflectedValuePresentation;
    use eframe::egui::Context;
    use eframe::egui::Event;
    use eframe::egui::FullOutput;
    use eframe::egui::Id;
    use eframe::egui::Modifiers;
    use eframe::egui::PointerButton;
    use eframe::egui::Pos2;
    use eframe::egui::RawInput;
    use eframe::egui::Rect;
    use eframe::egui::Shape as EguiShape;
    use eframe::egui::Vec2;
    use std::collections::HashMap;

    #[derive(Facet)]
    struct SampleRow {
        path: RepoRelativePath,
        diff_stat: TeamyGitDiffStat,
        label: String,
    }

    fn texts_of(output: &FullOutput) -> Vec<String> {
        output
            .shapes
            .iter()
            .filter_map(|clipped| match &clipped.shape {
                EguiShape::Text(text) => Some(text.galley.text().to_owned()),
                _ => None,
            })
            .collect()
    }

    #[test]
    fn exposes_custom_presentations_only_for_git_domain_shapes() {
        let semantics = TeamyGitTableSemantics;
        assert_eq!(semantics.custom_presentations_for_shape(String::SHAPE), []);
        assert_eq!(semantics.custom_presentations_for_shape(usize::SHAPE), []);

        let path_ids: Vec<_> = semantics
            .custom_presentations_for_shape(RepoRelativePath::SHAPE)
            .into_iter()
            .map(|entry| entry.id)
            .collect();
        assert_eq!(
            path_ids,
            [
                TeamyGitTableSemantics::PATH_FILE_NAME,
                TeamyGitTableSemantics::PATH_PARENT_AND_NAME,
                TeamyGitTableSemantics::PATH_COMPACT,
                TeamyGitTableSemantics::PATH_FULL,
            ]
        );

        let stat_ids: Vec<_> = semantics
            .custom_presentations_for_shape(TeamyGitDiffStat::SHAPE)
            .into_iter()
            .map(|entry| entry.id)
            .collect();
        assert_eq!(
            stat_ids,
            [
                TeamyGitTableSemantics::DIFF_COMPACT,
                TeamyGitTableSemantics::DIFF_NET_DELTA,
                TeamyGitTableSemantics::DIFF_TOTAL_LINES,
            ]
        );

        let path = RepoRelativePath::parse("crates/ui_shell/src/portal_shell.rs").unwrap();
        let now: Timestamp = "2026-12-25T06:00:00Z".parse().unwrap();
        assert_eq!(
            semantics.format_custom_presentation(
                ReflectedValue::new(&path),
                TeamyGitTableSemantics::PATH_FILE_NAME,
                now
            ),
            Some("portal_shell.rs".to_owned())
        );
        assert_eq!(
            semantics.format_custom_presentation(
                ReflectedValue::new(&path),
                TeamyGitTableSemantics::PATH_PARENT_AND_NAME,
                now
            ),
            Some("src/portal_shell.rs".to_owned())
        );
        assert_eq!(
            semantics.format_custom_presentation(
                ReflectedValue::new(&path),
                TeamyGitTableSemantics::PATH_FULL,
                now
            ),
            Some("crates/ui_shell/src/portal_shell.rs".to_owned())
        );

        let stat = TeamyGitDiffStat::new(17, 11);
        assert_eq!(
            semantics.format_custom_presentation(
                ReflectedValue::new(&stat),
                TeamyGitTableSemantics::DIFF_COMPACT,
                now
            ),
            Some("+17 / −11".to_owned())
        );
        assert_eq!(
            semantics.format_custom_presentation(
                ReflectedValue::new(&stat),
                TeamyGitTableSemantics::DIFF_NET_DELTA,
                now
            ),
            Some("+6".to_owned())
        );
        assert_eq!(
            semantics.format_custom_presentation(
                ReflectedValue::new(&stat),
                TeamyGitTableSemantics::DIFF_TOTAL_LINES,
                now
            ),
            Some("28 lines".to_owned())
        );
    }

    fn click_text(draw: &dyn Fn(Vec<Event>) -> FullOutput, label: &str) -> Vec<String> {
        let frame = draw(vec![]);
        let pos = frame
            .shapes
            .iter()
            .find_map(|clipped| match &clipped.shape {
                EguiShape::Text(text) if text.galley.text() == label => {
                    Some(text.visual_bounding_rect().center())
                }
                _ => None,
            })
            .unwrap_or_else(|| panic!("missing label {label:?} in {:?}", texts_of(&frame)));
        for pressed in [true, false] {
            let _ = draw(vec![
                Event::PointerMoved(pos),
                Event::PointerButton {
                    pos,
                    button: PointerButton::Primary,
                    pressed,
                    modifiers: Modifiers::NONE,
                },
            ]);
        }
        texts_of(&draw(vec![]))
    }

    #[test]
    fn custom_presentations_appear_in_manage_columns_and_format_cells() {
        let rows = [SampleRow {
            path: RepoRelativePath::parse("crates/teamy-git-desktop/src/gui/theme.rs").unwrap(),
            diff_stat: TeamyGitDiffStat::new(17, 11),
            label: "Modified".to_owned(),
        }];
        let columns = [
            ReflectedTableColumn::new("File", "path")
                .with_width(240.0)
                .with_presentation(ReflectedValuePresentation::Custom(
                    TeamyGitTableSemantics::PATH_FILE_NAME.to_owned(),
                )),
            ReflectedTableColumn::new("Diff stat", "diff_stat")
                .with_width(140.0)
                .with_presentation(ReflectedValuePresentation::Custom(
                    TeamyGitTableSemantics::DIFF_COMPACT.to_owned(),
                )),
            ReflectedTableColumn::new("Change", "label").with_width(120.0),
        ];
        let ctx = Context::default();
        let table_key = "teamy-git-semantics-test";
        let table_id = Id::new(table_key);

        let draw = |events| {
            let mut out = ctx.run_ui(
                RawInput {
                    screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(760.0, 420.0))),
                    events,
                    ..RawInput::default()
                },
                |ui| {
                    let _ =
                        ReflectedTable::with_semantics(table_key, &columns, TeamyGitTableSemantics)
                            .without_selection()
                            .show_explorable(
                                ui,
                                &rows,
                                |row| Id::new(row.path.as_str()),
                                &mut HashMap::new(),
                            );
                },
            );
            out.textures_delta.clear();
            out
        };

        let initial = texts_of(&draw(vec![]));
        assert!(initial.iter().any(|t| t == "theme.rs"), "{initial:?}");
        assert!(initial.iter().any(|t| t == "+17 / −11"), "{initial:?}");

        let popup = click_text(&draw, "Columns");
        assert!(popup.iter().any(|t| t == "Manage columns"), "{popup:?}");
        let dropdown = click_text(&draw, "Auto (File name only)");
        assert!(
            dropdown.iter().any(|t| t == "Parent + name"),
            "{dropdown:?}"
        );
        assert!(dropdown.iter().any(|t| t == "Compact path"), "{dropdown:?}");
        assert!(
            dropdown.iter().any(|t| t == "Full repo path"),
            "{dropdown:?}"
        );

        ReflectedTableColumnsState::save(
            &ctx,
            table_id,
            &ReflectedTableColumnsState {
                columns: vec![
                    ReflectedTableColumnPreference {
                        key: "path".to_owned(),
                        visible: true,
                        presentation: ReflectedValuePresentation::Custom(
                            TeamyGitTableSemantics::PATH_PARENT_AND_NAME.to_owned(),
                        ),
                    },
                    ReflectedTableColumnPreference {
                        key: "diff_stat".to_owned(),
                        visible: true,
                        presentation: ReflectedValuePresentation::Custom(
                            TeamyGitTableSemantics::DIFF_NET_DELTA.to_owned(),
                        ),
                    },
                    ReflectedTableColumnPreference {
                        key: "label".to_owned(),
                        visible: true,
                        presentation: ReflectedValuePresentation::Auto,
                    },
                ],
            },
        );
        let updated = texts_of(&draw(vec![]));
        assert!(updated.iter().any(|t| t == "gui/theme.rs"), "{updated:?}");
        assert!(updated.iter().any(|t| t == "+6"), "{updated:?}");
    }
}
