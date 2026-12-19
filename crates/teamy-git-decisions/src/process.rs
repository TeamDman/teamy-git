use eyre::ensure;
use std::env;
use std::io;
use std::path::Path;
use std::path::PathBuf;
use std::process::Stdio;
use std::time::Duration;
use tokio::io::AsyncReadExt;
use tokio::io::AsyncWriteExt;
use tokio::process::Command;
use tokio::time::timeout;

const LIMIT: u64 = 512 * 1024;
const ARGS: &[&str] = &[
    "--output-format",
    "json",
    "decide",
    "--no-daemon",
    "--provider",
    "native",
    "--device",
    "cpu",
    "--request",
    "-",
    "--log-filter",
    "warn",
];

/// Resolve explicitly instead of letting Windows search a checkout first.
fn executable() -> eyre::Result<PathBuf> {
    if let Some(path) = env::var_os("TEAMY_GIT_LLM_EXE") {
        let path = PathBuf::from(path);
        ensure!(
            usable(&path),
            "TEAMY_GIT_LLM_EXE must name an absolute local teamy-llm executable."
        );
        return Ok(path);
    }
    let name = format!("teamy-llm{}", env::consts::EXE_SUFFIX);
    let cwd = env::current_dir().ok().and_then(|p| p.canonicalize().ok());
    env::split_paths(&env::var_os("PATH").unwrap_or_default())
        .filter(|dir| dir.is_absolute())
        .map(|dir| dir.join(&name))
        .find(|candidate| {
            usable(candidate) && candidate.parent().and_then(|d| d.canonicalize().ok()) != cwd
        })
        .ok_or_else(|| {
            eyre::eyre!("Local suggestions need teamy-llm on PATH and its native Julia model.")
        })
}

fn usable(path: &Path) -> bool {
    if cfg!(windows)
        && path
            .extension()
            .is_none_or(|ext| !ext.eq_ignore_ascii_case("exe"))
    {
        return false;
    }
    path.is_absolute() && path.is_file()
}

pub(super) async fn run(input: String) -> eyre::Result<Vec<u8>> {
    let exe = executable()?;
    let mut cmd = Command::new(&exe);
    if let Some(bin) = exe.parent() {
        cmd.current_dir(bin);
    }
    #[cfg(windows)]
    cmd.creation_flags(0x0800_0000); // CREATE_NO_WINDOW
    let mut child = cmd
        .args(ARGS)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        // The tool may quote private source in diagnostics. Never forward it.
        .stderr(Stdio::null())
        .kill_on_drop(true)
        .spawn()
        .map_err(|_redacted| eyre::eyre!("Unable to start the local teamy-llm executable."))?;
    let mut stdin = child
        .stdin
        .take()
        .ok_or_else(|| eyre::eyre!("Cannot open the local model input."))?;
    let mut stdout = child
        .stdout
        .take()
        .ok_or_else(|| eyre::eyre!("Cannot read the local model output."))?
        .take(LIMIT + 1);
    let mut bytes = Vec::new();
    let send = async move {
        stdin.write_all(input.as_bytes()).await?;
        stdin.shutdown().await
    };
    let receive = async {
        let len = stdout.read_to_end(&mut bytes).await?;
        if len as u64 > LIMIT {
            return Err(io::ErrorKind::InvalidData.into());
        }
        Ok::<(), io::Error>(())
    };
    let status = timeout(Duration::from_secs(20), async {
        tokio::try_join!(send, receive, child.wait())
    })
    .await
    .map_err(|_redacted| eyre::eyre!("The local model did not respond in 20 seconds."))?
    .map_err(|_redacted| eyre::eyre!("Could not exchange data with the local model."))?
    .2;
    ensure!(
        status.success(),
        "Local decision failed. Check the native Julia model in teamy-llm and the size of the choices."
    );
    Ok(bytes)
}
