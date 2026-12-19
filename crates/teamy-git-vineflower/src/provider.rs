use crate::ClassInput;
use crate::JavaFile;
use crate::SourcePair;
use crate::SourceRecord;
use crate::VineflowerProvenance;
use crate::digest;
use crate::process;
use eyre::Result;
use eyre::WrapErr;
use eyre::ensure;
use eyre::eyre;
use std::env;
use std::env::consts::EXE_SUFFIX;
use std::fs;
use std::fs::File;
use std::io::Read;
use std::path::Path;
use std::path::PathBuf;
use std::path::absolute;
use std::process::Command;
use std::time::Duration;
use std::time::Instant;
use teamy_cancellation::CancellationScope;
use tempfile::Builder;

const VERSION: &str = "1.12.0";
const TOOL_BYTES: u64 = 1_633_863;
// org.vineflower:vineflower:1.12.0, cross-checked with SFM's toolchain lock.
const SHA256: &str = "1dfcfe974395734fa467ce620661c7623d05ba83670de0529b1fbd63ff548b9d";
const TIMEOUT: Duration = Duration::from_secs(12);

#[derive(Debug, Clone)]
pub struct Provider {
    java: PathBuf,
    tool: PathBuf,
}

impl Provider {
    /// Read only explicit process configuration. No PATH or working directory search.
    /// # Errors
    /// Returns configuration errors for a missing provider or runtime.
    pub fn from_env() -> Result<Self> {
        let tool = env::var_os("TEAMY_GIT_VINEFLOWER")
            .ok_or_else(|| eyre!("To view Java, set TEAMY_GIT_VINEFLOWER to the absolute path of vineflower-{VERSION}.jar."))?;
        let java = env::var_os("TEAMY_GIT_JAVA")
            .map(PathBuf::from)
            .or_else(|| {
                env::var_os("JAVA_HOME").map(|root| {
                    PathBuf::from(root)
                        .join("bin")
                        .join(format!("java{EXE_SUFFIX}"))
                })
            })
            .ok_or_else(|| {
                eyre!("Set TEAMY_GIT_JAVA to an absolute Java executable or set JAVA_HOME.")
            })?;
        Self::new(java, PathBuf::from(tool))
    }

    /// # Errors
    /// Rejects relative paths and non-Java runtime names.
    pub fn new(java: PathBuf, tool: PathBuf) -> Result<Self> {
        ensure!(
            java.is_absolute() && tool.is_absolute(),
            "Use absolute paths to Java and Vineflower."
        );
        let name = format!("java{EXE_SUFFIX}");
        ensure!(
            java.file_name()
                .is_some_and(|n| n.eq_ignore_ascii_case(&name)),
            "Choose the Java runtime executable ({name})."
        );
        Ok(Self { java, tool })
    }

    fn verified_tool(&self) -> Result<Vec<u8>> {
        let file = File::open(&self.tool).wrap_err("Cannot open configured Vineflower provider")?;
        let meta = file.metadata()?;
        ensure!(
            meta.is_file() && meta.len() == TOOL_BYTES,
            "Use the unmodified vineflower-{VERSION}.jar from Maven Central."
        );
        let mut bytes = Vec::new();
        file.take(TOOL_BYTES + 1).read_to_end(&mut bytes)?;
        ensure!(
            digest(&bytes) == SHA256,
            "Vineflower checksum mismatch. Use the unmodified vineflower-{VERSION}.jar."
        );
        Ok(bytes)
    }

    /// Generate source for a single selected class pair only. The caller supplies a
    /// private scratch root, never a source checkout or an archive's parent directory.
    /// # Errors
    /// Rejects unverifiable providers, limits, failed processes and incomplete Java.
    pub fn decompile(
        &self,
        scratch: &Path,
        base: Option<ClassInput<'_>>,
        head: Option<ClassInput<'_>>,
        cancel: &CancellationScope,
    ) -> Result<SourcePair> {
        let deadline = Instant::now() + TIMEOUT;
        cancel.bail_if_cancelled()?;
        ensure!(base.is_some() || head.is_some(), "No class selected.");
        for input in [base, head].into_iter().flatten() {
            input.validate()?;
        }
        let verified = self.verified_tool()?;
        ensure!(
            self.java.is_file(),
            "The configured Java executable is missing."
        );
        let root = absolute(scratch)?;
        let dir = Builder::new().prefix("java-view-").tempdir_in(root)?;
        // Always run the bytes we verified, including when the configured path
        // was replaced after opening it. The inputs are never on the classpath.
        fs::write(dir.path().join("provider.jar"), verified)?;
        let side = |input: ClassInput<'_>| self.one(dir.path(), input, deadline, cancel);
        let (base, before) = base.map(side).transpose()?.unzip();
        let (head, after) = head.map(side).transpose()?.unzip();
        dir.close()
            .wrap_err("Could not release the temporary Java files")?;
        cancel.bail_if_cancelled()?;
        Ok(SourcePair {
            base,
            head,
            provenance: VineflowerProvenance {
                version: VERSION.to_string(),
                provider_sha256: SHA256.to_string(),
                base: before,
                head: after,
            },
        })
    }

    fn one(
        &self,
        dir: &Path,
        input: ClassInput<'_>,
        deadline: Instant,
        cancel: &CancellationScope,
    ) -> Result<(JavaFile, SourceRecord)> {
        cancel.bail_if_cancelled()?;
        fs::write(dir.join("input.class"), input.bytes)?;
        let output = process::run(self.command(dir), deadline, cancel)?;
        input.decode(&output)
    }

    fn command(&self, dir: &Path) -> Command {
        let mut cmd = Command::new(&self.java);
        // No Java option variables, external plugins, user classpath or project
        // configuration. No destination argument means stdout only.
        cmd.current_dir(dir).env_clear();
        #[cfg(windows)]
        if let Some(root) = env::var_os("SystemRoot") {
            cmd.env("SystemRoot", root);
        }
        for key in ["TMP", "TEMP", "TMPDIR", "HOME", "USERPROFILE"] {
            cmd.env(key, dir);
        }
        cmd.args([
            "-XX:+IgnoreUnrecognizedVMOptions",
            "-XX:-UseBASE64Intrinsics",
            "-XX:-UsePerfData",
            "-XX:+DisableAttachMechanism",
            "-XX:ActiveProcessorCount=1",
            "-XX:+UseSerialGC",
            "-Xms16m",
            "-Xmx192m",
            "-XX:MaxMetaspaceSize=96m",
            "-XX:MaxDirectMemorySize=32m",
            "-XX:ReservedCodeCacheSize=32m",
            "-XX:+ExitOnOutOfMemoryError",
            "-Djava.awt.headless=true",
            "-Djava.io.tmpdir=.",
            "-Duser.home=.",
            "-Dfile.encoding=UTF-8",
            "-Dsun.stdout.encoding=UTF-8",
            "-Dsun.stderr.encoding=UTF-8",
            "-cp",
            "provider.jar",
            "org.jetbrains.java.decompiler.main.decompiler.ConsoleDecompiler",
            "--thread-count=1",
            "--dump-text-tokens=true",
            "--log-level=error",
            "-s",
            "input.class",
        ]);
        cmd
    }
}

#[cfg(test)]
mod tests;
