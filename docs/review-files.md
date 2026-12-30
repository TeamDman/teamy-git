# Read a diff and track progress

[Teamy Git](../README.md)

Choose a file, navigate its changes and mark it reviewed. To compare the source with rendered Markdown or follow a citation, see [Markdown and pinned files](markdown.md).

The PowerShell examples use `$windowId` from [window list](windows.md#inspect-a-live-window). For the session named `example`, see [Open a review](start-a-review.md).

- [Read the comparison](#read-the-comparison)
- [Resize the reading panes](#resize-the-reading-panes)
- [Browse a folder tree](#browse-a-folder-tree)
- [Scroll and reveal without opening a tab](#scroll-and-reveal-without-opening-a-tab)
- [Move through files with the keyboard](#move-through-files-with-the-keyboard)
- [Find changes](#find-changes)
- [Track review progress](#track-review-progress)
- [Read a source diff](#read-a-source-diff)
- [Find in the current file](#find-in-the-current-file)
- [Search changed files](#search-changed-files)

## Read the comparison

Open **Reader** in the review sidebar for the Explorer, preview tabs and resizable draft pane. Use **Change list** or **Change tree** for the full inventory. On short windows, **Filters** contains the extra file filters and **More** contains commands that would crowd the diff.

New views open the first changed file. For mdBook reviews where the first file is `SUMMARY.md`, a changed Markdown chapter in that book opens first if available. The file list keeps its original order. Reopening a saved view restores your selection.

Select text within one passage or table cell and choose **Comment** or press Ctrl+Enter. A green bar marks added passages. Inline shading marks additions within a passage. Click a red deletion marker to open **Both** at the original line. Select the removed text to comment on it. Alt+Left returns to your reading position. For an ambiguous selection, choose **Source** and select the exact characters.

Ctrl+Tab and Ctrl+Shift+Tab cycle through open files. Each open tab in the live window remembers its source line, column, Markdown heading and reading position. Closing a tab or replacing the pinned comparison clears its saved position. Close a tab with its ×, a middle click, or Ctrl+W. Right-click a tab to keep only that file. Ctrl+Shift+W closes all file tabs. These commands leave local drafts untouched. Ctrl+P reopens a file after closing the last tab.

When you switch files, the window keeps highlighting ranges for up to eight other open tabs within an 8 MiB budget. Returning to a tab still reads the pinned blobs. Closing a tab releases its ranges. Changing the line-ending comparison or the pinned revisions clears this cache.

```powershell
teamy-git window tab --window $windowId --action next --if-revision 4
teamy-git view tab --session example --action close --path README.md --if-revision 5
```

Both commands accept `next`, `previous`, `close`, `close-others` or `close-all`. Supply the current view revision from `window show` or `view show`. `close` and `close-others` default to the active file and accept `--path`.

Use Ctrl+Shift+E for Files, Ctrl+Shift+D for Drafts and Ctrl+Shift+M for Markdown or source. Outside text input, backtick moves to the next file, Shift+backtick moves back and Ctrl+R reloads saved state. New views start with Drafts hidden to leave more space for the document.

## Resize the reading panes

Drag a divider at the edge of **Changed files**, **Drafts**, or the **Source** pane in **Both**. Double-click a divider to restore its default. Each view remembers its own proportions. A small window can temporarily limit a pane's size to leave room for the reader.

```powershell
$window = teamy-git --output-format json window show --window $windowId | ConvertFrom-Json
teamy-git window layout set --window $windowId --explorer-percent 18 --drafts-percent 25 --source-percent 35 --if-revision $window.view_revision

$view = teamy-git --output-format json view show --session example | ConvertFrom-Json
teamy-git view layout set --session example --reset --if-revision $view.view_revision
```

Use whole percentages. Changed files defaults to 22% of the available Reader width (10–50%) and Drafts to 28% (15–50%). Their saved total cannot exceed 85%. Source defaults to half the document area (25–75%). On a narrow screen the source share applies to height. Omitted values stay unchanged. `--reset` restores all three. The `split_ratios` in `view show` and `window show` give these preferences as fractions.

## Browse a folder tree

Open **View & sort** (or **View** in a narrow pane) and choose **Flat list** or **Folder tree**, or press Ctrl+Shift+L to switch layouts. Click a folder to expand or collapse it. The number at the right shows its file count, then reviewed files out of the total once you mark something. Hover for the full path and line totals. With an active filter the sidebar temporarily lists matching files. Clear the filter to return to your open folders. Ctrl+Shift+R clears filters and reveals the current file in the tree.

The **Tree** layout keeps chains like `main/java/ca/teamdman` on one row. Folder totals cover every changed file below them, even while collapsed. The order of files matches `files list`. Expand a branch by its full path or a component prefix in a compacted chain. A collapsed branch closes its descendants too. Opening a file or switching tabs reveals the new selection. The layout and open folders belong to the saved view.

```powershell
$view = teamy-git --output-format json view show --session example | ConvertFrom-Json
teamy-git view explorer set --session example --layout tree --if-revision $view.view_revision
teamy-git files tree --session example
teamy-git files tree --session example --all --offset 0 --limit 250
teamy-git files tree --session example --kind modified --status pending
```

`files tree` pages through visible rows and defaults to 100 per page. The limit ranges from 1 to 1,000. `--all` expands folders temporarily. The `--query`, `--kind`, `--status` and `--content` filters also reveal matching branches and recalculate their counts. These reports leave the view untouched.

Use `view explorer rows --session example` to inspect the saved Explorer in its actual list or tree layout. Use `--view` for another view. The default `--range expanded` excludes descendants of collapsed folders and still works when the pane is hidden. The pair `kind` and `path` identifies a row even when a directory replaces a file. `number` is one-based in the expanded sequence. `--offset` skips rows in the requested range and `--limit` defaults to 100 (1–1,000). A saved `--range viewport` returns no rows and reports `no-window` or `hidden`.

Use one option per `view explorer set` action. Use `--visibility show` or `--visibility hide` to toggle the sidebar. Use `--layout list` or `--layout tree` to show a layout. Folder actions include `--expand path`, `--collapse path`, `--expand-all`, `--collapse-all` and `--reveal`. Each shows the tree. Read the current view revision before each change. Use `--view` to target a named view.

Use the same options with `window explorer set` to update a running reader. `window show` includes the saved layout and expanded directories. `visible_tree_rows` counts the rows you can scroll through while the tree is showing.

`window explorer rows --window $windowId` reads that window's attached review, including temporary filters. `saved_layout` preserves the tree setting while `layout` follows the actual list of matches. Add `--range viewport` to get only rows intersecting the scroll area, including partially visible rows. A hidden pane, empty result or fully clipped area has no viewport rows and reports `hidden`, `empty` or `clipped` respectively.

Visible rows include `paint.display_label`, parent and badge text, the full rectangle and the visible portion. Coordinates are physical pixels from the upper left of the client area. Right and bottom edges are exclusive. `viewport.frame` identifies the measured layout pass. A later PNG is a separate frame and can differ if the window changes. Inspecting rows leaves the selection, tabs, filters and command palette alone and saves no image.

When files in a folder would have the same shortened name, the Explorer looks for words that distinguish them. For example, two rows that would both read `Client…Screen.java` can show `…Manager…` and `…SigningKeys…`. Hover for the full path. For scripts, use `path` and `label` for the original path and name. Only `paint.display_label` changes with the pane width.

```powershell
$live = teamy-git --output-format json window show --window $windowId | ConvertFrom-Json
teamy-git window explorer set --window $windowId --if-revision $live.view_revision --reveal
teamy-git window explorer rows --window $windowId --range viewport
```

## Scroll and reveal without opening a tab

Use `window explorer scroll` or `view explorer scroll` with one of `--rows -12`, `--to path/to/file` or `--folder path/to/directory`. Read the view revision first. Live movement starts at the first intersecting row. Saved movement starts at `explorer_anchor` or the beginning. At the bottom, the window keeps the last page full. The actual first row can be earlier than the requested anchor.

```powershell
$rows = teamy-git --output-format json window explorer rows --window $windowId | ConvertFrom-Json
$next = teamy-git --output-format json window explorer scroll --window $windowId --rows 12 --if-revision $rows.view_revision | ConvertFrom-Json
teamy-git window explorer set --window $windowId --reveal-path README.md --if-revision $next.view_revision
```

Scrolling requires a visible pane and a row in the current layout. `--reveal-path` takes a changed file, shows the tree and opens its ancestors. It keeps the current selection, tabs and reading position. Use `--reveal` to return to the selected file. Both reveal actions clear the live filter. Explicit unfiltered scroll destinations are saved by path and kind in that view. Scrolling filtered matches is temporary.

## Move through files with the keyboard

Press Ctrl+E to focus the current file, or press Ctrl+P, type a filter and press Down to focus the first match. A thin teal outline marks keyboard focus. The filled row marks the open file.

- Up and Down move one row. Home, End, Page Up and Page Down move farther.
- Right expands a folder or enters its first child. Left folds an open folder or moves to the parent.
- Enter or Space opens a file or toggles a folder. Escape clears row focus.

Use `window explorer focus` to perform the same actions. `--to` addresses a changed file and `--folder` addresses a folder in the current rows. `--action` accepts `current`, `first`, `last`, `next`, `previous`, `page-up`, `page-down`, `left`, `right`, `open` and `clear`. Moving focus in an open pane leaves the saved view alone. Showing a hidden pane, changing a folder or opening a new file updates the view revision.

```powershell
$w = teamy-git --output-format json window show --window $windowId | ConvertFrom-Json
$w = teamy-git --output-format json window explorer focus --window $windowId --action next --if-revision $w.view_revision | ConvertFrom-Json
$w.explorer_focus
teamy-git window explorer rows --window $windowId --range viewport
teamy-git window explorer focus --window $windowId --action open --if-revision $w.view_revision
```

## Find changes

Press Ctrl+P to search changed files. Every word must match the current or previous path, in any order. Search ignores case and accepts either slash. Use Enter for the first match, Esc to clear, or choose Added, Modified, Renamed or Deleted. Previous and Next follow the filtered list.

```powershell
teamy-git files list --session projections --query "main/java ast" --kind modified
teamy-git window filter --window $windowId --query "main/java ast" --kind modified
teamy-git window filter --window $windowId
```

The last command clears the live filter. Filtering leaves the saved view and current selection unchanged. The changed-file report distinguishes the number of lines removed (`deleted_line_count`) from the number of deletion ranges (`deletion_count`).

## Track review progress

Check **Reviewed** in the file header or press V outside text input to toggle without moving. Choose **Review & next** or press Shift+V to mark the current file reviewed and advance. [Customize shortcuts and content size](hotkeys.md). The file list shows checkmarks, session progress and a filter for pending or reviewed files. Each view shares the session’s marks. Marking a file leaves it open even if the filter hides it. Backtick continues with the next matching path.

```powershell
$state = teamy-git --output-format json window show --window $windowId | ConvertFrom-Json
teamy-git window mark --window $windowId --path $state.selected_file --status reviewed --if-revision $state.session_revision
teamy-git window filter --window $windowId --status pending
teamy-git window step --window $windowId --direction next --if-revision $state.view_revision
teamy-git files list --session $state.session_id --status reviewed
$session = teamy-git --output-format json session show --session $state.session_id | ConvertFrom-Json
teamy-git session mark --session $state.session_id --path $state.selected_file --status pending --if-revision $session.session_revision
```

Repeat `--path` to mark several changed files together. A missing file or stale session revision rejects the entire batch. Repeating an existing mark leaves the revision unchanged. `session show` lists `reviewed_files`. In `files list`, unmarked files omit `status` and count as pending. Updating the comparison to different pins clears review marks and retains drafts. These marks stay local.

## Read a source diff

`files list` and `files diff` include `base_mode` and `head_mode`. The reader calls out executable-bit changes and renames. For a submodule the object IDs refer to its commits, so Teamy Git can show a changed or deleted gitlink without opening the submodule.

The reader shows old and new line numbers side by side. Red rows show removals and green rows show additions. Select text on either side to copy it or leave a local draft. Code files always use source view. Switching back to a Markdown file restores the view’s Markdown preference. `window show` reports the effective mode.

For Super Factory Manager programs (`.sfm` and `.sfml`), the built-in highlighter recognizes case-insensitive instructions, timer quantities, resource patterns, tags, comments and quoted strings. It colors incomplete programs without executing them. A resource expression such as `INPUT 12 WITH #forge:ingots FROM chest` shows the quantity and tag separately. Two dashes start a comment outside a quoted string. These are lexical hints, independent of the Minecraft target. If a line would exceed 4,096 ranges or a file would exceed 131,072 ranges, highlighting stops before that line. Text and draft anchors stay intact.

Arborium highlights Java, JavaScript, JSON, Markdown source, Rust, TOML and TypeScript. The reader parses the base and head separately, including multiline comments. Use `files diff --syntax` to include the same tokens. Each `syntax` entry gives a `kind` and a half-open UTF-8 byte range relative to that row’s text. Unstyled rows omit the field.

In SFM Java templates the reader distinguishes standalone control tags such as `{% if features.dev_core %}` from ordinary Java. The CLI marks the delimiters and control word with `template` and the expression with `template-argument`. The original indentation, text and line positions remain available for selection and comments. No template code runs.

For templates recognized by declaration lookup, the Java parser sees each alternative in the original byte ranges. This preserves colors for alternative method signatures, fields, records and shared bodies. The extra work is bounded to 4 MiB of included source across passes and 524,288 retained token ranges per side. Above those limits the reader highlights Java once with the directive lines blanked, then adds the directive colors.

Press F7 or Shift+F7 to move between runs of changes. Ctrl+G accepts a head line (`190`), a base line (`-337`) or a change number (`#8`). Use `190:8` or `-337:12` for a particular column. Columns count Unicode scalar values from one, including the position just after the line’s last character. Both line numbers stay visible during horizontal scrolling. Within a source diff, navigation wraps without changing the saved view revision. From a rendered Markdown preview, Ctrl+G, F7 and Shift+F7 open **Both** at the target. From the CLI, pass `--if-revision` to do the same. This saves one layout change. An invalid target leaves the preview as it was. `window show` includes the last target in `source_position`.

```powershell
teamy-git window jump --window $windowId --line 190
teamy-git window jump --window $windowId --base-line 337 --column 12
# From a Markdown preview, reveal source alongside it with a revision check.
$reader = teamy-git --output-format json window show --window $windowId | ConvertFrom-Json
teamy-git window jump --window $windowId --base-line 3 --if-revision $reader.view_revision
teamy-git window jump --window $windowId --change next
```

```powershell
teamy-git --output-format json files diff --session projections --path main/java/ca/teamdman/sfml/ast/InputStatement.java --context 3
```

A stronger background in the reader marks the changed parts of paired lines. Labels for LF, CRLF or a missing final newline make changes to line endings visible. Add `--inline` to `files diff` to see the same comparisons. A paired line has an `inline.counterpart_line` on the other side, `ranges` of changed UTF-8 bytes within this line, and `ending_changed` for newline-only differences. These ranges are half-open and exclude line endings. A pure insertion or removal has no partner. Teamy Git bounds the extra work on very large replacements, so a line can have no marks even when its text changed. You can combine this with `--syntax` and `--context`.

To review a CRLF-to-LF conversion alongside code edits, align the terminators first.

```powershell
teamy-git files diff --session minecraft --path main/java/ca/teamdman/sfm/client/screen/ManagerScreen.java --eol ignore-crlf --split --context 3
```

Both `files diff` and `files variants` default to `--eol exact`. With `--eol ignore-crlf`, a shared line keeps its original head `ending` and reports `base_ending` if different. The `aligned_crlf_lines` count covers all such matches before folding context. Each side still has its original line numbers and byte offsets. A missing final newline, blank line, trailing space or lone carriage return remains a change. File list totals stay exact.

Use `--split` for aligned columns. This implies `--inline` and adds `split_rows`. Each row has `base_index` and `head_index`, zero-based references into the returned `lines`. A blank side has no index. Both columns point to the same row for unchanged text. Alignment is computed before context filtering.

```powershell
teamy-git files diff --session projections --path main/java/ca/teamdman/sfml/ast/InputStatement.java --split --context 3
$view = teamy-git --output-format json view show --session projections | ConvertFrom-Json
teamy-git view diff set --session projections --layout split --context 3 --if-revision $view.view_revision
```

In a source diff, choose **Unified** or **Split** next to Reviewed. Ctrl+Shift+S switches the layout. Split places base on the left and head on the right, with shared scrolling and fixed line numbers. Copy text from either side. Select head text to start a draft.

In the reader’s **Unified** or **Split** menu, check **Align CRLF and LF**. The path bar counts visible edits across the whole file and tells you how many lines matched across different endings. The sidebar keeps the **Raw** totals. The setting applies to the saved view. In **Diff versions** it lasts only for the current comparison.

```powershell
$view = teamy-git --output-format json view show --session minecraft | ConvertFrom-Json
teamy-git view diff set --session minecraft --eol ignore-crlf --context 3 --if-revision $view.view_revision
$state = teamy-git --output-format json window show --window $windowId | ConvertFrom-Json
teamy-git window diff set --window $windowId --eol ignore-crlf --context 3 --if-revision $state.view_revision
```

Use `--eol exact` to see every ending change again. For an open two-version diff use `window variants --window $windowId --eol ignore-crlf`. The last line target and history retain the original side, line and column after realignment.

Press Alt+Z to toggle word wrap. The layout menu lets you choose **Wrap Markdown only** (the default), **Wrap all files**, or **No word wrap**. Use `--wrap auto`, `--wrap on` or `--wrap off` in `view diff set` and `window diff set`. Wrapped text keeps the same source lines, columns and draft bytes. In a split diff each pair takes the height of its taller side.

Ctrl+Shift+H switches between the full file and three lines of surrounding context. The layout menu also offers changes only and ten lines of context. Click **Show unchanged lines** to expand a hidden run. Jump, Find, and draft navigation can reveal a target in hidden context. These temporary expansions stay in this reader. Changing the context resets expansions and keeps the current target visible.

The saved `diff` settings belong to the view. Use `--layout unified` for one column, `--layout split` for two, and `--full` to restore all unchanged lines. The settings you omit stay in place. Read the current view revision before each update.

To change the live reader in place, use `window diff set` with the current view revision. `window show` includes `diff`, `displayed_source_rows` (including gaps), `hidden_context_lines`, and the targeted `source_position.side`. Expand a gap using a head line that falls inside it. This leaves the saved revision unchanged.

```powershell
$live = teamy-git --output-format json window show --window $windowId | ConvertFrom-Json
teamy-git window diff set --window $windowId --layout split --context 3 --wrap on --if-revision $live.view_revision
teamy-git window diff expand --window $windowId --line 24
```

Omit `--context` for the full file, or use `--context 0` for changes alone. This command returns source text. Each row has one-based `base_line` and `head_line` numbers. Additions have no base number and removals have no head number. The `ending` field distinguishes `lf`, `crlf` and `missing`. Use `base_bytes` and `head_bytes` to locate nonempty text in each pinned blob. Their ends are exclusive and exclude the line terminator.

## Find in the current file

Use **Ctrl+F** or **Find**. A selection fills in the search text. **Aa** matches case and **Word** skips occurrences inside longer identifiers. Use Enter or F3 for the next match, Shift+Enter or Shift+F3 for the previous match and Esc to close. Navigation wraps.

```powershell
teamy-git window find --window $windowId --text "Program Manager"
teamy-git window find --window $windowId --direction previous
teamy-git window find --window $windowId --pick 1
teamy-git window find --window $windowId --text "run" --case-sensitive --whole-word
teamy-git window find --window $windowId --dismiss
```

In a Markdown preview, the search follows displayed text within each paragraph, heading or table cell, including phrases that span different styles. In source mode it follows the visible diff, including removed lines. Search accepts one line of literal text up to 1,024 UTF-8 bytes. It shows up to 100,000 matches and reports `truncated` if there are more.

`window show` includes `find` with the selected number and column. A Markdown `block` number counts the displayed blocks and individual table cells from one. In source view, `source_position` identifies the selected line. Search leaves the saved view revision unchanged. Changing documents or render modes closes the bar.

## Search changed files

Use `files search` to look through pinned source, including Markdown syntax and removed lines. Matching is literal and ignores case by default. Use `--case-sensitive` or `--whole-word` to narrow the results.

```powershell
teamy-git files search --session projections --text onInputStatementExecution
teamy-git files search --session projections --text "return;" --changes-only --side base --kind modified
teamy-git files search --session projections --text "run" --query main/java --status pending --limit 50 --offset 50
```

The path filters match `files list`. Both `files search` and `files checks` accept `--eol ignore-crlf` to use the same alignment as `files diff`. Window searches and checks follow that view’s current alignment. Changing alignment invalidates earlier search results. With `--side base`, selecting a shared match jumps to its original base line. Use `--path` for one changed file. By default, context lines are counted once, with both line numbers. Restrict results with `--side head`, `--side base`, or `--changes-only` for additions and removals. Unreadable text and binary files without a listing are excluded from `files_searched`.

Results follow path and diff order. Each occurrence has a one-based number and column and a short source excerpt. `line_bytes` is relative to that row. `preview_bytes` marks the visible portion of the match in the excerpt. `base_bytes` and `head_bytes` give the half-open UTF-8 byte range of the match on each available side. `match_count` and `files_with_matches` cover the whole search. Pages return 100 matches by default. Use `--offset` to skip occurrences and `--limit` to request 1–1,000 matches.

In a [JAR review](jar-reviews.md), cross-file search also includes the default bytecode listings and the ZIP report. A match with `listing` uses display line numbers and has no blob byte ranges. `truncated_listings` counts listings that reached the row or byte limit. Use Ctrl+F for the current method, raw bytes or generated Java.

Press **Ctrl+Shift+F** or click the search icon beside **Changed files**. The window uses the file filters already in effect, even when the file panel is hidden. Press Enter to search, use ↑ and ↓ to select, then Enter to open the match. Press Esc to dismiss. Reopen the dialog to resume at the same result. Changing the comparison or file filters invalidates the results.

```powershell
$results = teamy-git --output-format json window search --window $windowId --text onInputStatementExecution | ConvertFrom-Json
if ($results.search_picker.visible_count) {
    teamy-git window search --window $windowId --pick $results.search_picker.selected_number --if-revision $results.view_revision
}
teamy-git window search --window $windowId
teamy-git window search --window $windowId --dismiss
```

Window pages contain up to 100 results. Use `--page next` or `--page previous` while results are open, or `--offset` with `--text`. Only numbers on the open page are available to `--pick`. Opening a result switches to source and positions the find bar at that occurrence when it is within the bar’s match limit. F3 then visits all matches in that file.
