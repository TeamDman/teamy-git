use crate::domain::FolderPair;
use crate::domain::JarPair;
use crate::domain::ReviewSource;
use crate::domain::SessionId;
use std::collections::BTreeMap;
use std::path::Path;

/// Display generated IDs in tooltips. A user-supplied name stays visible.
#[derive(Clone, Debug)]
pub(super) struct ReviewLabel {
    pub title: String,
    pub detail: String,
    pub button: String,
}

impl ReviewLabel {
    pub fn new(id: &SessionId, source: &ReviewSource) -> Self {
        let token = Self::generated_token(id);
        let mut detail = Self::short_id(id);
        let title = if let Some(pair) = &source.jars {
            let (a, b) = pair.names();
            if let Some(target) = &pair.target {
                detail = format!("JAR   ·   {} changes   ·   {a} → {b}", pair.counts.total());
                target.clone()
            } else {
                detail = format!("JAR   ·   {} changes   ·   {detail}", pair.counts.total());
                format!("{a} → {b}")
            }
        } else if let Some(pair) = &source.folders {
            if token.is_some()
                && let Some((name, parents)) = Self::shared_folder(pair)
            {
                detail = parents;
                name
            } else {
                let path = Path::new(&pair.head);
                let parts: Vec<_> = path
                    .components()
                    .rev()
                    .take(3)
                    .map(|c| c.as_os_str().to_string_lossy())
                    .collect();
                parts.into_iter().rev().collect::<Vec<_>>().join("/")
            }
        } else {
            let repo = source.repository_name();
            match source.pr_number {
                Some(n) => format!("{repo}   #{n}"),
                None => repo,
            }
        };
        if let Some(pin) = source.folders.as_ref().and_then(|p| p.base_git.as_ref()) {
            detail = format!("{}   ·   {}", pin.revision, pin.commit.short());
        }
        let button = if token.is_some() {
            title.clone()
        } else {
            id.to_string()
        };
        Self {
            title,
            detail,
            button,
        }
    }

    pub fn jar_tip(pair: &JarPair) -> String {
        let left = &pair.inventory.base;
        let right = &pair.inventory.head;
        format!(
            "Base   ·   {} entries\n{}\nSHA-256 {}\n\nHead   ·   {} entries\n{}\nSHA-256 {}",
            left.entries, pair.base, left.sha256, right.entries, pair.head, right.sha256
        )
    }
    pub fn folder_tip(pair: &FolderPair) -> String {
        if let Some(pin) = &pair.base_git {
            let directory = pin.prefix.as_ref().map_or("Whole tree", |p| p.as_str());
            format!(
                "{}\n{}   ·   {}\n{}\n→ {}",
                pair.base, pin.revision, pin.commit, directory, pair.head
            )
        } else {
            format!("{}\n{}", pair.base, pair.head)
        }
    }

    fn shared_folder(pair: &FolderPair) -> Option<(String, String)> {
        let mut base = Path::new(&pair.base);
        let mut head = Path::new(&pair.head);
        let mut name = head.file_name()?.to_str()?.to_owned();
        if base.file_name()? != name.as_str() {
            return None;
        }
        base = base.parent()?;
        head = head.parent()?;
        if name == "src" && base.file_name()? == head.file_name()? {
            name = format!("{}/src", head.file_name()?.to_str()?);
            base = base.parent()?;
            head = head.parent()?;
        }
        let from = base.file_name()?.to_str()?;
        let to = head.file_name()?.to_str()?;
        (from != to).then(|| (name, format!("{from} → {to}")))
    }

    fn generated_token(id: &SessionId) -> Option<&str> {
        let raw = id.as_str();
        let (token, length) = if let Some(token) = raw.strip_prefix("sess-") {
            (token, 32)
        } else {
            (raw.strip_prefix("batch-")?.rsplit_once('-')?.1, 40)
        };
        (token.len() == length && token.bytes().all(|c| c.is_ascii_hexdigit())).then_some(token)
    }

    pub fn short_id(id: &SessionId) -> String {
        Self::generated_token(id)
            .map_or_else(|| id.to_string(), |token| format!("Review {token:.8}"))
    }

    pub fn distinguish(labels: &mut BTreeMap<SessionId, Self>) {
        let mut counts = BTreeMap::new();
        for label in labels.values() {
            *counts.entry(label.button.clone()).or_insert(0usize) += 1;
        }
        for (id, label) in labels.iter_mut() {
            if counts[&label.button] > 1
                && let Some(token) = Self::generated_token(id)
            {
                label.button = format!("{}  ·  {:.8}", label.button, token);
            }
        }
    }

    pub fn matches(&self, query: &str, id: &SessionId, source: &ReviewSource) -> bool {
        if query.trim().is_empty() {
            return true;
        }
        let mut text = format!("{} {} {id}", self.title, self.detail);
        if let Some(jars) = &source.jars {
            text.push(' ');
            text.push_str(&Self::jar_tip(jars));
        }
        if let Some(paths) = &source.folders {
            text.push(' ');
            text.push_str(&paths.base);
            text.push(' ');
            text.push_str(&paths.head);
            if let Some(pin) = &paths.base_git {
                text.push(' ');
                text.push_str(pin.commit.as_str());
                if let Some(path) = &pin.prefix {
                    text.push(' ');
                    text.push_str(path.as_str());
                }
            }
        }
        let text = text.to_lowercase().replace('\\', "/");
        query
            .split_whitespace()
            .all(|word| text.contains(&word.to_lowercase().replace('\\', "/")))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn review() -> ReviewSource {
        ReviewSource {
            repo_path: "private".to_owned(),
            remote_url: None,
            pr_number: None,
            jars: None,
            folders: Some(FolderPair {
                base_git: None,
                base: "inputs/old/mc-1.20.1/src".to_owned(),
                head: "inputs/dev/mc-1.20.1/src".to_owned(),
            }),
        }
    }
    #[test]
    fn versions_are_named_by_key_and_only_ambiguous_buttons_need_a_suffix() {
        let id = |digit: &str| {
            SessionId::parse(format!("batch-mc-1-20-1-{}", digit.repeat(40))).unwrap()
        };
        let a = id("a");
        let b = id("b");
        let name = ReviewLabel::new(&a, &review());
        assert_eq!(name.title, "mc-1.20.1/src");
        assert_eq!(name.detail, "old → dev");
        assert_eq!(name.button, name.title);
        assert!(name.matches("dev SRC 20.1", &a, &review()));
        assert!(name.matches(a.as_str(), &a, &review()));
        assert!(name.matches(r"old\mc-1.20", &a, &review()));
        let mut labels = BTreeMap::from([
            (a.clone(), name),
            (b.clone(), ReviewLabel::new(&b, &review())),
        ]);
        ReviewLabel::distinguish(&mut labels);
        assert_ne!(labels[&a].button, labels[&b].button);
        assert!(labels[&a].button.ends_with("aaaaaaaa"));
    }

    #[test]
    fn manually_named_reviews_keep_their_names() {
        for name in ["my-review", "batch-local", "sess-example"] {
            let id = SessionId::parse(name).unwrap();
            let label = ReviewLabel::new(&id, &review());
            assert_eq!(label.button, name);
            assert_eq!(label.detail, name);
            assert_eq!(label.title, "dev/mc-1.20.1/src");
        }
    }
}
