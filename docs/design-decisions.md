# Teamy Git design decisions

[Teamy Git](../README.md) · [Build and test](development.md)

[Discussion #1](https://github.com/TeamDman/teamy-git/discussions/1#discussioncomment-20537526) proposed a private, read-only reader for pinned Git comparisons. [TeamyStyle](https://teamdman.github.io/teamy-docs/teamystyle.html) and the [desktop window CLI contract](https://teamdman.github.io/teamy-docs/desktop-window-cli.md) guide the shared GUI and CLI. The original dependency audit and Vox assessment below document the first implementation.

## 1. Review boundaries

### Reproducible inputs

Save the base, merge base and head separately. Read changes from the merge base to the head. A branch name is only an input to revision selection. Later movement of a ref leaves saved object IDs unchanged.

- A local Git comparison uses gix to read committed objects. Missing objects are errors. A review leaves the checkout, refs and index untouched.
- [Public pull requests](start-a-review.md#review-a-public-github-pull-request) use explicit anonymous requests. The app downloads the pinned commits into a shallow bare repository under its own home. Saved comparisons work offline.
- [Folder reviews](folder-reviews.md) and [JAR reviews](jar-reviews.md) store snapshots under the app home so reopening a changed file does not read it again from a live directory or a newly built archive. Changes-only snapshots can lack context for links to other files.

### Reading and commenting

A saved view tracks tabs, file selection, diff settings and pane layout. A window owns transient state such as popovers and search results. Shared operations validate requests from both the desktop and CLI. The [window guide](windows.md) describes how to distinguish a live window from a saved view.

Markdown preview maps visible text back to source bytes. Syntax highlighting and line wrapping affect display only. When a selection cannot be mapped exactly, open its source to anchor a draft. Binary files, invalid UTF-8 and generated JVM listings cannot supply text anchors.

The review path identifies both sides of a rename. The old path identifies the base tree entry at the merge base. Each side independently verifies the pinned blob ID, regular-file mode, UTF-8 boundaries and selected text. The reader reuses decoded text for identical blobs. A change to any of the three comparison IDs makes every existing draft stale, even for an unchanged blob.

### Private data

Keep bodies, quotes, raw source slices and context out of ordinary session and draft summaries and tracing logs. `draft get` reveals the full anchor. [Draft exports](drafts.md) can include quotes. Stale comments require separate opt-in and have no current line numbers or permalinks. The live export command reports options and counts. Copy requires a matching preview and checks the full report against the saved revision. Screenshots record visible text, including unsaved edits.

[Checks and declaration lookup](checks-and-symbols.md) work locally. Only an explicit ranking or focus request uses the optional decision provider. Opening a session does not invoke a model or a decompiler.

## 2. Dependency Audit & Justification

The in-process reader supersedes the system Git entry below. [gix](https://crates.io/crates/gix/0.91.0) provides SHA-1 and SHA-256 objects, merge bases, paths, rename detection and line diffs without a child process per blob. The package is dual MIT/Apache-2.0, maintained by Sebastian Thiel and GitoxideLabs. The registry showed 63.6 million downloads since February 2023 and three releases in October and November 2026. The [upstream issue list](https://github.com/GitoxideLabs/gitoxide/issues) flags compilation cost and ongoing pre-1.0 work. This review found no indication of a maintainer handoff or an abandoned package. Use the lockfile, disable default features and keep the review path independent of checkout, network and credentials. Compare fixtures against Git for Windows and verify that the source repository stays unchanged.

### Git fixtures

The `teamy-git-fixtures` workspace crate creates disposable repositories with gix. Tests use an isolated configuration, fixed identities and timestamps, and write the index from a tree. The only checkout code in these fixtures comes from gix’s `worktree-mutation` feature for the linked-worktree tests. Its [gix-worktree-state](https://crates.io/crates/gix-worktree-state/0.38.0) dependency comes from the same Gitoxide project and uses the same dual license. The application has no dependency on the fixture crate.

### Markdown destinations

[percent-encoding 2.3.2](https://crates.io/crates/percent-encoding/2.3.2) was already in the lockfile. The [rust-url project](https://github.com/servo/rust-url) maintains this dual MIT/Apache-2.0 package. The registry records releases since 2017 and over a billion downloads at review time. The [issue tracker](https://github.com/servo/rust-url/issues) includes requests for strict escape handling. Validate the hexadecimal pairs first, decode once as UTF-8 and then validate the resulting Git path components. Never treat a document destination as a local filesystem path or a command.

### Original Gate 1 audit

The first implementation reused the packages already in its lockfile. The table records that initial choice. The gix reader described above has since replaced the system Git commands.

| Capability | Choice | Justification & Audit |
| --- | --- | --- |
| Read-only Git object inspection | System `git` plumbing (`rev-parse`, `merge-base`, `diff-tree`, `cat-file`) invoked with `--git-dir`, `GIT_OPTIONAL_LOCKS=0`, `GIT_TERMINAL_PROMPT=0`, `-c core.fsmonitor=false`, `-c gc.auto=0` | Avoids adding `git2` (libgit2 C build) or `gix` (~80+ crates). Pure tree-to-tree and blob plumbing never writes to working tree, index, or refs, and returns raw blob bytes so invalid UTF-8 and binary content are detected losslessly. |
| Markdown parsing | Existing `pulldown-cmark = "0.13"` | Already pinned in `Cargo.toml`. Used strictly for CommonMark/GFM structure; character-to-source-byte mappings are independently verified against the raw source slice rather than trusting event offsets or substring heuristics. |
| OS-backed store locking | Rust stdlib `std::fs::File::lock()` (Rust 1.100+) | Zero new dependencies; backed by Win32 `LockFileEx` on Windows and `flock` on Unix. |
| Windows-qualified staged replace | Existing `windows = "0.62.2"` (`Win32_Storage_FileSystem`) | Already pinned in `Cargo.toml`. Enables `MoveFileExW` with `MOVEFILE_REPLACE_EXISTING \| MOVEFILE_WRITE_THROUGH` plus bounded retry on transient Windows sharing/access errors after `sync_all()` on a same-directory staged file. |
| Cryptographic random IDs & IPC auth tokens | Existing `getrandom = "0.4"` (already resolved in `Cargo.lock`) or Win32 `BCryptGenRandom` via `windows` | Already present in the locked graph; generates 128-bit IDs and 256-bit IPC auth tokens without adding `rand`. |
| Temporary directories in tests | Existing `tempfile = "3.27"` (dev-dependency, already resolved in `Cargo.lock`) | Already in `Cargo.lock`; provides isolated test `AppHome` and fixture repositories without race-prone manual temp paths. |

## 3. Live-Window IPC & Vox Capability Assessment

Discussion #1 requested assessing [Teamy Vox](https://github.com/TeamDman/vox) against its actual capabilities rather than assuming it is either necessary or trivial to replace.

### Original Vox assessment

1. **Facet fork version mismatch:** At the time of the assessment, `vox` pinned `teamy-facet = "=0.50.0-rc.11"`, `teamy-facet-json = "=0.50.0-rc.13"`, and `teamy-figue = "=6.0.0-rc.10"`, whereas `teamy-git` pinned `teamy-facet = "=0.50.0-rc.10"`, `teamy-facet-json = "=0.50.0-rc.12"`, and `teamy-figue = "=6.0.0-rc.8"`. Adopting `teamy-vox` would have required upgrading the Facet/Figue closure and adding the `teamy-vox*` and `teamy-phon*` crate family.
2. **Scope of what Vox provides vs. what live-window IPC needs:**
   - Vox (`teamy-vox` + `teamy-vox-stream`) provides typed RPC trait macros (`#[vox::service]`), Phon binary serialization, multiplexed streaming channels, and local stream transport wrappers (`LocalListener` / `LocalLink`, note `teamy-vox-local` itself is `publish = false`).
   - Vox is a transport and RPC codec, **not** a discovery, security, or authorization layer. As observed in Cloud Terrastodon's `crates/shell/src/agent_window.rs`, even when using Vox, the application still must implement its own rendezvous directory, per-user Windows DACL protection on marker files, dead-PID cleanup, per-window secret token generation and verification, explicit `window_id` distinct from PID, and view revision checks.
3. **Gate 1 decision:**
   - Gate 1 implements a small, well-isolated local IPC layer in `crates/teamy-git-window/src/window_ipc/` using already-compiled `tokio::net::windows::named_pipe` (with `first_pipe_instance(true)`), `windows` current-user protected DACLs on the rendezvous marker and pipe, per-window 256-bit auth tokens, explicit `WindowId` distinct from PID, protocol versioning, and bounded (16 MiB) length-prefixed `facet-json` frames.
   - All request/response payloads are plain `Facet` domain types cleanly separated from transport framing so that switching the underlying transport to `teamy-vox` later (when CTMP streaming or multi-service RPC is needed and Facet pins align) is a localized adapter swap rather than a domain rewrite.

### Current wire format

Each native or offscreen window owns one registration from startup to close. Its ID stays the same when the user attaches a session, opens a different one or returns to the launcher. Protocol 4 carries the display mode and a tagged `Launcher` or `Review` snapshot. Review commands require an attached session. Use the same build for client and server. A capture reply sends a second length-prefixed frame with raw PNG bytes. Both frames use the same bound. This avoids encoding every byte as a JSON number. In one Windows debug run at 2360 × 1520, launcher and reader captures dropped from 2.1–3.6 seconds to 0.30–0.36 seconds with identical PNG files.

## 4. Module and file organization

The `teamy-git-review` workspace library serves both the GUI and CLI. Its source lives under `crates/teamy-git-review/src`. The application re-exports the modules so existing callers can still use paths such as `teamy_git::domain::SessionId`.

| Review library module | Responsibility |
| --- | --- |
| `domain` | Validated identities, filters, anchors and comparison records |
| `git_review` | Isolated gix object reads, tree comparisons and hunk coordinates |
| `document` | Verified Markdown spans, source lines, highlighting and search |
| `store` | Schema validation, OS locks, staged writes and revision conflicts |
| `operations` | Typed requests and reports for the shared review actions |
| `paths` | Application home and cache locations |

The executable owns process startup, logging, build metadata and Windows resources. It passes its version, source location and window launcher through `CliHost`. Both front ends depend on the window protocol and review library. Neither front end compiles the other's source.

| Package under `crates/` | Responsibility |
| --- | --- |
| `teamy-git-cli` | Parsing, dispatch, output and the executable-specific clone location proposal. Each subcommand under `src/cli` has a directory, a file named for the full command and a re-export in `mod.rs`. |
| `teamy-git-window` | Shared protocol, local IPC, authentication, discovery and PNG transport. |
| `teamy-git-desktop` | Launcher, reader, overlays and the native or headless event loop. Each window owns its IPC endpoint across review changes. |
| `teamy-git-raster` | CPU painting of clipped egui triangles and incremental font textures for offscreen captures. |
| `teamy-git-projects` | Project discovery, catalogue queries, worktrees and read-only status inspection. |
| `teamy-git-github` | Public pull request metadata, comparison resolution and shallow fetches. |
| `teamy-git-symbols` | Syntax-based declaration lookup, Java templates and spacing evidence. |
| `teamy-git-checks` | Rule-based review prompts for changed lines. |
| `teamy-git-decisions` | Optional local ranking with bounded inputs and a fixed candidate list. |
| `teamy-git-fixtures` | Disposable Git repositories and linked worktrees used only in tests. |
| `teamy-git-jar` | Read-only ZIP comparison, JVM structural evidence and bounded instruction and raw byte listings. |
| `teamy-git-vineflower` | Optional one-class Java subprocess, input and output limits, provider verification and source provenance. |

### Offscreen capture

The native integration explicitly shows its window after painting the first frame. An initial visibility flag alone can still flash on a desktop. In headless mode we call the same `ReviewGuiApp` drawing function from `egui::Context::run_ui` without initializing a native event loop, graphics device or clipboard.

Window IPC and worker completions wake the virtual viewport. It updates texture changes for each layout pass, tessellates the scene only on capture, and delivers an egui screenshot event to the shared PNG encoder. Its fixed pixel density is an input to layout as well as rasterization. The CPU renderer supports the app's clamped textures and premultiplied color meshes. Native callback rendering is unsupported and reports a capture error. Tests cover texture changes, triangle edges, scaled captures, the session lifecycle and close confirmation. Tests that interact with a real desktop are opt-in.

### Reviewing builds

[Review two JAR builds](jar-reviews.md) describes the workflow. The archive reader validates local records against the central directory before inflating a pair of entries. It compares raw uncompressed data first. The packaging report describes shared headers, order and compression separately. The gix snapshot uses archive entry names only as tree keys. It records changed payloads and the report, plus both complete archive hashes and inventory counts in the review. Rename detection stays off for these trees.

The reader matches methods by name and JVM descriptor. It labels a class as having only line number changes when the two files have equal length, methods and line tables have matching offsets, and all bytes between the differing line number fields, including the tail, match exactly. It never infers that classification from printed code. The class and method classifiers retain separate evidence for instructions, exception tables, declaration changes and referenced constants.

The review library generates display documents from pinned bytes. Their source coordinates describe listings, so they cannot become review anchors. The desktop and CLI request Java explicitly. The provider processes one selected class at a time. The review library joins its token map with Java syntax ranges and retains the class evidence when no range matches. The desktop uses the same cancellable worker lifecycle for a JAR scan and a Java request. Each request has its own cancellation command. A scan stops accepting cancellation before saving, and the window installs a Java result only when its file and revision still match.
