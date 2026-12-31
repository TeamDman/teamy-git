# Teamy Git

Review commits, GitHub pull requests, generated source folders and JVM builds in a Windows desktop app or from the CLI. Teamy Git reads Git objects with gix. A review leaves the source checkout, index and refs alone. Comments stay local until you export and share them.

## Open a review

Run `teamy-git` or double-click `teamy-git.exe`. **New review** opens on first use. Later launches reopen the most recently updated session if available. Use Ctrl+O to return to the launcher and Ctrl+Enter to open the comparison.

| What you have | Where to start |
| --- | --- |
| A local checkout | Drop a repository folder on **Commits**. [Choose a branch, tag or commit](docs/start-a-review.md#choose-a-revision-in-the-launcher). **Just this commit** compares it with its first parent. |
| A public pull request | Paste its link in **GitHub** or [browse open pull requests](docs/start-a-review.md#review-a-public-github-pull-request). |
| Two directories | Drop both folders on **Folders**. For generated code, [match versions, compare a release tag or review several targets](docs/folder-reviews.md). |
| Two JVM builds | Drop both files on **JARs**. [Inspect changed resources, classes and methods](docs/jar-reviews.md) without running the inputs. |

To build from this checkout, run `cargo build --locked --release --bin teamy-git` and launch `.\target\release\teamy-git.exe`. The PowerShell examples use `teamy-git` on PATH. With a local build, substitute the path to the executable.

In a repository with two or more commits, review the latest commit with these commands.

```powershell
teamy-git review open --repo . --base HEAD^ --head HEAD --session example
teamy-git files list --session example
teamy-git review gui --session example
```

A session records the exact commits and local drafts. Each view remembers its own tabs, selection and layout. The default view is called `default`. After creating a session, reopen it with `review gui --session example`.

## Catalog public GitHub stars

Run `teamy-git hub user set TeamDman` once, then `teamy-git hub stars list` to search in your terminal. Type to filter, press Ctrl+R for recent stars or Enter to print the selected URL. The picker handles GitHub quota waits automatically. Use `--offline` to skip the update or `--output-format json` for an offline report. See [GitHub stars](docs/github-stars.md) for account selection, full refreshes and recovery.

## Review a public GitHub pull request

For [teamy-docs #4](https://github.com/TeamDman/teamy-docs/pull/4), inspect the comparison, save it locally and read the Markdown chapter beside its source.

```powershell
$pr = 'https://github.com/TeamDman/teamy-docs/pull/4'
teamy-git review github --url $pr --inspect
teamy-git review github --url $pr --session docs-pr-4
teamy-git files list --session docs-pr-4
teamy-git review gui --session docs-pr-4
```

GitHub requests are anonymous. Opening a PR downloads the pinned base, merge base and head into the app home. The review compares the merge base with the head. Reopen the saved session offline or create another one to see later pushes.

## Find a command

Press F1 or Ctrl+Shift+P. Search by action, shortcut or CLI spelling. Open [Hotkeys](docs/hotkeys.md) to change, disable or restore bindings, or use `teamy-git hotkeys list` without opening a window. In a terminal, run `teamy-git help list --short` or add `--help` to a command.

| Task | Shortcut | Guide |
| --- | --- | --- |
| Find local projects or add workspace folders | Ctrl+P in the launcher | [Repositories and workspaces](docs/start-a-review.md#find-local-projects) |
| Find a changed file or navigate the tree | Ctrl+P or Ctrl+E in the reader | [Files, tabs and the Explorer](docs/review-files.md) |
| Search the file or all filtered files | Ctrl+F or Ctrl+Shift+F | [Search and diff layouts](docs/review-files.md#read-a-source-diff) |
| Read Markdown beside the source or follow a link | Alt+M or Ctrl+K | [Markdown and pinned files](docs/markdown.md) |
| Locate declarations or inspect review checks | F12 or F8 | [Definitions, checks and optional local ranking](docs/checks-and-symbols.md) |
| Start a draft on selected text or export comments | Ctrl+Enter or Ctrl+Shift+X | [Drafts and saved views](docs/drafts.md) |
| Mark reviewed and advance, or toggle in place | Shift+V or V | [Review progress](docs/review-files.md) |
| Copy the current path or inspect GameTests | File heading and toolbar | [Paths and GameTest availability](docs/file-references-and-gametests.md) |
| Zoom reader content | Ctrl+wheel | [Content size](docs/hotkeys.md#review-content-size) |
| Compare changes across versions | F6 | [Compare saved reviews](docs/folder-reviews.md#compare-versions-across-saved-reviews) |

## Capture screenshots in the background

Run `teamy-git gui --headless` in one terminal. It runs the same launcher and reader without creating a desktop window or taking focus. In a second terminal with the same app home, choose the headless process from `window list`.

```powershell
$windows = (teamy-git --output-format json window list | ConvertFrom-Json).windows
$targets = @($windows | Where-Object display -eq 'headless')
if ($targets.Count -ne 1) { throw 'Choose one headless window by PID' }
$windowId = $targets[0].window_id
teamy-git window show --window $windowId
teamy-git window capture --window $windowId --no-tooltips --out start.png
```

## Inspect a live window

The ID stays with that window when you switch between the launcher and a review. With the `example` session above, continue in the same terminal.

```powershell
teamy-git window attach --window $windowId --session example
teamy-git window capture --window $windowId --out review.png
teamy-git window close --window $windowId
```

Capture creates a new file and can include private text. Closing retires the ID. The [window guide](docs/windows.md) covers visible and headless windows, display scaling, resizing and unsaved edits.

## Where the data goes

Use `teamy-git home show` and `teamy-git cache show` to locate the app home and disposable cache. The home contains saved sessions, views, drafts, workspace roots and local copies of reviewed data. Protect it like source code. For a separate test run, set `TEAMY_GIT_HOME` and `TEAMY_GIT_CACHE` in both terminals before launching either process.

## Build and test

See [building, testing and timing](docs/development.md), [design decisions](docs/design-decisions.md) and the [original design discussion](https://github.com/TeamDman/teamy-git/discussions/1).
