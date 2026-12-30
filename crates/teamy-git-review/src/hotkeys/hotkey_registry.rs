use super::ACTIONS;
use super::ActionId;
use super::HotkeyConflict;
use super::HotkeyContext;
use super::KeySequence;
use super::KeySequenceConflictKind;
use super::KeyStroke;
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
    Set(ActionId, KeySequence),
    Add(ActionId, KeySequence),
    Change(ActionId, KeySequence, KeySequence),
    Remove(ActionId, Option<KeySequence>),
    Reset(Option<ActionId>),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct HotkeyRegistry {
    overrides: BTreeMap<ActionId, Vec<KeySequence>>,
    bindings: BTreeMap<ActionId, Vec<KeySequence>>,
    dispatch: BTreeMap<KeySequence, Vec<(Scope, ActionId)>>,
    chord_prefixes: BTreeMap<KeyStroke, Vec<(Scope, ActionId, KeySequence)>>,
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
                .map(|s| s.parse::<KeySequence>())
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

    fn build(overrides: BTreeMap<ActionId, Vec<KeySequence>>) -> eyre::Result<Self> {
        let mut dispatch: BTreeMap<KeySequence, Vec<(Scope, ActionId)>> = BTreeMap::new();
        let mut chord_prefixes: BTreeMap<KeyStroke, Vec<(Scope, ActionId, KeySequence)>> =
            BTreeMap::new();
        let mut bindings = BTreeMap::new();
        for spec in ACTIONS {
            let keys = if let Some(keys) = overrides.get(&spec.id) {
                keys.clone()
            } else {
                spec.defaults
                    .iter()
                    .map(|s| s.parse::<KeySequence>())
                    .collect::<eyre::Result<_>>()?
            };
            for &key in &keys {
                if let Some(reserved) = key.reserved_for_clipboard() {
                    bail!(
                        "{reserved} is reserved for the system clipboard. Choose another shortcut"
                    );
                }
                if let Some(entries) = dispatch.get(&key)
                    && let Some((_, previous)) =
                        entries.iter().find(|(scope, _)| scope.overlaps(spec.scope))
                {
                    bail!(
                        "Conflict: {key} is assigned to {} and {} in overlapping contexts",
                        previous.name(),
                        spec.name
                    );
                }
                if key.is_chord() {
                    let prefix_key = KeySequence::single(key.first());
                    if let Some(entries) = dispatch.get(&prefix_key)
                        && let Some((_, previous)) =
                            entries.iter().find(|(scope, _)| scope.overlaps(spec.scope))
                    {
                        bail!(
                            "Conflict: chord {key} on {} is shadowed by {prefix_key} on {} in overlapping contexts",
                            spec.name,
                            previous.name()
                        );
                    }
                } else if let Some(entries) = chord_prefixes.get(&key.first())
                    && let Some((_, previous, existing_chord)) = entries
                        .iter()
                        .find(|(scope, _, _)| scope.overlaps(spec.scope))
                {
                    bail!(
                        "Conflict: {key} on {} shadows chord {existing_chord} on {} in overlapping contexts",
                        spec.name,
                        previous.name()
                    );
                }
                dispatch.entry(key).or_default().push((spec.scope, spec.id));
                if key.is_chord() {
                    chord_prefixes
                        .entry(key.first())
                        .or_default()
                        .push((spec.scope, spec.id, key));
                }
            }
            bindings.insert(spec.id, keys);
        }
        Ok(Self {
            overrides,
            bindings,
            dispatch,
            chord_prefixes,
        })
    }

    #[must_use]
    pub fn resolve(&self, sequence: KeySequence, context: HotkeyContext) -> Option<ActionId> {
        self.dispatch
            .get(&sequence)?
            .iter()
            .find(|(scope, _)| scope.matches(context))
            .map(|(_, id)| *id)
    }

    /// True when at least one two-stroke chord starting with `prefix` is active in `context`.
    #[must_use]
    pub fn has_chord_prefix(&self, prefix: KeyStroke, context: HotkeyContext) -> bool {
        self.chord_prefixes
            .get(&prefix)
            .is_some_and(|entries| entries.iter().any(|(scope, _, _)| scope.matches(context)))
    }

    /// Return all exact-duplicate and chord-prefix conflicts for assigning `candidate`
    /// to `action` (optionally replacing one existing sequence on `action`).
    #[must_use]
    pub fn conflicts_for(
        &self,
        action: ActionId,
        candidate: KeySequence,
        replacing: Option<KeySequence>,
    ) -> Vec<HotkeyConflict> {
        let target_scope = action.scope();
        let mut conflicts = Vec::new();
        for spec in ACTIONS {
            if !spec.scope.overlaps(target_scope) {
                continue;
            }
            for &existing_sequence in self.keys(spec.id) {
                if spec.id == action && replacing == Some(existing_sequence) {
                    continue;
                }
                if let Some(kind) = candidate.conflicts_with(existing_sequence) {
                    conflicts.push(HotkeyConflict {
                        kind,
                        existing_action: spec.id,
                        existing_sequence,
                        existing_scope: spec.scope,
                        candidate_sequence: candidate,
                    });
                }
            }
        }
        conflicts
    }

    /// Check whether a single sequence matches any exact duplicate or prefix shadow.
    #[must_use]
    pub fn conflict_kind(
        &self,
        action: ActionId,
        candidate: KeySequence,
        replacing: Option<KeySequence>,
    ) -> Option<KeySequenceConflictKind> {
        self.conflicts_for(action, candidate, replacing)
            .first()
            .map(|conflict| conflict.kind)
    }

    #[must_use]
    pub fn keys(&self, id: ActionId) -> &[KeySequence] {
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

    fn format_keys(keys: &[KeySequence]) -> Vec<String> {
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
