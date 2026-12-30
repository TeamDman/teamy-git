use super::ACTIONS;
use super::ActionId;
use super::Chord;
use super::HotkeyContext;
use super::Scope;
use eyre::bail;
use eyre::ensure;
use eyre::eyre;
use facet::Facet;
use std::collections::BTreeMap;

#[derive(Clone, Debug, PartialEq, Eq, Facet)]
#[facet(deny_unknown_fields)]
pub struct HotkeyFile {
    pub schema_version: u32,
    pub overrides: Vec<Override>,
}

#[derive(Clone, Debug, PartialEq, Eq, Facet)]
#[facet(deny_unknown_fields)]
pub struct Override {
    pub action: String,
    pub keys: Vec<String>,
}

#[derive(Clone, Debug, PartialEq, Eq, Facet)]
pub struct ActionInfo {
    pub action: String,
    pub label: String,
    pub category: String,
    pub when: String,
    pub editable: bool,
    pub origin: String,
    pub keys: Vec<String>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HotkeyEdit {
    Set(ActionId, Chord),
    Add(ActionId, Chord),
    Change(ActionId, Chord, Chord),
    Remove(ActionId, Option<Chord>),
    Reset(Option<ActionId>),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct HotkeyRegistry {
    overrides: BTreeMap<ActionId, Vec<Chord>>,
    bindings: BTreeMap<ActionId, Vec<Chord>>,
    dispatch: BTreeMap<Chord, Vec<(Scope, ActionId)>>,
}

impl Default for HotkeyRegistry {
    fn default() -> Self {
        Self::build(BTreeMap::new()).expect("valid built-in hotkeys")
    }
}

impl HotkeyRegistry {
    /// # Errors
    /// Rejects an invalid file as a whole so no subset of shortcuts silently changes.
    pub fn from_file(file: HotkeyFile) -> eyre::Result<Self> {
        ensure!(
            file.schema_version == 1,
            "Unsupported keybindings.json schema_version {}",
            file.schema_version
        );
        let mut overrides = BTreeMap::new();
        for item in file.overrides {
            let id = item.action.parse::<ActionId>()?;
            Self::require_editable(id)?;
            let keys = item
                .keys
                .iter()
                .map(|s| s.parse::<Chord>())
                .collect::<eyre::Result<_>>()?;
            ensure!(
                overrides.insert(id, keys).is_none(),
                "Duplicate override for {}",
                id.name()
            );
        }
        Self::build(overrides)
    }

    fn require_editable(id: ActionId) -> eyre::Result<()> {
        ensure!(
            id.editable(),
            "{} is owned by the shell and is read-only",
            id.name()
        );
        Ok(())
    }

    fn build(overrides: BTreeMap<ActionId, Vec<Chord>>) -> eyre::Result<Self> {
        let mut dispatch: BTreeMap<Chord, Vec<(Scope, ActionId)>> = BTreeMap::new();
        let mut bindings = BTreeMap::new();
        for spec in ACTIONS {
            let keys = if let Some(keys) = overrides.get(&spec.id) {
                keys.clone()
            } else {
                spec.defaults
                    .iter()
                    .map(|s| s.parse::<Chord>())
                    .collect::<eyre::Result<_>>()?
            };
            for key in &keys {
                ensure!(
                    !key.reserved_for_clipboard(),
                    "{key} is reserved for the system clipboard. Choose another shortcut"
                );
                let entries = dispatch.entry(*key).or_default();
                if let Some((_, previous)) =
                    entries.iter().find(|(scope, _)| scope.overlaps(spec.scope))
                {
                    bail!(
                        "Conflict: {key} is assigned to {} and {} in overlapping contexts",
                        previous.name(),
                        spec.name
                    );
                }
                entries.push((spec.scope, spec.id));
            }
            bindings.insert(spec.id, keys);
        }
        Ok(Self {
            overrides,
            bindings,
            dispatch,
        })
    }

    #[must_use]
    pub fn resolve(&self, key: Chord, context: HotkeyContext) -> Option<ActionId> {
        self.dispatch
            .get(&key)?
            .iter()
            .find(|(scope, _)| scope.matches(context))
            .map(|(_, id)| *id)
    }

    #[must_use]
    pub fn keys(&self, id: ActionId) -> &[Chord] {
        &self.bindings[&id]
    }

    #[must_use]
    pub fn shortcut(&self, id: ActionId) -> String {
        Self::format_keys(self.keys(id)).join(" / ")
    }

    #[must_use]
    pub fn is_overridden(&self, id: ActionId) -> bool {
        self.overrides.contains_key(&id)
    }

    fn format_keys(keys: &[Chord]) -> Vec<String> {
        keys.iter().map(ToString::to_string).collect()
    }

    #[must_use]
    pub fn file(&self) -> HotkeyFile {
        HotkeyFile {
            schema_version: 1,
            overrides: self
                .overrides
                .iter()
                .map(|(&id, keys)| Override {
                    action: id.name().to_owned(),
                    keys: Self::format_keys(keys),
                })
                .collect(),
        }
    }

    #[must_use]
    pub fn actions(&self) -> Vec<ActionInfo> {
        ACTIONS
            .iter()
            .map(|spec| {
                let (category, label) = spec.id.display();
                let origin = if !spec.id.editable() {
                    "shell"
                } else if self.is_overridden(spec.id) {
                    "user"
                } else {
                    "default"
                };
                ActionInfo {
                    action: spec.name.to_owned(),
                    label: label.to_owned(),
                    category: category.to_owned(),
                    when: spec.scope.label().to_owned(),
                    editable: spec.id.editable(),
                    origin: origin.to_owned(),
                    keys: Self::format_keys(self.keys(spec.id)),
                }
            })
            .collect()
    }

    /// Preview or apply the same operation in either frontend. Empty replaces all defaults.
    /// # Errors
    /// Rejects edits to fixed shell bindings, stale key selections, duplicates and conflicts.
    pub fn edited(&self, edit: HotkeyEdit) -> eyre::Result<Self> {
        use HotkeyEdit as Edit;
        let mut overrides = self.overrides.clone();
        let id = match edit {
            Edit::Set(id, _)
            | Edit::Add(id, _)
            | Edit::Change(id, _, _)
            | Edit::Remove(id, _)
            | Edit::Reset(Some(id)) => id,
            Edit::Reset(None) => return Ok(Self::default()),
        };
        Self::require_editable(id)?;
        let mut keys = self.keys(id).to_vec();
        match edit {
            Edit::Set(_, key) => keys = vec![key],
            Edit::Add(_, key) => keys.push(key),
            Edit::Change(_, old, _) | Edit::Remove(_, Some(old)) => {
                let index = keys
                    .iter()
                    .position(|k| *k == old)
                    .ok_or_else(|| eyre!("{} has no binding {old}", id.name()))?;
                if let Edit::Change(_, _, new) = edit {
                    keys[index] = new;
                } else {
                    keys.remove(index);
                }
            }
            Edit::Remove(_, None) => keys.clear(),
            Edit::Reset(_) => {
                overrides.remove(&id);
                return Self::build(overrides);
            }
        }
        overrides.insert(id, keys);
        Self::build(overrides)
    }
}
