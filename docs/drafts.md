# Save and export local comments

[Teamy Git](../README.md)

Select a passage and press Ctrl+Enter to start a draft. Saved drafts belong to the session. Export a Markdown copy when you want to share it.

The PowerShell examples use `$windowId` from [window list](windows.md#inspect-a-live-window). For the session named `example`, see [Open a review](start-a-review.md).

## Saved views and drafts

Views share session drafts and keep separate layouts. A view change takes the current view revision. Draft changes and comparison updates take the session revision. Read the corresponding `show` report before writing.

```powershell
teamy-git view open --session example --view second
teamy-git view explorer set --session example --view second --visibility hide --if-revision 1
teamy-git view drafts set --session example --view second --visibility show --if-revision 2
teamy-git review gui --session example --view second
```

For a command-line draft, choose a changed UTF-8 file and its head blob ID from `files list`. The start byte is inclusive and the end byte is exclusive. This example uses the first five bytes of a changed README and assumes session revision 1.

```powershell
$files = teamy-git --output-format json files list --session example | ConvertFrom-Json
$blob = ($files.files | Where-Object path -eq README.md).head_blob_id
"Check this heading" | teamy-git draft create --session example --path README.md --blob-id $blob --byte-start 0 --byte-end 5 --body-stdin --if-revision 1
teamy-git draft list --session example
teamy-git draft get --session example --draft $draftId
```

For a removed line or deleted file, choose **base** and use its `base_blob_id` and `base_bytes`. Base means the merge base shown by the diff, or the original folder in a folder review. For a rename, pass the review path in `path`. The saved anchor also includes `old_path`. Omitting `--side` selects head.

```powershell
$diff = teamy-git --output-format json files diff --session example --path README.md | ConvertFrom-Json
$line = $diff.lines | Where-Object { $_.base_bytes -and !$_.head_line } | Select-Object -First 1
if ($line) {
    'Is this removal intentional?' | teamy-git draft create --session example --path $diff.path --side base --blob-id $diff.base_blob_id --byte-start $line.base_bytes.start --byte-end $line.base_bytes.end --if-revision $diff.session_revision --body-stdin
}
```

Set `$draftId` to the ID from the list. Verified draft reports include `lines` with one-based, inclusive `start_line` and `end_line` values on the indicated side. Stale comments omit this range. Use `draft get` for the full body, source anchor and surrounding context. Use `draft update` with `--body-stdin` or `--body-file`, or `draft delete`, with the draft ID and current session revision.

To comment in the reader, select text in a source line or rendered passage and press Ctrl+Enter. A removed line in a unified diff or any selection in the left pane of a split diff uses the base blob. A shared line in a unified diff uses head. Opening a saved base comment on Markdown shows the source alongside the preview.

For `--if-revision`, use `session_revision` to start a comment, mark a file or copy an export. Use `view_revision` to change the layout, show the drafts panel or select a file. Opening a different review from a comparison uses the destination’s `view_revision` in `compare_picker.targets`. After a conflict, run `window show` again and inspect the changes before retrying.

To start a comment from the CLI, select the file first. Use the same side, blob and byte offsets as `draft create`. Use `window comment --side base` for a removed passage. `files list` reports `base_anchorable` and `anchorable` for base and head. The editor snapshot includes the chosen `side`. Omit the body to start typing in the window. Ctrl+S saves the draft locally.

```powershell
$review = teamy-git --output-format json window show --window $windowId | ConvertFrom-Json
$pending = "Check this heading" | teamy-git --output-format json window comment --window $windowId --path README.md --blob-id $blob --byte-start 0 --byte-end 5 --if-revision $review.session_revision --body-stdin | ConvertFrom-Json
teamy-git window capture --window $windowId --out comment.png
teamy-git window editor --window $windowId --action save --if-edit $pending.editor.revision
```

`window comment --draft $draftId` opens an existing draft with the same window and session revision flags. Supplying text via `--body-stdin` or `--body-file` leaves an unsaved edit. The `editor.revision` in `window show` changes on each edit. Use the revision you inspected when you save, discard or reload. Both `discard` and `reload` drop the unsaved text. Reload opens the last saved draft if one exists. Normal window reports omit draft bodies and quotes. Screenshots include visible drafts.

Moving a branch leaves the review pinned. Use `session update-comparison` with `--session`, `--base`, `--head` and `--if-revision` to change it. Stale drafts retain their original anchors. The window reloads saved changes and preserves unsaved text. After a conflict, copy any edits you need before choosing **Reload latest**.

### Export the review as Markdown

Choose **Export…** in Local drafts or press Ctrl+Shift+X. Review the Markdown, toggle **Include excerpts** if needed, then choose **Copy Markdown** or press Ctrl+Enter. Save or discard unsaved edits first. Esc returns to the reader.

```powershell
$preview = teamy-git --output-format json window export --window $windowId --include-quotes | ConvertFrom-Json
# Inspect the open preview before copying. Repeat the same options.
teamy-git window export --window $windowId --include-quotes --copy --if-revision $preview.export.session_revision
teamy-git window export --window $windowId --dismiss
```

Window reports contain counts and options. The preview and its screenshots show the actual text. Copy rechecks the saved review and refuses if it has changed. `copy_requested` means Teamy Git sent the Markdown to the window system.

`draft export` prepares saved comments locally. Nothing is posted. Source quotes and stale comments are omitted by default. Add `--include-quotes` to show selected text, or `--include-stale` to append earlier or unverified notes in their own section. Local folder paths and raw remote URLs are excluded. Draft bodies are Markdown, so review them before sharing.

```powershell
teamy-git --output-format text draft export --session example
$report = teamy-git --output-format json draft export --session example --include-quotes | ConvertFrom-Json
teamy-git draft export --session example --include-quotes --if-revision $report.session_revision --out notes.md
```

The text form is Markdown. JSON includes `markdown` and counts. With `--out`, Teamy Git creates a new UTF-8 file in an existing directory and prints only a receipt. Existing files are left untouched. For a recognized GitHub repository, each verified line label links to the exact commit and path. A comment on the base of a rename points to the earlier name.
