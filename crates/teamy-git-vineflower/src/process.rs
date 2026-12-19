//! A provider can block while either pipe is full. Drain both concurrently,
//! stop on overflow and always reap the child before joining the readers.
use eyre::Result;
use eyre::WrapErr;
use eyre::ensure;
use eyre::eyre;
use std::io::Read;
#[cfg(windows)]
use std::os::windows::process::CommandExt;
use std::process::Child;
use std::process::Command;
use std::process::ExitStatus;
use std::process::Stdio;
use std::sync::atomic::AtomicBool;
use std::sync::atomic::Ordering;
use std::thread;
use std::time::Duration;
use std::time::Instant;
use teamy_cancellation::CancellationScope;

// Includes the token map. Java itself has a separate 1 MiB cap.
const OUTPUT_LIMIT: usize = 2 * 1024 * 1024;
const ERROR_LIMIT: usize = 64 * 1024;

struct Worker(Child);

impl Drop for Worker {
    fn drop(&mut self) {
        // Child::kill is a no-op when try_wait observed an exit.
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

fn read(mut pipe: impl Read, limit: usize, overflow: &AtomicBool) -> Result<Vec<u8>> {
    let mut bytes = Vec::new();
    (&mut pipe).take(limit as u64 + 1).read_to_end(&mut bytes)?;
    if bytes.len() > limit {
        overflow.store(true, Ordering::Release);
        eyre::bail!("Vineflower output limit exceeded.");
    }
    Ok(bytes)
}

fn wait(
    child: &mut Child,
    deadline: Instant,
    cancel: &CancellationScope,
    overflow: &AtomicBool,
) -> Result<ExitStatus> {
    loop {
        cancel.bail_if_cancelled()?;
        ensure!(
            !overflow.load(Ordering::Acquire),
            "Vineflower output limit exceeded."
        );
        ensure!(
            Instant::now() < deadline,
            "Vineflower timed out. Inspect bytecode or raw bytes."
        );
        if let Some(status) = child.try_wait()? {
            return Ok(status);
        }
        thread::sleep(Duration::from_millis(10));
    }
}

pub(super) fn run(
    mut command: Command,
    deadline: Instant,
    cancel: &CancellationScope,
) -> Result<Vec<u8>> {
    cancel.bail_if_cancelled()?;
    ensure!(
        Instant::now() < deadline,
        "Vineflower timed out before the next class."
    );
    command
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    #[cfg(windows)]
    command.creation_flags(0x0800_0000); // CREATE_NO_WINDOW
    let overflow = AtomicBool::new(false);
    thread::scope(|scope| {
        // Keep this guard inside the scope so errors kill the child before
        // the runtime waits for a reader that could be blocked at EOF.
        let mut worker = Worker(
            command
                .spawn()
                .wrap_err("Could not launch Java for Vineflower")?,
        );
        let out = worker
            .0
            .stdout
            .take()
            .ok_or_else(|| eyre!("No Java stdout"))?;
        let err = worker
            .0
            .stderr
            .take()
            .ok_or_else(|| eyre!("No Java stderr"))?;
        let output =
            thread::Builder::new().spawn_scoped(scope, || read(out, OUTPUT_LIMIT, &overflow))?;
        let errors =
            thread::Builder::new().spawn_scoped(scope, || read(err, ERROR_LIMIT, &overflow))?;
        let status = wait(&mut worker.0, deadline, cancel, &overflow)?;
        let bytes = output
            .join()
            .map_err(|_panic| eyre!("Cannot read Vineflower output"))??;
        let errors = errors
            .join()
            .map_err(|_panic| eyre!("Cannot read Java diagnostics"))??;
        cancel.bail_if_cancelled()?;
        ensure!(
            status.success(),
            "Vineflower failed ({status}). Check the Java runtime or inspect bytecode."
        );
        ensure!(
            errors.is_empty(),
            "Vineflower reported an error. Inspect bytecode or raw bytes."
        );
        Ok(bytes)
    })
}

#[cfg(test)]
mod tests;
