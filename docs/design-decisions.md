# Teamy Git Design Decisions (Gate 1: Pinned Private Review Slice)

This record captures the concrete architecture, dependency audit, and transport evaluation for implementing [Discussion #1](https://github.com/TeamDman/teamy-git/discussions/1#discussioncomment-20537526) under [TeamyStyle](https://teamdman.github.io/teamy-docs/teamystyle.html) and the [desktop window CLI contract](https://teamdman.github.io/teamy-docs/desktop-window-cli.md).

## 1. Scope & Sequencing (Gate 1)

- **Read-only committed Git comparison:** Record `base`, `merge_base`, and `head` commit OIDs separately so comparisons stay reproducible even if a PR head moves. Read committed objects only; report missing objects instead of fetching or mutating the source repository.
- **Smallest review surface first:** One rendered document visible at a time, changed-file navigation, added-line projection onto head Markdown source spans, base-side deletion indicators, deterministic plain-source fallback, and explicit non-anchorable states for binary, invalid UTF-8, or head-deleted files.
- **Deferred beyond Gate 1:** Syntax highlighting (Arborium / SFM comparison / LexNet / gpu-lexer), GitHub comment publishing, base-side drafting, source+preview side-by-side split, CTMP mod exposure, and terminal UI.
- **Conservative stale policy:** When a session's comparison identity (`base`, `merge_base`, or `head`) changes, preserve every existing draft and mark it stale even if its blob OID did not change. Never silently remap or discard a draft.
- **Comment anchors:** The review path stays the same across both sides of a rename. The old path identifies the base tree entry. The base snapshot uses `comparison.merge_base`. Head is the default for existing commands. Each side independently verifies the pinned blob ID, regular-file mode, UTF-8 byte boundary and selected text. The reader reuses the decoded head for identical blobs.
- **Draft privacy:** Draft bodies, quotes, raw source slices, and surrounding context stay out of ordinary session/draft summaries and `tracing` logs. `draft get` reveals the full anchor. Explicit `draft export` includes saved bodies and optionally their quotes, without surrounding context. Stale comments have no current line numbers or permalinks and require separate opt-in. `window export` exposes only options and counts in RPC responses. Copy requires a matching preview and rechecks the entire report against the saved revision before sending text to the clipboard.

## 2. Dependency Audit & Justification

The in-process reader supersedes the system Git entry below. [gix](https://crates.io/crates/gix/0.91.0) provides SHA-1 and SHA-256 objects, merge bases, paths, rename detection and line diffs without a child process per blob. The package is dual MIT/Apache-2.0, maintained by Sebastian Thiel and GitoxideLabs. The registry showed 63.6 million downloads since February 2023 and three releases in October and November 2026. The [upstream issue list](https://github.com/GitoxideLabs/gitoxide/issues) flags compilation cost and ongoing pre-1.0 work. This review found no indication of a maintainer handoff or an abandoned package. Use the lockfile, disable default features and keep the review path independent of checkout, network and credentials. Compare fixtures against Git for Windows and verify that the source repository stays unchanged.

### Git fixtures

The `teamy-git-fixtures` workspace crate creates disposable repositories with gix. Tests use an isolated configuration, fixed identities and timestamps, and write the index from a tree. The only checkout code in these fixtures comes from gix’s `worktree-mutation` feature for the linked-worktree tests. Its [gix-worktree-state](https://crates.io/crates/gix-worktree-state/0.38.0) dependency comes from the same Gitoxide project and uses the same dual license. The application has no dependency on the fixture crate.

### Markdown destinations

[percent-encoding 2.3.2](https://crates.io/crates/percent-encoding/2.3.2) was already in the lockfile. The [rust-url project](https://github.com/servo/rust-url) maintains this dual MIT/Apache-2.0 package. The registry records releases since 2017 and over a billion downloads at review time. The [issue tracker](https://github.com/servo/rust-url/issues) includes requests for strict escape handling. Validate the hexadecimal pairs first, decode once as UTF-8 and then validate the resulting Git path components. Never treat a document destination as a local filesystem path or a command.

### Original Gate 1 audit

Gate 1 adds **zero new external crates** beyond the repository's existing `Cargo.lock`:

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

### Inspected state of local `G:\Programming\Repos\vox`

1. **Facet fork version mismatch:** Local `vox` pins `teamy-facet = "=0.50.0-rc.11"`, `teamy-facet-json = "=0.50.0-rc.13"`, and `teamy-figue = "=6.0.0-rc.10"`, whereas `teamy-git` currently pins `teamy-facet = "=0.50.0-rc.10"`, `teamy-facet-json = "=0.50.0-rc.12"`, and `teamy-figue = "=6.0.0-rc.8"`. Adopting `teamy-vox` today requires upgrading the Facet/Figue closure and adding the `teamy-vox*` and `teamy-phon*` crate family.
2. **Scope of what Vox provides vs. what live-window IPC needs:**
   - Vox (`teamy-vox` + `teamy-vox-stream`) provides typed RPC trait macros (`#[vox::service]`), Phon binary serialization, multiplexed streaming channels, and local stream transport wrappers (`LocalListener` / `LocalLink`, note `teamy-vox-local` itself is `publish = false`).
   - Vox is a transport and RPC codec, **not** a discovery, security, or authorization layer. As observed in Cloud Terrastodon's `crates/shell/src/agent_window.rs`, even when using Vox, the application still must implement its own rendezvous directory, per-user Windows DACL protection on marker files, dead-PID cleanup, per-window secret token generation and verification, explicit `window_id` distinct from PID, and view revision checks.
3. **Gate 1 decision:**
   - Gate 1 implements a small, well-isolated local IPC layer in `crates/teamy-git-window/src/window_ipc/` using already-compiled `tokio::net::windows::named_pipe` (with `first_pipe_instance(true)`), `windows` current-user protected DACLs on the rendezvous marker and pipe, per-window 256-bit auth tokens, explicit `WindowId` distinct from PID, protocol versioning, and bounded (16 MiB) length-prefixed `facet-json` frames.
   - All request/response payloads are plain `Facet` domain types cleanly separated from transport framing so that switching the underlying transport to `teamy-vox` later (when CTMP streaming or multi-service RPC is needed and Facet pins align) is a localized adapter swap rather than a domain rewrite.

Each live window owns its registration. Protocol 3 carries a tagged `Launcher` or `Review` snapshot. A capture reply sends a second length-prefixed frame with raw PNG bytes. Both frames use the same bound. This avoids encoding every byte as a JSON number. In one Windows debug run at 2360 × 1520, launcher and reader captures dropped from 2.1–3.6 seconds to 0.30–0.36 seconds with identical PNG files.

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
| `teamy-git-jar` | Read-only ZIP comparison, JVM structural evidence and bounded instruction and raw byte listings. |
| `teamy-git-vineflower` | Optional one-class Java subprocess, input and output limits, provider verification and source provenance. |

### Offscreen capture

The native integration explicitly shows its window after painting the first frame. An initial visibility flag alone can still flash on a desktop. In headless mode we call the same `ReviewGuiApp` drawing function from `egui::Context::run_ui` without initializing a native event loop, graphics device or clipboard.

Window IPC and worker completions wake the virtual viewport. It updates texture changes for each layout pass, tessellates the scene only on capture, and delivers an egui screenshot event to the shared PNG encoder. Its fixed pixel density is an input to layout as well as rasterization. The CPU renderer supports the app's clamped textures and premultiplied color meshes. Native callback rendering is unsupported and reports a capture error. Tests cover texture changes, triangle edges, scaled captures, the session lifecycle and close confirmation. Tests that interact with a real desktop are opt-in.

### Reviewing builds

[Review two JAR builds](jar-reviews.md) describes the workflow. The archive reader validates local records against the central directory before inflating a pair of entries. It compares raw uncompressed data first. The packaging report describes shared headers, order and compression separately. The gix snapshot uses archive entry names only as tree keys. It records changed payloads and the report, plus both complete archive hashes and inventory counts in the review. Rename detection stays off for these trees.

The reader matches methods by name and JVM descriptor. It labels a class as having only line number changes when the two files have equal length, methods and line tables have matching offsets, and all bytes between the differing line number fields, including the tail, match exactly. It never infers that classification from printed code. The class and method classifiers retain separate evidence for instructions, exception tables, declaration changes and referenced constants.

The review library generates display documents from pinned bytes. Their source coordinates describe listings, so they cannot become review anchors. The desktop and CLI request Java explicitly. The provider processes one selected class at a time. The review library joins its token map with Java syntax ranges and retains the class evidence when no range matches. The desktop uses the same cancellable worker lifecycle for a JAR scan and a Java request. Each request has its own cancellation command. A scan stops accepting cancellation before saving, and the window installs a Java result only when its file and revision still match.
