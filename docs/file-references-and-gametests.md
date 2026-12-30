# File references and SFM GameTests

[Teamy Git](../README.md) · [Reader controls](hotkeys.md)

## Copy a file reference

The heading wraps with the path controls. **Copy relative path** uses the path in the pinned comparison. **Copy full path** uses the actual updated folder, or the original folder for a deletion. The heading identifies the chosen side. The full-path command checks that the file is still accessible. Its contents may have changed since the comparison was saved.

For commits, pull requests, archive entries and the pinned Git side of a mixed folder review, only the logical path is available. Snapshot storage is never presented as a working file.

```powershell
teamy-git files path --session comparison --path src/main.rs
```

The JSON result includes `side` (`head` or `base`), `relative_path`, `absolute_path` and an unavailable reason when appropriate. Assign keys to `review.copyFullPath` and `review.copyRelativePath` through [Hotkeys](hotkeys.md).

## Discover, plan, and run SFM GameTests

Open an updated `gametest/java/…` file in an SFM folder review and choose **GameTests…** (or invoke `review.gameTests` from the command palette). Teamy Git resolves the SFM projection key (`<sfm-version>/<mc-version>`) and containing SFM repository root, discovers static tests and historical dynamic-generator candidates via `sfm project-catalog`, and runs tests directly through `sfm game-test`.

```powershell
$session = 'example'
$path = 'gametest/java/ca/teamdman/sfm/gametest/tests/cable/tunnelled/TunnelledCapabilityCacheRecoveryGameTestGenerator.java'
teamy-git gametest discover --session $session --path $path
teamy-git gametest plan --session $session --path $path
$filter = 'sfm:direct_cached_provider_appearance_removal_replacement'
teamy-git gametest run --session $session --path $path --filter $filter
teamy-git gametest run --session $session --path $path --filter $filter --mode client --keep-open=5m
```

### Runner modes

- **Headless server (`--mode server`, default):** invokes `sfm game-test run-server --projection <projection> --repo-root <repo-root> --filter <selector>`. Runs in a dedicated game-test server with zero window and zero focus stealing.
- **Integrated client (`--mode client`):** invokes `sfm game-test run-client --projection <projection> --repo-root <repo-root> --filter <selector> [--keep-open[=<duration>]]`. Use `--keep-open` to leave the client open after tests pass or `--keep-open=5m` for a timed countdown.

### Working tree divergence and dynamic generators

- When the file on disk differs from the pinned review blob, Teamy Git surfaces a clear warning (`Working tree differs from reviewed blob — running against current working tree`) rather than blocking execution.
- Static tests come directly from `sfm project-catalog`. Dynamic generators inspect `runGameTest/logs/latest.log` and `runClientPuppet/logs/latest.log` when available; if no historical log entries exist yet, supply any SFM selector (`--filter sfm:name`, unqualified `name`, `*`/`?` globs, or comma-separated lists) in the CLI or modal filter input.
- In the desktop **GameTests** modal, runs execute off the UI thread with live streamed monospace output, a live elapsed timer, **Cancel** (killing the child process tree), **Copy output**, and a final **Passed / Failed / Cancelled** status badge with exit code and duration.
- `teamy-git gametest run` emits a structured `TestReceipt` (`status`, `exit_code`, `duration_ms`, `invocation`, `output`) and exits zero on `Passed` or non-zero on `Failed` / `Cancelled`.
