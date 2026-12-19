use super::run;
use std::env;
use std::fs;
use std::io;
use std::io::Write;
use std::path::Path;
use std::process::Command;
use std::thread;
use std::time::Duration;
use std::time::Instant;
use teamy_cancellation::CancellationToken;
use tempfile::TempDir;

// Run this test binary as the child. No JDK, command interpreter, network
// or JVM input is needed to exercise actual pipe and process lifetimes.
#[test]
fn child() {
    match env::var("TEAMY_GIT_VF_TEST_CHILD").as_deref() {
        Ok("out") => {
            let _ = io::stdout().write_all(&vec![b'o'; super::OUTPUT_LIMIT + 1]);
        }
        Ok("err") => {
            let _ = io::stderr().write_all(&vec![b'e'; 128 * 1024]);
        }
        Ok("wait") => {
            fs::write("started", b"ready").unwrap();
            thread::sleep(Duration::from_secs(12));
            fs::write("finished", b"late").unwrap();
        }
        _ => {}
    }
}

fn command(dir: &Path, case: &str) -> Command {
    let mut cmd = Command::new(env::current_exe().unwrap());
    cmd.args(["--exact", "process::tests::child", "--nocapture"])
        .current_dir(dir)
        .env("TEAMY_GIT_VF_TEST_CHILD", case);
    cmd
}

#[test]
fn both_streams_have_enforced_limits() {
    let tmp = TempDir::new().unwrap();
    for case in ["out", "err"] {
        let error = CancellationToken::new()
            .with_scope(|scope| {
                run(
                    command(tmp.path(), case),
                    Instant::now() + Duration::from_secs(5),
                    &scope,
                )
            })
            .unwrap_err();
        assert!(error.to_string().contains("output limit"), "{error}");
    }
}

#[test]
fn timeout_reaps_the_worker_without_waiting_for_the_child_sleep() {
    let tmp = TempDir::new().unwrap();
    let start = Instant::now();
    let err = CancellationToken::new()
        .with_scope(|scope| {
            run(
                command(tmp.path(), "wait"),
                start + Duration::from_millis(400),
                &scope,
            )
        })
        .unwrap_err();
    assert!(err.to_string().contains("timed out"));
    assert!(start.elapsed() < Duration::from_secs(5));
    assert!(!tmp.path().join("finished").exists());
    tmp.close().unwrap();
}

#[test]
fn cancellation_interrupts_a_running_child() {
    let tmp = TempDir::new().unwrap();
    let marker = tmp.path().join("started");
    let cancel = CancellationToken::new();
    let signal = cancel.clone();
    let start = Instant::now();
    let stopper = thread::spawn(move || {
        while !marker.exists() && start.elapsed() < Duration::from_secs(4) {
            thread::sleep(Duration::from_millis(10));
        }
        signal.request_cancel("stop the worker");
        marker.exists()
    });
    let error = cancel
        .with_scope(|scope| {
            run(
                command(tmp.path(), "wait"),
                start + Duration::from_secs(6),
                &scope,
            )
        })
        .unwrap_err();
    assert!(stopper.join().unwrap());
    assert_eq!(error.to_string(), "stop the worker");
    assert!(start.elapsed() < Duration::from_secs(6));
    assert!(!tmp.path().join("finished").exists());
    tmp.close().unwrap();
}
