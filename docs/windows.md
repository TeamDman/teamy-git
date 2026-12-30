# Control a window and capture screenshots

[Teamy Git](../README.md)

Start one process for the window. Run commands against its ID in another terminal with the same app home. List, show and capture work in the launcher and the reader.

## Find a command

Press **F1** or **Ctrl+Shift+P** on the launcher or in a review. Type part of a command, shortcut or CLI spelling. Use ↑ and ↓ to choose, Enter to run and Esc to return. Unavailable actions explain what to open or select first. Ctrl+P finds a repository on the launcher and a changed file in a review.

You can inspect the same filtered actions from PowerShell. Each `cli` field is a command hint. Use that command’s `--help` for the required arguments, including the window ID and any revision checks.

```powershell
$windows = @((teamy-git --output-format json window list | ConvertFrom-Json).windows)
$windows | Format-Table window_id, display, state, pid, session_id
if ($windows.Count -ne 1) { throw 'Choose one window ID from the table' }
$windowId = $windows[0].window_id
$state = teamy-git --output-format json window commands --window $windowId --query 'Ctrl+P' | ConvertFrom-Json
$state.command_palette.commands | Format-Table
teamy-git window commands --window $windowId --dismiss
teamy-git window reload --window $windowId
```

Opening the palette from the CLI never runs the selected command. Show, capture and resize leave the palette open. A direct action like `window reload` closes it. Reload refreshes recent sessions in the launcher or reads the attached session and view again.

## Open the live Reader

Choose **Reader** in the review sidebar to see the saved Explorer, open file tabs, diff or preview, and draft drawer together. **Change list** and **Change tree** still open the full-width inventories. Opening a file from an inventory gives it a separate full-width shell tab. **Ctrl+P** brings the file filter in Reader into view.

An explicit `teamy-git review gui --session example` or `teamy-git gui --session example` starts in Reader with icon-sized shell rails. An ordinary launch can still resume the latest review in its inventory. Use `teamy-git window attach --window $windowId --session example` to attach a saved view to an existing window while retaining the current rail choices. The same routing applies in headless mode.

`window explorer rows` measures the actual Reader pane on the next frame. Open Reader first. Inspection never changes sections. For a saved list without a window use `view explorer rows --session example`. The **Explorer** and **Drafts** controls use the saved view. A successful file navigation updates an open full-width file tab before the next draw. A stale command leaves the current tab unchanged.

## Preview tabs

A single click in Changed files opens an italic preview. The next file can
reuse that slot. Double-click the tab title or choose **Keep open** to keep the
file open with a nonitalic title. The saved review remembers the preview tab.
The toolbar **Find** button toggles the search bar. Ctrl+F focuses it. In a narrow window, open **More** for additional actions.

For automation, use **window tab --action preview --path PATH**, **window tab
--action keep**, or **window find --toggle**. Tab changes require the current
view revision.

## Capture screenshots in the background

Run `teamy-git gui --headless` in a terminal. The process runs the same launcher or latest review without opening a desktop window. You can also start a specific review with `teamy-git review gui --headless --session example`. Use the same app home in the controlling terminal.

```powershell
$windows = (teamy-git --output-format json window list | ConvertFrom-Json).windows
$windows | Format-Table window_id, display, state, pid, session_id
# Select the single background instance. If there are several, also filter by PID.
$targets = @($windows | Where-Object display -eq 'headless')
if ($targets.Count -ne 1) { throw 'Choose one headless window' }
$windowId = $targets[0].window_id
teamy-git window resize --window $windowId --width 1180 --height 760
teamy-git window capture --window $windowId --out background.png
teamy-git window close --window $windowId
```

`display` identifies `headless` and `native` windows in list, show and capture results. The background process renders on the CPU when a PNG is requested. It has no desktop focus, GPU surface, pointer or system clipboard. The virtual text caret stays steady for repeatable screenshots. Use `draft export --out` to save Markdown. A headless window still uses the real sessions and views in its app home. Set `TEAMY_GIT_HOME` and `TEAMY_GIT_CACHE` to test directories before launching it for an isolated run.

Choose `gui --headless --scale-percent 200` to emulate a 200% display. The default is 100% and the supported range is 100–400%. Resize uses logical points, so 1180 × 760 at 200% produces a 2360 × 1520 PNG. Font availability and rasterization can affect individual pixels. The native path is still needed to test monitor changes, mouse focus, window chrome and platform behavior.

## Inspect a live window

Use `window capture --no-tooltips` to omit hover hints from one PNG. Open menus, dialogs, selections and visible comments remain in the image. Ordinary captures include the tooltips.

In a second terminal, choose a window ID from `window list` as shown in [Find a command](#find-a-command). It belongs to the window and stays the same when you switch sessions. The `state` field is `Launcher` or `Review`. Only a review has a session ID, view ID and revisions.

```powershell
teamy-git --output-format json window list
teamy-git window show --window $windowId
# Wait for the new viewport before capturing. Dimensions are logical points (minimum 760 × 460).
teamy-git window resize --window $windowId --width 960 --height 640
teamy-git window capture --window $windowId --out launcher.png
# Submit the same form as Ctrl+Enter. The reply identifies the new review.
teamy-git window launcher --window $windowId --mode commits --repo "$PWD" --base HEAD^ --head HEAD --session from-launcher
teamy-git window submit --window $windowId
teamy-git window launcher --window $windowId --mode commits --repo "$PWD" --picker base-revision
teamy-git window capture --window $windowId --out history.png
teamy-git window launcher --window $windowId --mode folders --base "$PWD" --picker base-folder
teamy-git window attach --window $windowId --session example
teamy-git window drafts set --window $windowId --visibility show --if-revision 1
teamy-git window capture --window $windowId --out review.png
teamy-git window launcher --window $windowId
```

`window launcher` can fill fields and open a picker without creating a session. Pass absolute paths when the window has a different working directory. `window show` reports `launcher_mode` and `launcher_picker`. For directories or JARs, [browse and choose a path](start-a-review.md#browse-folders-and-jars) with `window choices`. For [GitHub pull requests](start-a-review.md#review-a-public-github-pull-request), use `--picker pulls` and `window choices --window $windowId --to 4 --action open` to open a result directly. For local revisions, [browse history](start-a-review.md#choose-a-revision-in-the-launcher) and inspect `revision_picker` and `commit_form` before submitting. To start a review from the CLI, create it with `review open`, `review github`, `review folders` or `review jars`, then use `window attach`.

Use `window close --window $windowId` to close either screen. Unsaved edits open the same confirmation as the window’s close button. When `editor.confirming_close` is true, inspect the note and respond with `window close --window $windowId --decision cancel --if-edit $edit`, where `$edit` is the inspected `editor.revision`. Use `save` to save locally and close, or `discard` to close and lose the unsaved text. Esc keeps the editor open. A failed save leaves the window open.

Capture saves the client area to a new PNG and can include private text in the editor. It fails if the file exists or the window has closed. Use the same build for the CLI and GUI. Live `window select-file`, `window explorer set` and `window render-mode set` save changes to the attached view and report `no review attached` on the launcher. Save or discard draft edits before switching. You can pass `--view` to attach a particular saved view.
