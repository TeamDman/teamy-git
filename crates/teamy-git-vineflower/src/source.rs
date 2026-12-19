use crate::JavaFile;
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

    pub(super) fn decode(self, stdout: &[u8]) -> Result<(JavaFile, SourceRecord)> {
        let (console, diagnostics) = split_diagnostics(str::from_utf8(stdout)?)?;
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
        let java = JavaFile::parse(body, self.name)?;
        let record = SourceRecord {
            class_name: self.name.to_owned(),
            class_sha256: digest(self.bytes),
            java_sha256: digest(java.text.as_bytes()),
            java_bytes: java.text.len(),
            diagnostics,
        };
        Ok((java, record))
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Facet)]
pub struct SourceRecord {
    pub class_name: String,
    pub class_sha256: String,
    /// SHA-256 of the full generated Java, before any method selection.
    pub java_sha256: String,
    pub java_bytes: usize,
    #[facet(default,skip_serializing_if=Vec::is_empty)]
    pub diagnostics: Vec<String>,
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
    pub base: Option<JavaFile>,
    pub head: Option<JavaFile>,
    pub provenance: VineflowerProvenance,
}

// Isolated classes can lack an enum switch helper. Vineflower still emits
// Java and a token map, with this specific diagnostic preceding the header.
// Keep it with its side. Other errors and missing files remain failures.
fn split_diagnostics(mut output: &str) -> Result<(&str, Vec<String>)> {
    let mut diagnostics = Vec::new();
    while output.starts_with("ERROR: Unable to simplify switch on enum:") {
        let (line, rest) = output
            .split_once('\n')
            .ok_or_else(|| eyre::eyre!("Vineflower returned no Java."))?;
        let line = line.trim_end();
        ensure!(
            line.len() <= 1024 && !line.chars().any(char::is_control),
            "Invalid Vineflower diagnostic."
        );
        if !diagnostics.iter().any(|d| d == line) {
            ensure!(diagnostics.len() < 8, "Too many Vineflower diagnostics.");
            diagnostics.push(line.to_owned());
        }
        output = rest;
    }
    Ok((output, diagnostics))
}
