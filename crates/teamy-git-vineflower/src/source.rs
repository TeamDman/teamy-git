use crate::digest;
use eyre::Result;
use eyre::ensure;
use facet::Facet;

#[derive(Clone, Copy, Debug)]
pub struct ClassInput<'a> {
    /// Internal name from the parsed class header. Never used as a file name.
    pub name: &'a str,
    pub bytes: &'a [u8],
}

impl ClassInput<'_> {
    pub(super) fn validate(self) -> Result<()> {
        ensure!(
            self.bytes.len() <= 1024 * 1024,
            "Source view supports classes up to 1 MiB."
        );
        ensure!(
            self.bytes.starts_with(&[0xca, 0xfe, 0xba, 0xbe]),
            "Choose a JVM class."
        );
        ensure!(
            !self.name.is_empty() && !self.name.chars().any(char::is_control),
            "Invalid internal class name."
        );
        Ok(())
    }

    pub(super) fn decode(self, stdout: &[u8]) -> Result<(String, SourceRecord)> {
        let console = str::from_utf8(stdout)?;
        let (header, body) = console
            .split_once('\n')
            .ok_or_else(|| eyre::eyre!("Vineflower returned no Java file."))?;
        let expected = self.name.rsplit('/').next().unwrap_or_default();
        ensure!(
            header.trim_end() == format!("==== {expected}.java ===="),
            "Vineflower did not return the selected class."
        );
        ensure!(
            !body.trim().is_empty()
                && body.trim_end() != "null"
                && !body.contains('\0')
                && !body.lines().any(|line| line.starts_with("==== ")
                    || line.starts_with("ERROR:")
                    || line
                        .trim_start()
                        .starts_with("// $VF: Couldn't be decompiled")),
            "Vineflower returned incomplete Java. Inspect the original bytecode."
        );
        ensure!(
            body.lines().count() <= 32_768,
            "Vineflower output exceeds the source line limit."
        );
        let mut text = body.trim_end_matches(['\r', '\n']).replace("\r\n", "\n");
        text.push('\n');
        let record = SourceRecord {
            class_name: self.name.to_owned(),
            class_sha256: digest(self.bytes),
            java_sha256: digest(text.as_bytes()),
            java_bytes: text.len(),
        };
        Ok((text, record))
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Facet)]
pub struct SourceRecord {
    pub class_name: String,
    pub class_sha256: String,
    /// SHA-256 of the full generated Java, before any method selection.
    pub java_sha256: String,
    pub java_bytes: usize,
}

#[derive(Clone, Debug, PartialEq, Eq, Facet)]
pub struct VineflowerProvenance {
    pub version: String,
    pub provider_sha256: String,
    pub base: Option<SourceRecord>,
    pub head: Option<SourceRecord>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SourcePair {
    pub base: Option<String>,
    pub head: Option<String>,
    pub provenance: VineflowerProvenance,
}
