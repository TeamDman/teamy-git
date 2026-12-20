use std::path::is_separator;

/// Show the two distinguishing parts once and keep the common target separate.
#[derive(Debug, PartialEq, Eq)]
pub(super) struct ComparisonNames {
    pub base: String,
    pub head: String,
    pub target: String,
}

impl ComparisonNames {
    pub(super) fn paths(base: &str, head: &str) -> Self {
        fn parts(path: &str) -> Vec<&str> {
            path.strip_prefix(r"\\?\")
                .unwrap_or(path)
                .split(is_separator)
                .filter(|part| !part.is_empty() && *part != ".")
                .collect()
        }
        let left = parts(base);
        let right = parts(head);
        let prefix = left.iter().zip(&right).take_while(|(a, b)| a == b).count();
        if prefix == left.len() && prefix == right.len() {
            let name = left.last().copied().unwrap_or(".");
            return Self {
                base: name.into(),
                head: name.into(),
                target: String::new(),
            };
        }
        let left = &left[prefix..];
        let right = &right[prefix..];
        let count = left
            .iter()
            .rev()
            .zip(right.iter().rev())
            .take_while(|(a, b)| a == b)
            .count();
        let label = |path: &[&str]| {
            let path = &path[..path.len() - count];
            if path.is_empty() {
                ".".into()
            } else {
                path.join("/")
            }
        };
        let common = &right[right.len() - count..];
        let target = if common.len() > 3 {
            format!("{}/…/{}", common[0], common[count - 1])
        } else {
            common.join("/")
        };
        Self {
            base: label(left),
            head: label(right),
            target,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keeps_target_and_leaf_after_removing_a_shared_directory_chain() {
        let names = ComparisonNames::paths(
            "projects/release/mc-1.19.2/src/main/resources/programs",
            "projects/dev/mc-1.19.2/src/main/resources/programs",
        );
        assert_eq!(names.base, "release");
        assert_eq!(names.head, "dev");
        assert_eq!(names.target, "mc-1.19.2/…/programs");
        let jar = ComparisonNames::paths("versions/4.34/a.jar", "versions/4.35/a.jar");
        assert_eq!(jar.base, "4.34");
        assert_eq!(jar.head, "4.35");
        assert_eq!(jar.target, "a.jar");
    }

    #[test]
    fn never_strips_partial_components_or_confuses_a_parent_with_its_child() {
        let names = ComparisonNames::paths("x/rel", "x/release");
        assert_eq!(names.base, "rel");
        assert_eq!(names.head, "release");
        assert_eq!(names.target, "");
        let nested = ComparisonNames::paths("x/source", "x/source/generated");
        assert_eq!(nested.base, ".");
        assert_eq!(nested.head, "generated");
        let same = ComparisonNames::paths("x/source", "x/source");
        assert_eq!(same.base, same.head);
        assert_eq!(same.base, "source");
    }
}
