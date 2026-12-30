# File references and SFM GameTests

[Teamy Git](../README.md) · [Reader controls](hotkeys.md)

## Copy a file reference

The heading wraps with the path controls. **Copy relative path** uses the path in the pinned comparison. **Copy full path** uses the actual updated folder, or the original folder for a deletion. The heading identifies the chosen side. The full-path command checks that the file is still accessible. Its contents may have changed since the comparison was saved.

For commits, pull requests, archive entries and the pinned Git side of a mixed folder review, only the logical path is available. Snapshot storage is never presented as a working file.

```powershell
teamy-git files path --session comparison --path src/main.rs
```

The JSON result includes `side` (`head` or `base`), `relative_path`, `absolute_path` and an unavailable reason when appropriate. Assign keys to `review.copyFullPath` and `review.copyRelativePath` through [Hotkeys](hotkeys.md).

## Inspect GameTests

Open an updated `gametest/java/…` file in an SFM folder review and choose **GameTests…**. Teamy Git checks the saved comparison against the source on disk and shows the discovered candidates. Choose one to see its evidence and copy its exact ID. **Recheck** repeats discovery. The equivalent palette action is `review.gameTests`.

```powershell
$session = 'example'
$path = 'gametest/java/ca/teamdman/sfm/gametest/tests/cable/tunnelled/TunnelledCapabilityCacheRecoveryGameTestGenerator.java'
teamy-git gametest discover --session $session --path $path
teamy-git gametest plan --session $session --path $path
$test = 'sfm:direct_cached_provider_appearance_removal_replacement'
teamy-git gametest plan --session $session --path $path --test $test
```

The headless provider reads the original blob from the pinned comparison, locates the exact generated projection and checks its registration, Minecraft and mod versions, source bytes and toolchain lock. A changed file blocks cataloguing. The result includes the reviewed head and blob, source digests and lockfile digest. A successful source match says only that the reviewed **file** matches the live file.

Discovery calls the installed `sfm project-catalog --project-root PROJECT --category game-test` with a fixed argument list. It does not compile Java, sync a projection, open Minecraft or send keyboard or mouse events. The SFM CLI comes from an absolute PATH entry outside the reviewed checkout. There is no build-time SFM crate dependency.

The static catalog distinguishes named tests from dynamic generators. A generator such as the tunnelled capability cache recovery fixture produces several test names. Where available, the provider reads the matching generator block from the projection's `runGameTest/logs/latest.log` or `runClientPuppet/logs/latest.log`. These are **historical candidates**. The report labels the evidence and never treats a generator class name or a previous run as proof of current registration. If no evidence exists, the dynamic entry remains visible with no invented test IDs.

## Why running is unavailable

The current adapter is limited to discovery and planning. `teamy-git gametest run --session ID --path PATH --test ID` rechecks the exact candidate and returns a nonzero error while runtime verification is unavailable. The GUI disables **Run GameTest** with the reason. No existing user game is contacted. No new client or world is launched.

SFM source inspected at `286671023fc3148328762e49171297f355e9b7b5` exposes these distinct facilities.

| Facility | Evidence and limitation |
| --- | --- |
| `game-test list`, `project-catalog` | `platform/cli/crates/sfm-build/src/jar_build/engine/projection/source_catalog.rs` records dynamic generators by class. Runtime names come from `SFMGameTestDiscovery.java` in the projection. |
| `game-test run-client` | `platform/cli/crates/sfm/src/cli/run/run_client_puppet_cli.rs` accepts projection, filter and keep-open options. For `sfm-4.35.0/mc-26.1.2`, `SFMClientRunHarness.java` creates an integrated flat world and selects matching registered test IDs. This launches a client and offers no verified background-only launch or reuse contract. |
| `game-test run-server` | Dedicated server execution has a different world and no interactive client. |
| `container session run-test` | `platform/cli/crates/sfm-container/src/container_build/native_api/session/mod.rs` targets `sfm-dev/mc-1.19.2/runGameTestPreview`. The managed readiness and response records lack the reviewed source identity for the 26.1.2 projection. |
| `instance list` and `action invoke` | `platform/cli/crates/sfm-control/src/instance/discovered_instance_output.rs` exposes instance and process IDs, versions, a world label and capabilities. A world label cannot establish disposal rights. The descriptor has no executable source digest or source-specific registration list. |
| Runtime and build receipts | `platform/cli/crates/sfm-build/src/jar_build/runtime_session_receipt.rs` checks a canonical session, owner lease, projection and debug port. The linked `build_snapshot_receipt/build_snapshot_receipt.rs` inventories built inputs. These records do not bind a current GameTest registration and disposable world to a guarded run on that instance. |
| `puppet run` | The scripted preview launcher accepts a GameTest filter but exposes no guarded operation to reuse a verified, already running 26.1.2 test client. |

## Qualify an adapter without starting Minecraft

The [Teamy Git provider boundary](../crates/teamy-git-review/src/test_run/mod.rs) now verifies [runtime evidence and receipts](../crates/teamy-git-review/src/test_run/runtime.rs) independently of a discovery flag. A provider must supply an instance and start ID, a disposable superflat world ID, exact project and toolchain identity, a loaded manifest identifying the reviewed source, and one live registration for the selected ID. The app checks them again before dispatch. The provider must compare those same fields at acceptance and reject a changed target. A final result needs the original request, revision, test, instance, start, world, manifest and log reference. An unmatched result is unknown and must not be retried automatically.

The SFM adapter has no such endpoint. It supplies no runtime evidence and refuses dispatch. A future launch option also needs explicit user approval for a separate, matching client in a disposable world, with no focus change, automation of OS input, surprise audio or changes to the reviewed checkout. The current run path never falls back to launching a client.

Use the synthetic provider tests and the **plan** command with the variables above. The example test ID requires a matching historical generator log. If the log is missing, plan without `--test` to see the generator and the reason for the block.

```powershell
cargo test --locked --offline -j 2 -p teamy-git-review --lib test_run::tests
$plan = teamy-git --output-format json gametest plan --session $session --path $path --test $test | ConvertFrom-Json
if ($LASTEXITCODE -ne 0) { throw 'The plan could not be validated' }
$plan.discovery | Select-Object projection, reviewed_sha256, working_sha256, runtime_verified
$plan | Select-Object selected, can_run, next_step
if ($plan.can_run -or $plan.discovery.runtime_verified) { throw 'Unexpected SFM execution permission' }
```
