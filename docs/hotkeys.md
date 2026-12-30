# Keyboard shortcuts and reader controls

[Teamy Git](../README.md) · [Review files](review-files.md)

## Customize a binding

Open **Hotkeys** from the main navigation. Search by action, key, category or context, or click **Record keys** beside the search bar to press a shortcut or two-stroke chord directly and filter matching rows. Click a column header to sort, click an action to see its stable ID and selected shortcut, or double-click / press Enter on an editable row to start recording right away. Every alternative has a row, including an **Unbound** row for an action with no keys.

* **Live key-sequence recorder (`Change…` / `Add…` / double-click / Enter):** opens directly in live recording mode. Press any combination of Ctrl, Alt, Shift or Super + key to record a single-stroke shortcut (`Shift+B`, `Ctrl+P`, `F5`), and optionally press a second key combination to record a two-stroke VS Code-style chord (`Ctrl+K Ctrl+S`, `G G`, `Ctrl+K B`). Holding modifier keys alone shows a live preview pill (`Ctrl+Shift+…`) without committing a stroke. Recorded strokes appear as keycap pills (`[Ctrl+K]` `[Ctrl+S]`). Normal application and shell shortcuts pause while recording.
* **Save / Clear / Record again / Escape:** click **Save** to keep a 1-stroke or 2-stroke recording (or press **Enter** once a 2-stroke chord is complete). **Clear** and **Record again** reset the capture box and resume listening. **Escape** clears recorded strokes first, then cancels the dialog when empty. Inline warnings identify exact duplicate and chord-prefix conflicts (including the conflicting action and `When` context) before saving.
* **Record-to-search:** click **Record keys** to pause app shortcuts and press any single-stroke shortcut or two-stroke chord to filter the table by exact or prefix-matching bindings. Press **Escape** or click **Recording keys… (Esc to stop)** to stop recording while keeping the filtered rows visible; click **Clear** (or edit the search box) to return to normal text search.
* **Remove** drops just the selected shortcut. Removing the last one disables the action's keyboard shortcut. The command remains available in its menu or command palette.
* **Reset** restores one action's built-in keys. **Reset all** asks before dropping every override.
* **Origin** distinguishes built-in defaults, user replacements and read-only shell bindings. Collisions (both exact duplicates and chord-prefix shadows such as `Ctrl+K` vs `Ctrl+K Ctrl+S`) identify both actions and prevent the change.

When a chord prefix is pressed during normal use, the status bar displays `Waiting for second key of chord (Ctrl+K …)` until the second key is pressed, Escape cancels it, or the 1.8-second chord timeout expires. A non-matching second key resets pending chord mode and is consumed rather than firing an unrelated shortcut.

V toggles **Reviewed** without moving. Shift+V marks the file reviewed and advances to the next changed file. They have independent action IDs. Alt+M toggles the Markdown split. The shell owns Ctrl+Shift+B for tab visibility.

The command palette, tooltips, active keyboard handler and table use the same effective bindings. Application shortcuts pause during recording, while editing text and while a modal picker owns the keyboard. Selecting read-only source text still permits a review command such as Ctrl+Enter to comment. Picker-local navigation and text editing retain their own keys.

## CLI

These commands need no window. They print JSON by default. Run `teamy-git hotkeys --help` or append `--help` to any leaf command.

| Command | Result |
| --- | --- |
| `teamy-git hotkeys actions` | Catalog of stable IDs, labels, scopes, built-in keys, editability and supported key names |
| `teamy-git hotkeys defaults` | Built-in bindings, even while the user file is invalid |
| `teamy-git hotkeys overrides` | Validated user file with canonical keys |
| `teamy-git hotkeys list` | Resolved JSON path, content revision and effective actions, including disabled ones |
| `teamy-git hotkeys set --action ID --key KEY [--replace OLD]` | Replace all keys or only the named one (supports single strokes and chords like `"Ctrl+K Ctrl+S"`) |
| `teamy-git hotkeys add --action ID --key KEY` | Append one alternative |
| `teamy-git hotkeys remove --action ID [--key KEY]` | Remove that key or unbind the entire action |
| `teamy-git hotkeys reset --action ID` | Delete one override |
| `teamy-git hotkeys reset --all` | Delete all overrides |

All writes also accept `--if-revision REVISION` from `hotkeys list`. Use it when an agent or script acts on a previous read. The revision is a SHA-256 of the original UTF-8 file, or `missing` before its creation. Each successful edit returns the new effective list and revision.

```powershell
$bindings = teamy-git hotkeys list | ConvertFrom-Json
$bindings.actions | Where-Object action -eq 'review.toggleReviewed'
teamy-git hotkeys add --action review.toggleReviewed --key Ctrl+J --if-revision $bindings.revision
teamy-git hotkeys set --action review.toggleReviewed --replace Ctrl+J --key "G G"
teamy-git hotkeys remove --action review.toggleReviewed --key V
teamy-git hotkeys remove --action review.toggleReviewed
teamy-git hotkeys reset --action review.toggleReviewed
```

## Edit keybindings.json

Use **Copy JSON path** or the `path` in `hotkeys list`. The file lives directly in the app home, including when `TEAMY_GIT_HOME` overrides that directory. A missing file uses defaults. Create it in a text editor or save the first override in the GUI or CLI.

```json
{
  "schema_version": 1,
  "overrides": [
    { "action": "review.toggleReviewed", "keys": ["V", "Ctrl+J"] },
    { "action": "review.markReviewedAndAdvance", "keys": ["Shift+J"] },
    { "action": "review.copyRelativePath", "keys": ["Alt+P", "G G"] },
    { "action": "review.findSymbol", "keys": [] }
  ]
}
```

Each action may occur once. Its array replaces the full default set, in order. An empty array explicitly unbinds it. Delete the entry to inherit the defaults again. Each binding is either one simultaneous combination of Ctrl, Alt, Shift and Super with a logical key from `hotkeys actions`, or a two-stroke chord written as two space-separated combinations (for example `"Ctrl+K Ctrl+S"`, `"G G"`, or `"Ctrl+K B"`). Single-stroke entries remain 100% compatible. Names are case-insensitive and written in `Ctrl+Alt+Shift+Super+Key` order. Use `Backtick` for the grave accent, `Plus` for the plus key and `Equals` for the equals key. Sequences longer than two strokes, Escape, unknown fields, unknown IDs, duplicate keys, prefix-shadowing chords (`Ctrl+K` alongside `Ctrl+K Ctrl+S` in overlapping contexts), shell overrides and ambiguous overlapping contexts are rejected. The Windows input backend owns Ctrl+C, Ctrl+V, Ctrl+X, Ctrl+Insert, Shift+Insert and Shift+Delete, including variants with extra modifiers. The existing Ctrl+Shift+X shortcut is recovered on X release after a matching Cut event. It still uses the effective registry and can be removed. The OS can reserve other combinations before they reach an application.

A shortcut or chord may be reused in disjoint contexts. For example Ctrl+T opens the symbol picker inside a review and a new shell tab elsewhere, and `Ctrl+K` in review can coexist with `Ctrl+K Ctrl+S` in the launcher. Removing `review.findSymbol` never turns Ctrl+T into a new-tab action inside a review. The fixed `shell.*` entries describe the host's actual ownership. They are shown with `editable: false`.

The desktop reopens the file about every 400 ms and waits another 120 ms for changed content to settle. This handles atomic editor replacements and same-length writes. Invalid, partial or oversized files (over 256 KiB) leave the last valid bindings active. The status bar and **Hotkeys** show the error. Correct the file or use **Refresh**. No review, draft, open tab or pending key capture is reloaded. A stale capture must be cancelled and reopened.

GUI and CLI writers lock a separate file, read and validate the latest content, stage and flush the replacement, then recheck the original before each rename attempt, including any retries on Windows. An unrelated editor need not honor the lock. A simultaneous external write in the final check-to-rename interval cannot be excluded.

## Review content size

Hold Ctrl and roll the wheel over the diff, source or Markdown viewport. An ordinary wheel scrolls. The header, sidebar and draft editor retain their original size. The toast gives the target size and a clickable reset. The same actions are `review.zoomIn`, `review.zoomOut` and `review.resetZoom`. The default is 15 logical points and the range is 8 through 40. Markdown headings retain their relative sizes. Source and reference text scale, while binary metadata and image pixels keep their native presentation.

```powershell
teamy-git zoom get
teamy-git zoom in
teamy-git zoom out
teamy-git zoom set --size 18
teamy-git zoom reset
```

The preference is shared across tabs, files, **Review & next** and future launches through `reader.json` in the app home. Wheel updates are combined briefly before writing. A pending save checks the previous size so a newer CLI or window change wins. Large wrapped files use the target size directly to avoid repeatedly measuring the whole document.

## Design references

The local VS Code checkout at `1306698e328e5e531f5e632301d30020aa994eff` supplied these examples.

* [KeybindingsRegistry](https://github.com/microsoft/vscode/blob/1306698e328e5e531f5e632301d30020aa994eff/src/vs/platform/keybinding/common/keybindingsRegistry.ts#L125-L205) associates a command ID with primary and alternative keys and a context.
* [KeybindingResolver](https://github.com/microsoft/vscode/blob/1306698e328e5e531f5e632301d30020aa994eff/src/vs/platform/keybinding/common/keybindingResolver.ts#L50-L163) handles removal rules and precedence. Teamy Git uses replacement arrays and rejects overlapping exact and chord-prefix conflicts, so object order cannot silently select a winner.
* [KeybindingService and UserKeybindings](https://github.com/microsoft/vscode/blob/1306698e328e5e531f5e632301d30020aa994eff/src/vs/workbench/services/keybinding/browser/keybindingService.ts#L742-L828) watch file and directory events, coalesce changes and invalidate the resolver. Teamy Git samples bounded file content and swaps one validated registry.
* [Keyboard Shortcuts editor](https://github.com/microsoft/vscode/blob/1306698e328e5e531f5e632301d30020aa994eff/src/vs/workbench/contrib/preferences/browser/keybindingsEditor.ts#L220-L288) and [keybinding editing service](https://github.com/microsoft/vscode/blob/1306698e328e5e531f5e632301d30020aa994eff/src/vs/workbench/services/keybinding/common/keybindingEditing.ts#L49-L114) separate capture and editing, including live chord recording and Record Keys filtering. Here the existing reflected table and the CLI send the same typed edits to a Teamy Git store.

Teamy Git owns the registry. English labels are separate from the serialized names. Capture follows the same focus rule as Teamy Transcriber's `src/ui_egui/views/hotkeys.rs`. The [Teamy desktop CLI guidance](https://github.com/TeamDman/teamy-docs/blob/ff6934746d982d63b39eea7b57e04790750cc411/src/desktop-window-cli.md) and [application configuration guidance](https://github.com/TeamDman/teamy-docs/blob/ff6934746d982d63b39eea7b57e04790750cc411/src/application-configuration.md) inform the separation between window interaction and app-home operations.
