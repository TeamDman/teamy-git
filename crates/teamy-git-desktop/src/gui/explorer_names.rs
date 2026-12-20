use super::compact_name;
use crate::domain::ComparisonIdentity;
use crate::domain::RepoRelativePath;
use crate::operations::ChangedFileReport;
use eframe::egui::FontId;
use eframe::egui::Ui;
use std::collections::BTreeMap;
use std::collections::VecDeque;

/// Resolve colliding captions once per folder and available width, using
/// unfiltered siblings so scrolling or typing cannot change a label.
#[derive(Debug, Default)]
pub(super) struct ExplorerNames {
    comparison: Option<ComparisonIdentity>,
    folders: BTreeMap<String, Siblings>,
}

#[derive(Debug, Default)]
struct Siblings {
    names: Vec<String>,
    captions: VecDeque<Captions>,
}

#[derive(Debug)]
struct Captions {
    font: FontId,
    scale: u32,
    width: u32,
    labels: Vec<String>,
}

fn parent(path: &RepoRelativePath) -> &str {
    path.as_str().rsplit_once('/').map_or("", |(dir, _)| dir)
}

impl ExplorerNames {
    pub(super) fn prepare(&mut self, comparison: &ComparisonIdentity, files: &[ChangedFileReport]) {
        if self.comparison.as_ref() == Some(comparison) {
            return;
        }
        self.comparison = Some(comparison.clone());
        self.folders.clear();
        for file in files {
            let dir = parent(&file.path);
            let name = file.path.file_name().to_owned();
            if let Some(siblings) = self.folders.get_mut(dir) {
                siblings.names.push(name);
            } else {
                self.folders.insert(
                    dir.to_owned(),
                    Siblings {
                        names: vec![name],
                        ..Siblings::default()
                    },
                );
            }
        }
    }

    pub(super) fn file(
        &mut self,
        ui: &Ui,
        path: &RepoRelativePath,
        font: &FontId,
        width: f32,
    ) -> String {
        let fallback = || compact_name::path(ui, path.file_name(), font, width).into_owned();
        let Some(folder) = self.folders.get_mut(parent(path)) else {
            return fallback();
        };
        if folder.names.len() == 1 {
            return fallback();
        }
        let Ok(index) = folder
            .names
            .binary_search_by(|s| s.as_str().cmp(path.file_name()))
        else {
            return fallback();
        };
        let scale = ui.ctx().pixels_per_point().to_bits();
        let key = width.to_bits();
        let position = folder
            .captions
            .iter()
            .position(|c| c.font == *font && c.scale == scale && c.width == key);
        if let Some(hit) = position {
            return folder.captions[hit].labels[index].clone();
        }
        let names = folder.names.iter().map(String::as_str).collect::<Vec<_>>();
        let labels = ui.fonts_mut(|fonts| {
            compact_name::siblings(&names, width, |c| fonts.glyph_width(font, c))
        });
        let label = labels[index].clone();
        // Remember common widths for reviewed files and class badges,
        // without keeping every intermediate width of a divider drag.
        folder.captions.truncate(3);
        folder.captions.push_front(Captions {
            font: font.clone(),
            scale,
            width: key,
            labels,
        });
        label
    }
}
