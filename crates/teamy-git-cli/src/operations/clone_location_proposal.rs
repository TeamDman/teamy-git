//! Ported from TeamDman/locate-git-projects-on-my-computer (MPL-2.0).
use facet::Facet;
use std::fmt::Write;
use std::path::Component;
use std::path::Path;

#[derive(Facet, Debug)]
pub struct CloneLocationProposal {
    pub version: u32,
    pub kind: String,
    pub repo_url: String,
    pub url_provenance: String,
    pub clone_root: String,
    pub destination: String,
    pub destination_components: Vec<String>,
    pub visibility: String,
    pub source_existence: String,
    pub destination_existence: String,
    pub target_tool_path_compatibility: String,
    pub executable_version: String,
    pub executable_revision: String,
}

impl CloneLocationProposal {
    /// # Errors
    /// Returns an error for unsafe/unsupported URLs, roots or encoded path components.
    pub fn propose(
        repo_url: &str,
        clone_root: &str,
        version: &str,
        revision: &str,
    ) -> eyre::Result<Self> {
        let root = Path::new(clone_root);
        eyre::ensure!(root.is_absolute(), "--clone-root must be absolute");
        eyre::ensure!(
            !clone_root.chars().any(char::is_control)
                && !root
                    .components()
                    .any(|component| matches!(component, Component::ParentDir)),
            "--clone-root must not contain control characters or parent traversal"
        );
        let (host, path) = repository_location(repo_url)?;
        let mut components = vec![encode_component(host)?];
        let segments = path.split('/').collect::<Vec<_>>();
        eyre::ensure!(
            segments.len() >= 2,
            "repository URL must contain a namespace and project"
        );
        for (index, segment) in segments.iter().enumerate() {
            let decoded = decode_segment(segment)?;
            let decoded = if index + 1 == segments.len() {
                decoded.strip_suffix(".git").unwrap_or(&decoded)
            } else {
                &decoded
            };
            components.push(encode_component(decoded)?);
        }
        let destination = components
            .iter()
            .fold(root.to_path_buf(), |path, segment| path.join(segment));
        Ok(Self {
            version: 1,
            kind: "clone_location_proposal".to_owned(),
            repo_url: repo_url.to_owned(),
            url_provenance: "explicit_operator_input_unverified".to_owned(),
            clone_root: clone_root.to_owned(),
            destination: destination.to_string_lossy().into_owned(),
            destination_components: components,
            visibility: "unknown".to_owned(),
            source_existence: "unknown_not_queried".to_owned(),
            destination_existence: "unknown_not_checked".to_owned(),
            target_tool_path_compatibility: "unknown_not_checked".to_owned(),
            executable_version: version.to_owned(),
            executable_revision: revision.to_owned(),
        })
    }
}

fn repository_location(url: &str) -> eyre::Result<(&str, &str)> {
    eyre::ensure!(
        !url.chars().any(char::is_control) && !url.contains(['?', '#', '\\']),
        "repository URL must not contain control characters, query, fragment or backslash"
    );
    let location = if let Some(location) = url.strip_prefix("https://") {
        location
    } else if let Some(location) = url.strip_prefix("ssh://git@") {
        location
    } else if let Some(location) = url.strip_prefix("git@") {
        let (host, path) = location
            .split_once(':')
            .ok_or_else(|| eyre::eyre!("expected git@host:namespace/project"))?;
        validate_host(host)?;
        return Ok((host, path));
    } else {
        eyre::bail!(
            "supported repository URL forms are https://host/namespace/project, ssh://git@host/namespace/project and git@host:namespace/project"
        );
    };
    let (host, path) = location
        .split_once('/')
        .ok_or_else(|| eyre::eyre!("repository URL needs a path"))?;
    validate_host(host)?;
    Ok((host, path))
}

fn validate_host(host: &str) -> eyre::Result<()> {
    let name = if let Some((name, port)) = host.split_once(':') {
        eyre::ensure!(
            port.bytes().all(|b| b.is_ascii_digit()) && port.parse::<u16>().is_ok_and(|p| p != 0),
            "invalid repository port"
        );
        name
    } else {
        host
    };
    eyre::ensure!(
        name.split('.').all(|part| {
            !part.is_empty()
                && !part.starts_with('-')
                && !part.ends_with('-')
                && part
                    .bytes()
                    .all(|byte| byte.is_ascii_alphanumeric() || byte == b'-')
        }),
        "URL host must be a plain hostname with optional port, without credentials"
    );
    Ok(())
}

fn decode_segment(segment: &str) -> eyre::Result<String> {
    let mut bytes = Vec::new();
    let mut input = segment.as_bytes().iter().copied();
    while let Some(byte) = input.next() {
        if byte == b'%' {
            let high = input.next().and_then(|byte| char::from(byte).to_digit(16));
            let low = input.next().and_then(|byte| char::from(byte).to_digit(16));
            let value = high
                .zip(low)
                .ok_or_else(|| eyre::eyre!("invalid percent encoding in URL segment"))?;
            bytes.push(u8::try_from(value.0 * 16 + value.1)?);
        } else {
            bytes.push(byte);
        }
    }
    Ok(String::from_utf8(bytes)?)
}

fn encode_component(value: &str) -> eyre::Result<String> {
    eyre::ensure!(
        !value.is_empty()
            && value != "."
            && value != ".."
            && !value.contains(['/', '\\'])
            && !value.chars().any(char::is_control),
        "URL segment must be nonempty and must not contain traversal, separators or control characters"
    );
    let stem = value
        .split('.')
        .next()
        .unwrap_or(value)
        .to_ascii_uppercase();
    let reserved = matches!(stem.as_str(), "CON" | "PRN" | "AUX" | "NUL")
        || ["COM", "LPT"].iter().any(|prefix| {
            stem.strip_prefix(prefix).is_some_and(|suffix| {
                matches!(suffix, "1" | "2" | "3" | "4" | "5" | "6" | "7" | "8" | "9")
            })
        });
    let mut result = String::new();
    for (index, byte) in value.bytes().enumerate() {
        let plain = byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_' | b'.');
        if plain && !(reserved && index == 0) && !(index + 1 == value.len() && byte == b'.') {
            result.push(char::from(byte));
        } else {
            write!(result, "%{byte:02X}")?;
        }
    }
    eyre::ensure!(
        result.len() <= 255,
        "encoded destination component exceeds 255 bytes"
    );
    Ok(result)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::env;
    fn proposal(url: &str) -> eyre::Result<CloneLocationProposal> {
        let root = env::current_dir()?.join("fixture-clones");
        CloneLocationProposal::propose(url, &root.to_string_lossy(), "0.0.1", "abcdef0")
    }

    #[test]
    fn emits_only_a_proposal_with_explicit_unknowns() {
        let report = proposal("https://github.com/example/project.git").expect("proposal");
        assert_eq!(
            report.destination_components,
            ["github.com", "example", "project"]
        );
        assert_eq!(report.visibility, "unknown");
        assert_eq!(report.destination_existence, "unknown_not_checked");
        assert_eq!(report.version, 1);
        proposal("git@github.com:example/project.git").expect("SSH proposal");
    }

    #[test]
    fn rejects_credentials_traversal_encoded_separators_and_controls() {
        for url in [
            "https://token@github.com/example/project",
            "https://github.com/example/%2e%2e",
            "https://example.invalid:abc/example/project",
            "https://example.invalid:123:800/example/project",
            "https://example..invalid/example/project",
            "https://github.com/example/a%2Fb",
            "https://github.com/example/a%5Cb",
            "https://github.com/example/a%00b",
            "https://github.com/example/project?token=secret",
        ] {
            let _ = proposal(url).unwrap_err();
        }
    }

    #[test]
    fn encodes_windows_reserved_names_without_literal_percent_collisions() {
        assert_eq!(encode_component("CON.txt").expect("encode"), "%43ON.txt");
        assert_eq!(
            encode_component("%43ON.txt").expect("encode"),
            "%2543ON.txt"
        );
        assert_eq!(encode_component("name.").expect("encode"), "name%2E");
    }
}
