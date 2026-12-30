use super::TestInvocation;
use super::TestOutcome;
use super::TestOutputLine;
use super::TestOutputStream;
use eyre::WrapErr;
use eyre::eyre;
use std::io::BufRead;
use std::io::BufReader;
use std::io::Read;
#[cfg(windows)]
use std::os::windows::process::CommandExt;
use std::process::Child;
use std::process::Command;
use std::process::ExitStatus;
use std::process::Stdio;
use std::sync::mpsc;
use std::sync::mpsc::RecvTimeoutError;
use std::thread;
use std::time::Duration;
use std::time::Instant;
use teamy_cancellation::CancellationScope;

#[cfg(windows)]
const CREATE_NO_WINDOW: u32 = 0x0800_0000;

#[derive(Debug)]
pub(super) struct ProcessOutcome {
    pub status: TestOutcome,
    pub exit_code: Option<i32>,
    pub duration_ms: u64,
    pub output: Vec<TestOutputLine>,
}

struct ChildGuard {
    child: Child,
    reaped: bool,
}

impl ChildGuard {
    const fn new(child: Child) -> Self {
        Self {
            child,
            reaped: false,
        }
    }

    fn try_wait(&mut self) -> eyre::Result<Option<ExitStatus>> {
        let status = self.child.try_wait()?;
        if status.is_some() {
            self.reaped = true;
        }
        Ok(status)
    }

    fn terminate(&mut self) {
        if self.reaped {
            return;
        }
        kill_child_tree(&mut self.child);
        self.reaped = true;
    }
}

impl Drop for ChildGuard {
    fn drop(&mut self) {
        self.terminate();
    }
}

#[cfg(windows)]
fn kill_child_tree(child: &mut Child) {
    let pid = child.id().to_string();
    let mut killer = Command::new("taskkill");
    killer
        .args(["/F", "/T", "/PID", &pid])
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .creation_flags(CREATE_NO_WINDOW);
    if let Err(error) = killer.status() {
        tracing::debug!(%error, pid, "taskkill fallback failed while stopping test runner");
    }
    let _ = child.kill();
    let _ = child.wait();
}

#[cfg(not(windows))]
fn kill_child_tree(child: &mut Child) {
    let _ = child.kill();
    let _ = child.wait();
}

fn stream_pipe(mut reader: impl Read, stream: TestOutputStream, tx: &mpsc::Sender<TestOutputLine>) {
    let mut buffered = BufReader::new(&mut reader);
    let mut raw = Vec::new();
    loop {
        raw.clear();
        match buffered.read_until(b'\n', &mut raw) {
            Ok(0) => break,
            Ok(_) => {
                while matches!(raw.last(), Some(b'\n' | b'\r')) {
                    raw.pop();
                }
                let text = String::from_utf8_lossy(&raw).into_owned();
                if tx.send(TestOutputLine { stream, text }).is_err() {
                    break;
                }
            }
            Err(error) => {
                tracing::debug!(%error, ?stream, "Stopped reading test runner output pipe");
                break;
            }
        }
    }
}

/// Spawn and stream a command with cooperative cancellation and Windows `CREATE_NO_WINDOW`.
///
/// # Errors
/// Returns an error if the process fails to spawn or cannot be polled for exit status.
pub(super) fn run_invocation(
    invocation: &TestInvocation,
    cancel: &CancellationScope,
    on_output: &mut dyn FnMut(TestOutputLine),
) -> eyre::Result<ProcessOutcome> {
    let started = Instant::now();
    if cancel.is_cancelled() {
        return Ok(ProcessOutcome {
            status: TestOutcome::Cancelled,
            exit_code: None,
            duration_ms: 0,
            output: Vec::new(),
        });
    }
    let mut command = Command::new(&invocation.program);
    command
        .args(&invocation.args)
        .current_dir(&invocation.working_dir)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    #[cfg(windows)]
    command.creation_flags(CREATE_NO_WINDOW);

    let mut output = Vec::new();
    let mut cancelled = false;
    let mut exit_status = None;

    thread::scope(|scope| -> eyre::Result<()> {
        let mut guard = ChildGuard::new(
            command
                .spawn()
                .wrap_err_with(|| format!("Failed to spawn {}", invocation.program))?,
        );
        let stdout = guard
            .child
            .stdout
            .take()
            .ok_or_else(|| eyre!("Failed to capture stdout for {}", invocation.program))?;
        let stderr = guard
            .child
            .stderr
            .take()
            .ok_or_else(|| eyre!("Failed to capture stderr for {}", invocation.program))?;
        let (tx, rx) = mpsc::channel::<TestOutputLine>();
        let stdout_tx = tx.clone();
        let stderr_tx = tx;
        let _stdout_reader = thread::Builder::new()
            .name("teamy-git-gametest-stdout".into())
            .spawn_scoped(scope, move || {
                stream_pipe(stdout, TestOutputStream::Stdout, &stdout_tx);
            })?;
        let _stderr_reader = thread::Builder::new()
            .name("teamy-git-gametest-stderr".into())
            .spawn_scoped(scope, move || {
                stream_pipe(stderr, TestOutputStream::Stderr, &stderr_tx);
            })?;

        loop {
            while let Ok(line) = rx.try_recv() {
                on_output(line.clone());
                output.push(line);
            }
            if cancel.is_cancelled() {
                cancelled = true;
                guard.terminate();
                break;
            }
            if let Some(status) = guard.try_wait()? {
                exit_status = Some(status);
                break;
            }
            match rx.recv_timeout(Duration::from_millis(25)) {
                Ok(line) => {
                    on_output(line.clone());
                    output.push(line);
                }
                Err(RecvTimeoutError::Timeout) => {}
                Err(RecvTimeoutError::Disconnected) => {
                    if let Some(status) = guard.try_wait()? {
                        exit_status = Some(status);
                        break;
                    }
                    thread::sleep(Duration::from_millis(10));
                }
            }
        }

        while let Ok(line) = rx.recv() {
            on_output(line.clone());
            output.push(line);
        }
        Ok(())
    })?;

    let duration_ms = u64::try_from(started.elapsed().as_millis()).unwrap_or(u64::MAX);
    let (status, exit_code) = if cancelled {
        (TestOutcome::Cancelled, None)
    } else if exit_status.is_some_and(|status| status.success()) {
        (TestOutcome::Passed, exit_status.and_then(|s| s.code()))
    } else {
        (TestOutcome::Failed, exit_status.and_then(|s| s.code()))
    };
    Ok(ProcessOutcome {
        status,
        exit_code,
        duration_ms,
        output,
    })
}
