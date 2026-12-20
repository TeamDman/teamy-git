# Build, test and measure Teamy Git

[Teamy Git](../README.md)

Build the Windows executable with `cargo build --locked --bin teamy-git`. For the boundaries between crates and the window protocol, see the [design decisions](design-decisions.md).

## Build and test

Run the smallest suite that covers your change while iterating.

| Change | Command |
| --- | --- |
| gix, document model, saved reviews | `cargo test -p teamy-git-review --lib` |
| Command parsing and output | `cargo test -p teamy-git-cli --lib` |
| egui layout and keyboard input | `cargo test -p teamy-git-desktop --lib` |
| Window protocol and command dispatch | `cargo test -p teamy-git --test window_ipc_and_cli` |
| Background window behavior and PNG captures | `cargo test -p teamy-git --test gui_live_window` |
| CPU rasterization | `cargo test -p teamy-git-raster` |
| Archive and class evidence | `cargo test -p teamy-git-jar -p teamy-git-vineflower` |
| Live native review and close | `cargo test -p teamy-git --test gui_live_window -- --ignored native_ --test-threads=1` |
| Standalone Windows startup | `cargo test -p teamy-git --test windows_launch -- --ignored --test-threads=1` |

The regular suite uses offscreen windows. The last two commands open visible windows and require an interactive desktop. Live tests also need local IPC access.

Run `cargo build --bin teamy-git` for the local executable. On Windows, run `.\check-all.ps1` to check the workspace. The dev profile keeps file and line numbers for backtraces. For local variables and parameters in a debugger, use `cargo --config 'profile.dev.debug="full"' build --bin teamy-git`. Both builds use the regular Cargo target directory.

### Reproduce a CLI fuzz failure

Run `cargo test -p teamy-git --test cli_fuzzing` for random coverage. To replay a failure with the same build, set `$env:TEAMY_GIT_FUZZ_SEED` to the decimal `root_seed` in the test output and repeat the command. Use `Remove-Item Env:TEAMY_GIT_FUZZ_SEED` to resume fresh samples.

### Time a review load

Pass `--log-file` to the process doing the work. The file is created or truncated. In the GUI this records opening sessions and changing files. The CLI keeps the ordinary command result on stdout.

```powershell
teamy-git --log-file ./review-timing.ndjson review gui --session example
Get-Content ./review-timing.ndjson | ForEach-Object { $_ | ConvertFrom-Json } |
    Where-Object { $_.fields.message -eq 'close' } |
    ForEach-Object { "$($_.span.name)  $($_.fields.'time.busy')" }
```

`load_review_window` includes `list_changes` and `open_selected_file`. Compare the child durations to see what contributes to the total. The first includes `compare_pinned_trees` and `summarize_changed_blobs`. Count `diff_trees` entries to see how often gix walks both trees. Opening a review shares one walk between the file list and draft verification. The second includes `build_source_diff` and `map_document_text`. `emit_command_output` measures rendering and writing the result, including time waiting for a slow pipe. Timing spans omit arguments.

For a symbol lookup, compare `find_definitions`, `unchanged_definitions` and `list_definition_sources`. The last span records path and distinct blob counts, with byte totals before and after grouping. `reused_inventory` and `reused_result` show when the window could reuse prior work. Each attached review may retain up to 8 MiB of path and blob metadata and 16 recent answers of up to 256 KiB each, measured by payload size. The cache excludes file bodies and model suggestions. It is local to the window, and a change to the saved session revision or comparison invalidates it.
