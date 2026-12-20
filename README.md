# Teamy Git

Teamy Git reviews local commits, public GitHub pull requests, source folders and JVM builds. It reads pinned Git objects and saves drafts and view settings under the application home. It leaves the working tree, index and refs alone.

Double-click `teamy-git.exe` or run `teamy-git` or `teamy-git gui` to reopen the most recently updated session. If there’s no saved session or it can’t reopen, the **New review** launcher opens. Press Ctrl+O in a review to return here.

Choose **Commits** and drop a repository folder or use **Browse**. Choose a revision from the local branches, tags and commit history, or type one directly. Drop two folders or [two JAR builds](docs/jar-reviews.md) to compare them. **More options** exposes session naming and optional commit metadata. Ctrl+Enter opens the review. Esc closes a picker.

## Find a command

Press **F1** or **Ctrl+Shift+P** on the launcher or in a review. Type part of a command, shortcut or CLI spelling. Use ↑ and ↓ to choose, Enter to run and Esc to return. Unavailable actions explain what to open or select first. Ctrl+P finds a repository on the launcher and a changed file in a review.

You can inspect the same filtered actions from PowerShell. Each `cli` field is a command hint. Use that command’s `--help` for the required arguments, including the window ID and any revision checks.

```powershell
$windowId = (teamy-git --output-format json window list | ConvertFrom-Json).windows[0].window_id
$state = teamy-git --output-format json window commands --window $windowId --query 'Ctrl+P' | ConvertFrom-Json
$state.command_palette.commands | Format-Table
teamy-git window commands --window $windowId --dismiss
teamy-git window reload --window $windowId
```

Opening the palette from the CLI never runs the selected command. Show, capture and resize leave the palette open. A direct action like `window reload` closes it. Reload refreshes recent sessions in the launcher or reads the attached session and view again.

## Open a review

Run these PowerShell commands in a repository with at least two commits. Branches, tags, revision expressions and unambiguous short IDs resolve locally to pinned commits. The example creates a session named `example` and its first view, `default`.

```powershell
teamy-git repo browse --path ..
teamy-git repo inspect --repo . --from HEAD --limit 25
teamy-git review open --repo . --base HEAD^ --head HEAD --session example
teamy-git session list
teamy-git session show --session example
teamy-git files list --session example
teamy-git view show --session example
teamy-git review gui --session example
```

`repo inspect` lists local branches, tags, remote-tracking branches and a page of first-parent history. Restrict it with `--kind branch|tag|remote|commit`. In a query, every word must match the same full ref name or the same commit's ID, author and subject taken together. The search ignores case.

```powershell
teamy-git repo inspect --repo . --kind tag --query '1.21 4.34'
teamy-git repo inspect --repo . --kind commit --from main --query 'TeamDman docs'
```

The commit limit applies **before** filtering. Pass the returned `next` ID to `--from` to search the next page, even when this page has no matches. Reference-only searches return all matching names in one call.

### Choose a revision in the launcher

In **Commits**, choose a repository and click **Choose** beside either revision. In **Folders**, you can do the same for a Git base. **All** starts with the loaded commits followed by the repository's refs. Ctrl+1 through Ctrl+5 switch between All, Commits, Branches, Tags and Remotes. Type a query, then use ↑, ↓, Page Up, Page Down, Ctrl+Home or Ctrl+End. Enter or a double click fills the side you opened.

Select a ref and press Alt+Right or **Browse history** to follow its first-parent commits. **Load older** or Ctrl+Page Down continues from the last loaded page. Esc or Alt+Left restores your search and selection. **Just this commit** fills both sides with the commit and its first parent. It requires a local parent, commit mode, and empty PR and merge base fields. Swapping sides keeps a selected commit's subject with its ID.

The same picker is available in a running launcher. These commands browse the current repository's history without opening a review.

```powershell
teamy-git window launcher --window $windowId --mode commits --repo (Get-Location).Path --picker head-revision
teamy-git window revisions --window $windowId --kind commit --action next
$state = teamy-git --output-format json window show --window $windowId | ConvertFrom-Json
$choice = $state.revision_picker.selected
if ($choice.first_parent) {
    teamy-git window revisions --window $windowId --to $choice.value --action single
}
```

`window revisions` updates the existing picker. Use `--kind` or `--query` to narrow the list. `--to` focuses a full ref name or a full commit ID in those results. `--action` accepts `current`, `first`, `last`, `previous`, `next`, `page-up`, `page-down`, `history`, `older`, `back`, `choose` and `single`. The `revision_picker` report includes the selected item, its one-based position and the next history cursor. Inspect `commit_form` before using `window submit --window $windowId` to start the review.

### Read the comparison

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

### Read Markdown beside its source

Choose **Both** from the **Preview** menu or press Ctrl+Shift+B. On a narrow screen the preview moves below the source. Ctrl+Shift+B again returns to the preview. The two panes scroll independently. Jumping to a heading moves both panes. Clicking a source line or using Ctrl+G reveals the corresponding passage where one exists.

Ctrl+F searches the diff in this mode, including removed text, Markdown punctuation and link destinations. The preview highlights the current match if the text is visible there. Select text in either pane to draft a comment on the same pinned head. A source selection stays exact even for a URL that appears only as linked text in the preview.

```powershell
$window = teamy-git --output-format json window show --window $windowId | ConvertFrom-Json
teamy-git window render-mode set --window $windowId --mode split-markdown --if-revision $window.view_revision
teamy-git window find --window $windowId --text "Program Manager"
```

Use `view render-mode set --session example --mode split-markdown --if-revision 1` to set the saved preference without a live window. Both commands also accept `rendered-markdown` or `plain-source`. The source pane uses the saved diff layout and context settings.

### Resize the reading panes

Drag a divider at the edge of **Changed files**, **Drafts**, or the **Source** pane in **Both**. Double-click a divider to restore its default. Each view remembers its own proportions. A small window can temporarily limit a pane's size to leave room for the reader.

```powershell
$window = teamy-git --output-format json window show --window $windowId | ConvertFrom-Json
teamy-git window layout set --window $windowId --explorer-percent 18 --drafts-percent 25 --source-percent 35 --if-revision $window.view_revision

$view = teamy-git --output-format json view show --session example | ConvertFrom-Json
teamy-git view layout set --session example --reset --if-revision $view.view_revision
```

Use whole percentages. Changed files defaults to 22% of the window (10–50%) and Drafts to 28% (15–50%). Their saved total cannot exceed 85%. Source defaults to half the document area (25–75%). On a narrow screen the source share applies to height. Omitted values stay unchanged. `--reset` restores all three. The `split_ratios` in `view show` and `window show` give these preferences as fractions.

### Browse a folder tree

Choose **List** or **Tree** next to Changed files, or press Ctrl+Shift+L to switch layouts. Click a folder to expand or collapse it. The number at the right shows its file count, then reviewed files out of the total once you mark something. Hover for the full path and line totals. With an active filter the sidebar temporarily lists matching files. Clear the filter to return to your open folders. Ctrl+Shift+R clears filters and reveals the current file in the tree.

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

### Scroll and reveal without opening a tab

Use `window explorer scroll` or `view explorer scroll` with one of `--rows -12`, `--to path/to/file` or `--folder path/to/directory`. Read the view revision first. Live movement starts at the first intersecting row. Saved movement starts at `explorer_anchor` or the beginning. At the bottom, the window keeps the last page full. The actual first row can be earlier than the requested anchor.

```powershell
$rows = teamy-git --output-format json window explorer rows --window $windowId | ConvertFrom-Json
$next = teamy-git --output-format json window explorer scroll --window $windowId --rows 12 --if-revision $rows.view_revision | ConvertFrom-Json
teamy-git window explorer set --window $windowId --reveal-path README.md --if-revision $next.view_revision
```

Scrolling requires a visible pane and a row in the current layout. `--reveal-path` takes a changed file, shows the tree and opens its ancestors. It keeps the current selection, tabs and reading position. Use `--reveal` to return to the selected file. Both reveal actions clear the live filter. Explicit unfiltered scroll destinations are saved by path and kind in that view. Scrolling filtered matches is temporary.

### Move through files with the keyboard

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

## Review a public GitHub pull request

Choose **GitHub**. Paste a pull request link, or enter a repository and choose **Browse PRs**. Filter open pull requests by number, title or branch. Choose a result and press Ctrl+Enter to open the review in place. Typing a link validates its shape locally. Browsing and opening contact GitHub.

```powershell
$pr = 'https://github.com/TeamDman/teamy-docs/pull/4'
teamy-git repo pulls --repo TeamDman/teamy-docs --page 1
teamy-git review github --url $pr --inspect
teamy-git review github --url $pr --session docs-pr-4
teamy-git files list --session docs-pr-4
teamy-git review gui --session docs-pr-4
```

To control the same launcher from a terminal, get its ID from `window list` and use the following commands.

```powershell
teamy-git window launcher --window $windowId --mode github --url TeamDman/teamy-docs --picker pulls --query '4'
teamy-git window launcher --window $windowId --mode github --url $pr
teamy-git window submit --window $windowId
```

A copied Files changed link or `'TeamDman/teamy-docs#4'` works too. `--inspect` looks up the pull request and its merge base without saving a session. Opening it downloads the pinned base, merge base and head as a shallow bare repository under `TEAMY_GIT_HOME/pulls`. The comparison uses the merge base and head. Saved sessions open offline. Open a fresh session to see later pushes.

These requests are anonymous and subject to GitHub’s public rate limits. No local checkout, GitHub CLI login or token is needed. For a private or offline repository with both commits locally, use `review open` with `--pr` and `--remote-url`. Drafts remain on this computer.

## Find local projects

`teamy-git locate` accepts the search and catalogue flags of `locate-git-projects-on-my-computer`. Output is one path per line at a terminal or a JSON array when piped. Use `--catalogue` to include marker evidence, Git directories, worktree associations, cache classification and coverage limits. Catalogue results contain local paths, identities and URLs.

```powershell
teamy-git locate --name teamy_docs --name teamy-git
teamy-git locate --catalogue --author TeamDman --ahead-or-dirty
teamy-git locate --root 'G:\Programming\Repos\teamy-git' --root 'G:\Programming\Repos\teamy-docs' --status
teamy-git locate --include-cargo-cache --name arborium --activity 7days
```

The default search calls `teamy-mft query --no-daemon` on PATH. It reads the published index without refreshing it. For new or unindexed projects, repeat `--root` to scan specific folders directly. Direct scans skip links, junctions, `node_modules` and tagged Cargo target caches. Both modes exclude the selected Cargo home before enrichment unless you pass `--include-cargo-cache`. Override that location with `--cargo-home`.

Name and author searches ignore case. Names also treat `-` and `_` alike. The metadata tests (`--name`, `--author`, exact `--url`) are alternatives. Each supplied status filter (`--ahead`, `--dirty`, `--ahead-or-dirty`, `--no-upstream`) must hold. Ahead means a local commit is unreachable from every remote ref. Dirty includes staged changes, unstaged changes and non-ignored untracked files. Status is read by `gix` on request. Use `--status` to get both fields without filtering. A null field means unknown or unrequested. External filters and nested submodule status checks are disabled.

### Keep a workspace

```powershell
teamy-git workspace add --root 'G:\Programming\Repos\teamy-git' --root 'G:\Programming\Repos\teamy-docs'
teamy-git workspace list
teamy-git repo list --workspace --query 'teamy docs'
teamy-git locate --workspace --name teamy_git --status
teamy-git workspace remove --root 'G:\Programming\Repos\teamy-docs'
```

Workspace roots are folder references stored in `workspace.json` under the app home. Removing a root leaves its files untouched and works after the folder disappears. An empty `--workspace` fails without searching other drives.

On the launcher, use **Add folder** or browse a saved root from the sidebar. Ctrl+P opens **Find repository**. Type a few path fragments, move with the arrow keys and press Enter to fill the repository field. **This PC** queries the published index. To preview those same results through the CLI, use `window launcher --window $windowId --picker workspace --query teamy` or `--picker projects` for the index. The live snapshot reports the workspace root count and number of matching repositories.

`repo list` returns checkout candidates from Git markers. Use it for quick path searches. `locate` also reads Cargo package and Git metadata. Both commands accept `--workspace`, repeated `--root` paths, or no scope for Teamy MFT. A path from a published index can be stale. Use `repo inspect` to check the current repository and its revisions.

## Propose a checkout path

```powershell
teamy-git source propose --repo-url https://github.com/TeamDman/teamy-docs.git --clone-root 'D:\Repos'
```

The locator’s `source propose` command accepts HTTPS, SSH and `git@host:owner/repo` addresses. It returns an encoded destination beneath the absolute root. It never connects, checks existence or creates a directory.

## Compare JAR builds

Choose **JARs** or drop two local builds into the launcher. Use the file tree and entry filters to review changed resources, class declarations, bytecode and line numbers. Choose a JVM method by name and descriptor. Packaging changes have a separate ZIP report. The comparison reads both inputs as data. No Java installation is needed.

```powershell
teamy-git repo browse --jars --path .\build\libs
teamy-git review jars --base .\build\libs\base.jar --head .\build\libs\head.jar --session builds
teamy-git files list --session builds --jar-kind bytecode
teamy-git review gui --session builds
```

Use **Match versions** for the same filenames in sibling Gradle or Maven build folders. Check the versions to compare, then press Ctrl+Enter to see which entries differ across targets. Use `review pairs --jars` to preview and `review batch --all-jars` to save every match. Group changes to a class by JVM name and descriptor with [`session methods`](docs/jar-reviews.md#which-methods-changed-across-the-builds).

See [Review two JAR builds](docs/jar-reviews.md) for raw bytes, optional Java source with a local Vineflower provider, background captures, limits and reproducible checks.

## Compare generated source folders

Use two matching source roots to review generated code without making a commit in either project.

```powershell
teamy-git review folders --base .\sfm-4.35.0\mc-1.21.1\src --head .\sfm-dev\mc-1.21.1\src --session projections
teamy-git files list --session projections
teamy-git review gui --session projections
```

For parallel version directories, list matching subfolders before taking a snapshot. This example runs in the SFM `projections` directory.

```powershell
teamy-git review pairs --base .\sfm-4.35.0 --head .\sfm-dev
teamy-git review folders --base .\sfm-4.35.0 --head .\sfm-dev --pair mc-1.21.1/src --session mc-1-21-1
```

`review pairs` lists matching child names, the shared `src` path where available, and folders found on only one side. Use `--query '1.21 src'` to filter. It skips links and `.git` inside the roots and reads no file contents. Pass an exact `source` value to limit the review to source code, or a `name` to include the entire child folder. An unknown key fails before a snapshot is created.

In **Folders**, choose the two parent folders and click **Match subfolders**. Filter by version, use ↑ and ↓, then press Enter. When both sides have a `src` folder, Enter selects it. **Whole folder** includes that version’s build and run directories too. Check **Compare only** before opening. Returning to the launcher with Ctrl+O keeps the parent folders and selected pair. **Clear** removes the restriction.

```powershell
$base = (Resolve-Path .\sfm-4.35.0).Path
$head = (Resolve-Path .\sfm-dev).Path
teamy-git window launcher --window $windowId --mode folders --base $base --head $head --picker pairs --query '1.21'
teamy-git window launcher --window $windowId --pair 'mc-1.21.1/src'
teamy-git window submit --window $windowId
```

`window show` reports `matching_folder_pairs` in the picker and `folder_pair` on the form. Use `window launcher --window $windowId --clear-pair` for the full roots. Opening the form checks the selected pair again. If it has gone away, correct the selection before retrying.

Paths are relative to the selected folders. Choose the narrowest useful directories. This reads ignored files too, skips `.git` metadata and compares links by target. Line endings count. Finish generating both trees first so files stay consistent during the scan.

Teamy Git keeps both sides of changed files in a private Git repository under `snapshots` in the application home. New snapshots store those objects in indexed packs, written in batches. Existing sessions with loose objects still open. Treat that directory as a copy of your source, including any secrets in the changes. Saved drafts and comparisons survive regeneration or removal of either input. Create a fresh session for the next run.

### Compare a Git revision with a folder

Use a previous release as the baseline for a generated directory. Set `--base` to the local repository root, `--base-commit` to a tag, branch or commit, and `--head` to the newer directory. Supply `--base-prefix` to compare just that directory in the commit. Paths in the review are relative to the selected subtree.

```powershell
$repo = 'D:\source\sfm'
$target = Join-Path $repo 'platform\minecraft\projections\sfm-dev\mc-1.19.2\src'
teamy-git review folders --base $repo --base-commit 4.34.0-1.19.2 --base-prefix platform/minecraft/src --head $target --session minecraft
```

Teamy Git resolves the revision once with gix. It reads the local Git objects directly. Uncommitted edits, checkout filters and replacement objects cannot change the baseline. The report and saved session store the requested revision, resolved commit ID and optional prefix in `source.folders.base_git`. The `comparison` IDs identify the private snapshot. Reopening the review only needs the snapshot.

The comparison uses exact bytes, including generated banners and line endings. On Windows a regular file inherits the base executable bit because the directory supplies no executable mode. The Git subtree must contain only regular files, executables and directories with supported names. A missing subtree, unreadable object, symlink or submodule stops the comparison. A single `--base-commit` takes a head directory directly. To select `--pair` with a Git base, match releases by tag prefix.

In **Folders**, choose **Git revision**, browse to the repository and use **Choose** to find a branch, tag or commit. Enter the optional subdirectory within that revision. For the head, choose the generated folder. Switching to **Folder** clears the Git subdirectory. Choosing a Git revision clears any batch selection.

```powershell
teamy-git window launcher --window $windowId --mode folders --base $repo --base-commit 4.34.0-1.19.2 --base-prefix platform/minecraft/src --head $target
teamy-git window submit --window $windowId
```

Use `--picker base-revision` on the form to browse history. The window reports `folder_base_commit` and `folder_base_prefix` while setting up the comparison. Use `window launcher --window $windowId --clear-base-commit` to compare two folders again.

### Match release tags with generated folders

A tag and a child folder can share a version without sharing a name. For example, SFM's tag `4.34.0-1.19.2` corresponds to `mc-1.19.2`. Preview the names and commit IDs before taking any snapshots.

```powershell
$repo = 'D:\source\sfm'
$output = Join-Path $repo 'platform\minecraft\projections\sfm-4.34.0'
$match = @(
    '--base', $repo, '--head', $output,
    '--tag-prefix', '4.34.0-', '--folder-prefix', 'mc-',
    '--base-prefix', 'platform/minecraft/src'
)
$plan = teamy-git --output-format json review pairs @match | ConvertFrom-Json
$plan.pairs | Select-Object source, @{n='Tag'; e={$_.base_git.revision}}, @{n='Commit'; e={$_.base_git.commit}}
$plan.base_only
$plan.head_only
```

Only local tags with a nonempty suffix after `--tag-prefix` are eligible. A suffix must be a single component, so `4.34.0-feature/experiment` cannot match a child. Matching is literal and case sensitive. Use `--folder-prefix` only when the child names have a prefix of their own. A query such as `--query "1.19 src"` filters the preview, including tag names and commit IDs.

```powershell
teamy-git review folders @match --pair mc-1.19.2/src
$batch = teamy-git --output-format json review batch @match --all-sources | ConvertFrom-Json
foreach ($review in $batch.reviews) {
    $list = teamy-git --output-format json files list --session $review.session_id --content unclassified | ConvertFrom-Json
    $list.content_counts | Select-Object @{n='Pair';e={$review.pair}}, total, banner, endings, java_spacing, unclassified
}
```

The Git side always uses the exact `--base-prefix` subtree, or the entire commit when omitted. On the folder side, `--all-sources` selects only listed `src` directories. Pass an exact child name as `--pair` to include the whole child instead. The batch requires at least two keys. All commits are pinned before the first scan. A changed Git pin gets a separate review even if the changed bytes are the same. CLI previews and submissions are independent reads of the local tags.

In **Folders**, choose **Release tags**. Fill in the base repository, the parent of the version folders, the two prefixes and the Git subdirectory. **Match tags** or Ctrl+Enter opens a picker showing each tag, folder and short commit ID. Hover for the full pin. Choose one row, check several, or use **Select … src**. Review the selection and press Ctrl+Enter again.

```powershell
teamy-git window launcher --window $windowId --mode folders @match --picker pairs
teamy-git window launcher --window $windowId --all-sources
$pending = teamy-git --output-format json window show --window $windowId | ConvertFrom-Json
$pending.folder_tag_pins | Format-Table revision, commit, prefix
teamy-git window submit --window $windowId
```

`window show` also reports `folder_tag_prefix`, `folder_prefix`, `folder_base_prefix` and the selected `folder_pair` or `folder_batch`. The launcher pins the chosen tags. If a selected tag moves, match the tags again before submitting. Editing either root or a prefix clears the tag selection. `--clear-pair` keeps the prefixes for a new selection. `--clear-base-commit` returns to the plain folder form.

### Separate banner and line ending changes

The **Changed files** panel offers a content filter when it finds changes limited to a generated banner, line endings or Java spacing. **Other changes** sets aside the banner and line-ending groups. **Unclassified** sets aside Java spacing too. Choose **All content** to see every file again. Hover over a file labeled **Banner**, **EOL only**, **Banner + EOL** or **Spacing** for the reason and exact line totals.

```powershell
$files = teamy-git --output-format json files list --session minecraft | ConvertFrom-Json
$files.content_counts
teamy-git files list --session minecraft --content other
teamy-git files tree --session minecraft --content equivalent --all
teamy-git window filter --window $windowId --content other
```

Use `--content` with `files list`, `tree`, `search`, `checks` or `window filter`. The counts in `files list` and `window show` reflect the current path, change kind and review status filters before the content filter.

- **banner** matches an added or removed SFM generated Java header, with or without line ending changes.
- **endings** matches only CRLF versus LF or a single final newline.
- **equivalent** combines these two groups. See each file’s `text_equivalence` for details.
- **other** keeps everything else, including edits alongside the header, new files, deletions, renames, mode changes and binary files.
- **java-spacing** selects a subset of **other** where the remaining differences are whitespace between matching Java tokens. These files can also differ in the SFM banner and line endings.
- **unclassified** leaves out all the recognized groups. It includes files Teamy Git could not verify.

Choose **Java spacing** or **Unclassified** in the content menu. For Java spacing, Teamy Git uses Arborium to compare both syntax trees after setting aside any recognized leading banner. Comments, literals and token boundaries must match. Inside block comments and text blocks only physical CRLF versus LF can differ. Indentation, escaped characters and every other byte within those tokens must match. The `java_spacing` evidence includes `banner_side`, `tokens`, `changed_gaps` and the number of multiline tokens that needed CRLF alignment in `multiline_endings`. Inputs over 1 MiB per side, traversals over 250,000 nodes, parse errors, lone carriage returns and Unicode escape sequences stay unclassified by this check. Line numbers and debug metadata can still change.

```powershell
teamy-git files list --session minecraft --content java-spacing
teamy-git files list --session minecraft --content unclassified --query .java
teamy-git window filter --window $windowId --content unclassified
```

Only modified regular UTF-8 files with matching modes qualify. The complete header must be the first line of a Java file. A changed byte-order mark always stays unclassified. Filtering preserves the original bytes, line numbers, draft anchors and review marks.

### Review several generated versions together

`review batch` creates a saved review per pair. Use `--all-sources` to include only the shared `src` directories from `review pairs`. For a subset, repeat `--pair` with two or more exact keys. A whole-folder key includes build outputs. These examples use the same parent folders as above.

```powershell
$batch = teamy-git --output-format json review batch --base $base --head $head --all-sources | ConvertFrom-Json
$batch.reviews | Format-Table pair, file_count, reused, session_id
$ids = foreach ($review in $batch.reviews) { '--session', $review.session_id }
teamy-git session compare @ids --overlap different
teamy-git review batch --base $base --head $head --pair mc-1.19.2/src --pair mc-1.21.1/src
```

In **Match subfolders**, check **src** for source only or **Whole folder** for a full version. Press Ctrl+Space to check the highlighted row’s preferred scope. **Select 10 src** adds all ten source pairs when ten match. A filter changes the number and leaves previous checks in place. Choose **Use selection** or press Enter. Review the count, then choose **Compare** or press Ctrl+Enter. Selecting a single pair still opens a single review.

```powershell
teamy-git window launcher --window $windowId --mode folders --base $base --head $head --all-sources
teamy-git window submit --window $windowId
teamy-git window compare --window $windowId --overlap different --unseen
```

Repeat `--pair` here to select a subset, just as with `review batch`. The launcher records the keys in `folder_batch`. Submitting opens comparison results in that window. Use `window show` in another terminal to check `batch_progress`. Press Esc during the scan or run `window submit --window $windowId --cancel` to stop before saving. A batch assigns its own session IDs.

Re-running a batch reads the inputs again. If a pair has the same locations and pinned changes as before, it reopens that batch review with its notes, progress and layout. New changes get a separate review. Earlier snapshots remain available.

The batch checks every key before scanning. Cancelling a scan discards its temporary snapshots. Saving starts once all inputs are ready. If a write fails during saving, retry the same command to reuse completed reviews.

### Compare versions across saved reviews

Press **F6** in the launcher or a review. Filter by project or session, check at least two reviews and press Ctrl+Enter. **Select all** adds the visible choices to the selection. Choose **Different** to focus on divergent versions. Use ↑ and ↓ to move between paths. Each group on the right shows the original and new object IDs. Click a session to open it, or press Ctrl+Enter to open the first matching unseen version. The current window switches to that file.

Press F6 again to return to the same comparison with progress refreshed. If the selected path has dropped out of the filter, the first remaining match is selected. Ctrl+R refreshes while the dialog is open. Esc closes it. Save or discard draft edits before comparing.

The same sequence works in PowerShell with the two existing sessions below. Use `--choose` to open the review list. Repeated `--session` arguments go straight to results. `--path` selects a matching destination. `--open` checks the selected path and the target view revision before switching.

```powershell
$compare = teamy-git --output-format json window compare --window $windowId --session mc-1-19-2 --session mc-1-21-1 --overlap different --unseen | ConvertFrom-Json
$picker = $compare.compare_picker
$target = $picker.next_unseen
if ($target) {
    teamy-git window compare --window $windowId --open $target.session_id --path $picker.selected.path --if-revision $target.view_revision
    teamy-git window compare --window $windowId
}
teamy-git window compare --window $windowId --dismiss
```

`window show` includes the same `compare_picker` snapshot. Use `targets` to pick another session containing a version of the selected path. The active session keeps its view ID. Other sessions use their default view or first saved view. Only the target view changes. A stale view or changed comparison requires a refresh.

Use `session compare` when the same code is generated for several targets. Pass each session once. It groups changes by destination path. Two changes match only when the prior path, change kind, Git modes and both object IDs match exactly. A difference in line endings counts. A missing path means that review has no change for it. The file may still exist in both revisions.

```powershell
teamy-git session compare --session mc-1-19-2 --session mc-1-21-1 --overlap different
teamy-git session compare --session mc-1-19-2 --session mc-1-21-1 --query ASTBuilder.java
teamy-git session compare --session mc-1-19-2 --session mc-1-21-1 --kind modified --unseen
```

Compare a file **between** two reviews with `files variants`. The path must be changed in both. Select both heads (the default) to see how the resulting versions differ, or both merge bases to check what differed before the changes. The operation reads each pinned object locally, including the old name on the base of a rename.

```powershell
$path = 'main/java/ca/teamdman/sfml/ast/ASTBuilder.java'
teamy-git files variants --left mc-1-19-2 --right mc-1-21-1 --path $path --split --context 3
teamy-git files variants --left mc-1-19-2 --right mc-1-21-1 --path $path --side base --context 0
```

The two entries identify the exact session revisions, pins, paths, modes and blob IDs. A missing side has no mode or blob. An empty file still has both. `change_count` counts runs of text changes. `same_entry` also checks the resolved paths and modes. The line and split-row fields follow `files diff` with the left session in the base column and the right session in the head column. Add `--inline` or `--syntax` to inspect edit ranges or tokens. Text comparisons accept regular UTF-8 files of at most 2 MiB and 100,000 lines per side. A side can also be absent.

For a `.class` path in [two JAR reviews](docs/jar-reviews.md#compare-two-versions-of-a-class), `files variants` shows bytecode. Pass `--class-view raw` for the differing bytes, or `--method` and `--descriptor` to focus a changed overload. The line numbers belong to the listing.

Choose **Diff versions** or press Ctrl+D on a path with multiple changes. The viewer picks one review from each of the first two groups. Use the two drop-downs to choose other reviews, **Swap** to reverse direction and **Heads** or **Bases** to inspect the result or the starting point. When two changes have identical heads, the viewer opens their bases first. The number before each review is the group in the results.

Use F7 and Shift+F7 to move between changes, or Ctrl+G to enter a right line (`145:7`), left line (`-155:7`) or change (`#3`). Ctrl+Shift+S switches between split and unified, Ctrl+Shift+H toggles context and Alt+Z toggles wrapping. Esc returns to the same filtered results. Viewing the diff leaves both reviews and their marks untouched.

```powershell
teamy-git window compare --window $windowId --session mc-1-19-2 --session mc-1-21-1 --path $path
teamy-git window variants --window $windowId --path $path
teamy-git window variants --window $windowId --change next
teamy-git window variants --window $windowId --right-line 145 --column 7
teamy-git window variants --window $windowId --layout unified --context 5
teamy-git window variants --window $windowId --side base
teamy-git window variants --window $windowId --swap
teamy-git window variants --window $windowId --dismiss
```

Pass both `--left` and `--right` to choose specific sessions. Use `--path` on opening to catch a stale selection. `--expand N` reveals the fold containing right line N. `window show` exposes the current pair, position, counts and settings in `compare_picker.variant_diff`. Its `position.base_line` refers to the left column and `position.head_line` to the right, even when comparing two bases. Use `window compare --dismiss` to leave the comparison entirely.

| Overlap | Meaning |
| --- | --- |
| `common` | The same change appears in every review. |
| `subset` | The same change appears in several reviews and is absent from others. |
| `unique` | Only one review changes this path. |
| `different` | There are at least two distinct changes to this path. |

To find files with one starting point and different results, choose **Different** and then **Diverged**. This excludes additions. Use the same filter with `session compare` or `window compare`.

```powershell
teamy-git session compare @ids --difference diverged
teamy-git window compare --window $windowId --difference diverged --unseen
```

`--difference` implies `--overlap different`. The `differences` totals include every path in that group before filtering. Each path compares only reviews that changed it. Starting entries include the original path on a rename. Both sides include the file mode and exact object ID.

| Difference | Starting entries | Resulting entries |
| --- | --- | --- |
| `diverged` | One existing entry | Several |
| `new` | All absent | Several |
| `both` | Several | Several |
| `converged` | Several | One existing entry |
| `removed` | Several | All absent |
| `kind` | Identical | Identical, with different change kinds |

`--unseen` selects paths where at least one variant has no explicit review mark in any selected session. A mark on one version leaves other sessions untouched. Check the surrounding code in each target before deciding whether the same change is safe there.

The totals describe the full set of selected sessions. `matching_paths` counts paths after filtering. A matching path includes all its variants so differences remain visible. Use `--offset` and `--limit` to page through the results, which default to 100 paths and allow up to 1,000 per page.

### Find changes

Press Ctrl+P to search changed files. Every word must match the current or previous path, in any order. Search ignores case and accepts either slash. Use Enter for the first match, Esc to clear, or choose Added, Modified, Renamed or Deleted. Previous and Next follow the filtered list.

```powershell
teamy-git files list --session projections --query "main/java ast" --kind modified
teamy-git window filter --window $windowId --query "main/java ast" --kind modified
teamy-git window filter --window $windowId
```

The last command clears the live filter. Filtering leaves the saved view and current selection unchanged. The changed-file report distinguishes the number of lines removed (`deleted_line_count`) from the number of deletion ranges (`deletion_count`).

### Track review progress

Check **Reviewed** in the file header or press V outside text input. The file list shows checkmarks, session progress and a filter for pending or reviewed files. Each view shares the session’s marks. Marking a file leaves it open even if the filter hides it. Backtick continues with the next matching path.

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

### Read a source diff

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

### Read Markdown links and headings

```powershell
teamy-git --output-format json files links --session docs-pr-4 --path src/SUMMARY.md
teamy-git --output-format json files links --session docs-pr-4 --path src/cursor-hero-uia.md
```

The report contains text and destinations from the pinned head. Link and heading numbers and source lines start at one. Each link includes a half-open UTF-8 byte range for the source token, a zero-based block index and a half-open character range for the displayed label. Headings include their level and a generated fragment. Identical fragments receive numeric suffixes.

A `Local` link identifies a file relative to the document or a heading in it. A `Github` link includes a full commit ID and a blob path. Web links without a pinned file are `External`. Other schemes, absolute paths and attempts to leave the tree are `Unsupported`. Listing links reads no destinations. Images, raw HTML and empty labels are omitted. Check `links_truncated` on documents with over 10,000 links or more than 4 MiB of expanded destinations.

#### Check links without opening each target

```powershell
$links = teamy-git --output-format json files links --session docs-pr-4 --path src/cursor-hero-uia.md --check --repo ..\cursor-hero-v2 | ConvertFrom-Json
$links.validation | Select-Object verified, problems, unchecked
$links.validation.results | Where-Object status -ne Verified | ForEach-Object {
    $link = $links.links[$_.number - 1]
    "{0} at line {1}  {2}" -f $_.status, $link.line, $link.destination
}
```

`--check` reads pinned Git objects locally. An ordinary file link needs a regular file at that path. A line range needs to fit in the target text. A heading fragment needs to match a heading in the rendered Markdown. Each result keeps its original link number. Verified fragments include the target line range in `focus`.

`MissingFile`, `UnresolvedFragment` and `OutsideFile` count as problems. An unavailable commit, an external address, a target missing from a changes-only folder snapshot or another inconclusive result counts as unchecked. Omit `--repo` to search for cited commits in the review repository and workspace roots. An explicit repository only applies to GitHub citations. No addresses are opened or fetched.

A check examines up to 32 distinct cited commits and 2,048 target files. Fragment checks read up to 32 MiB of text in total and use the same per-file limits as preview. `LimitReached` means the check skipped that destination.

### Browse the pinned tree

```powershell
teamy-git files browse --session docs-pr-4
teamy-git files browse --session docs-pr-4 --directory src
teamy-git files browse --session docs-pr-4 --side base --directory src
teamy-git files browse --session docs-pr-4 --query "screen capture"
teamy-git files browse --session projections --directory main/java --recursive --limit 50 --offset 50
```

Choose **Base** to see deleted files and old names at the merge base, or **Head** for the current names at the pinned head. Both `files browse` and `window browse` take `--side base` or `--side head` when opening a listing. The default is head. `commit` identifies the tree being shown. The `head` in a saved report always identifies the review head.

A folder lists direct children with directories first. A nonempty search or `--recursive` lists regular files under it in Git traversal order. All words must match the path, ignoring case. Use `--limit` from 1 to 1,000 and `--offset` to page through the results. Entry numbers start at one and continue across pages. `skipped` counts unsupported entries such as symlinks, submodules and names that cannot be represented. No file contents or working tree are read.

In a review, press **Ctrl+U** or choose the folder beside the history arrows. Open folders with Enter, or type part of a path and press Enter to search under the current folder. Use ↑ and ↓ to choose a file and Enter to preview it. **Browse files** returns to the same side, search page and result. If you previewed a path directly it opens the containing folder on that side. Esc returns to the review. The browser is independent of the changed-file filters.

```powershell
teamy-git window browse --window $windowId
teamy-git window browse --window $windowId --side base --directory src
teamy-git window browse --window $windowId --directory src --query "screen capture"
teamy-git window browse --window $windowId --pick 1 --if-revision 1
teamy-git window browse --window $windowId --resume
teamy-git window browse --window $windowId --parent
teamy-git window browse --window $windowId --recursive
teamy-git window browse --window $windowId --page next
teamy-git window browse --window $windowId --dismiss
```

The live picker shows pages of 100. Use `window show` for the selected path, change kind, query, side and number and `files browse` with the same directory, search terms and offset for the complete page. `--pick` requires an entry on the current page and the current view revision.

### Preview pinned files

Use `files preview` to read UTF-8 source from either side of a review, including unchanged Git files. Direct paths default to `--side head`. Use `--side base` for a deleted file or the earlier version. This reads the comparison’s merge base, so use the old path for a rename. The reported commit and the corresponding `base_line` and `base_bytes` or `head_line` and `head_bytes` identify the source. Add `--link` to follow a numbered reference from head Markdown instead. For a GitHub code link, supply a local checkout with the exact commit or add that repository root to the workspace. Teamy Git checks the review repository and the saved roots without a recursive search.

```powershell
teamy-git files preview --session docs-pr-4 --path src/screen-capture.md --line 8 --context 2
teamy-git files preview --session docs-pr-4 --path src/SUMMARY.md --side base --line 1 --context 3
teamy-git files preview --session docs-pr-4 --path src/SUMMARY.md --link 35 --context 4
teamy-git files preview --session docs-pr-4 --path src/cursor-hero-uia.md --link 3 --repo ../cursor-hero-v2 --syntax --context 0
teamy-git workspace add --root ../cursor-hero-v2
teamy-git files preview --session docs-pr-4 --path src/cursor-hero-uia.md --link 3 --syntax
```

The output includes the target commit and blob, the file’s full line count, any focused lines and the source rows. Use `--line` with an optional inclusive `--end-line` for a direct path. A link can specify a heading, `#L10` or `#L10-L20`. With no focus, context starts on line one. Add `--if-revision` to reject a changed session.

Previews are local reads. They never follow filesystem links, check out code or fetch missing objects. Only regular files up to 2 MiB and 100,000 lines are supported. Folder comparisons contain only changed paths, so a link to an unchanged file there can be unavailable.

Use `window preview` to read a file without moving the selection, changing the open tabs or giving the reference draft anchors. Markdown opens rendered by default. A line range opens the source with those lines highlighted. Press Ctrl+G or click the line number to jump within a reference. Enter a line, a range like `12-15` or a fragment like `#L12-L15`. **Show cited lines** returns to the original destination. **Wrap** and Alt+Z change the reference’s source pane only. Auto wraps Markdown and leaves code unwrapped. Press Esc to close the preview.

```powershell
teamy-git window preview --window $windowId --path src/SUMMARY.md --side base --if-revision 1
teamy-git window preview --window $windowId --path src/screen-capture.md --if-revision 1
teamy-git window preview --window $windowId --mode split-markdown
teamy-git window preview --window $windowId --source-percent 40
teamy-git window preview --window $windowId --mode plain-source
teamy-git window preview --window $windowId --wrap on
teamy-git window preview --window $windowId --mode rendered-markdown
teamy-git window preview --window $windowId --path src/screen-capture.md --line 25 --end-line 28 --if-revision 1
teamy-git window preview --window $windowId --line 36 --end-line 39
teamy-git window preview --window $windowId --reveal
teamy-git window preview --window $windowId --dismiss
```

Drag the divider in a Markdown reference or use `window preview --source-percent` to open **Both** with the chosen split. It applies only to the open reference and leaves the saved layout alone. `window show` reports the highlighted lines in `preview.focus` and the original target in `preview.citation`. Jumping stays within the already loaded file. With no original citation, `--reveal` recenters your latest jump.

### Follow links in the reader

In rendered Markdown, press **Ctrl+K** for links or **Ctrl+Shift+O** for headings. Type part of the label, path or address and press Enter. **Ctrl+click** also follows a link. Dragging still selects the article text for a draft. Use **Alt+Left** and **Alt+Right** to return to a reading position.

Links to a changed file open it in the same review. Other files open in a read-only reference with the cited lines highlighted. Press Esc to return. An external address is displayed for selection and copying. Teamy Git never opens a browser from a document.

```powershell
$window = teamy-git --output-format json window show --window $windowId | ConvertFrom-Json
teamy-git window links --window $windowId --headings
teamy-git window links --window $windowId --heading 4 --if-revision $window.view_revision
teamy-git window links --window $windowId --check
teamy-git window links --window $windowId --status problems
teamy-git window links --window $windowId --status verified --query "root enum"
teamy-git window links --window $windowId --link 3 --if-revision $window.view_revision
teamy-git window capture --window $windowId --out citation.png
teamy-git window links --window $windowId --dismiss
```

In **Links**, choose **Check links** to verify the current document in the background. Pick **Verified**, **Problems** or **Unchecked** to narrow the list. **Recheck** picks up newly added workspace roots. The CLI accepts `--status all|verified|problems|unchecked` to run the same check and filter it. Use `--repo` to specify the local repository for code citations. The counts cover the whole document even when you type a query.

**Back to links** (`window links --window $windowId --resume`) restores the selected result, query and checks after inspecting a pinned reference or external address. To see the Markdown that created a link, choose **Show source** or press Ctrl+Enter in the link list. The equivalent command is `window links --window $windowId --source 3 --if-revision $window.view_revision`. It jumps to the opening character of link 3. Alt+Left returns to the rendered page.

Numbers match `files links` for the current document even when filtered. A GitHub link also accepts `--repo`. Use `window show` to check the current `view_revision`, `markdown` counts, picker selection and `preview` location. Status replies omit the document, URL and search text.

### Find in the current file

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

### Search changed files

Use `files search` to look through pinned source, including Markdown syntax and removed lines. Matching is literal and ignores case by default. Use `--case-sensitive` or `--whole-word` to narrow the results.

```powershell
teamy-git files search --session projections --text onInputStatementExecution
teamy-git files search --session projections --text "return;" --changes-only --side base --kind modified
teamy-git files search --session projections --text "run" --query main/java --status pending --limit 50 --offset 50
```

The path filters match `files list`. Both `files search` and `files checks` accept `--eol ignore-crlf` to use the same alignment as `files diff`. Window searches and checks follow that view’s current alignment. Changing alignment invalidates earlier search results. With `--side base`, selecting a shared match jumps to its original base line. Use `--path` for one changed file. By default, context lines are counted once, with both line numbers. Restrict results with `--side head`, `--side base`, or `--changes-only` for additions and removals. Unreadable text and binary files without a listing are excluded from `files_searched`.

Results follow path and diff order. Each occurrence has a one-based number and column and a short source excerpt. `line_bytes` is relative to that row. `preview_bytes` marks the visible portion of the match in the excerpt. `base_bytes` and `head_bytes` give the half-open UTF-8 byte range of the match on each available side. `match_count` and `files_with_matches` cover the whole search. Pages return 100 matches by default. Use `--offset` to skip occurrences and `--limit` to request 1–1,000 matches.

In a [JAR review](docs/jar-reviews.md), cross-file search also includes the default bytecode listings and the ZIP report. A match with `listing` uses display line numbers and has no blob byte ranges. `truncated_listings` counts listings that reached the row or byte limit. Use Ctrl+F for the current method, raw bytes or generated Java.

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

### Check a comparison

```powershell
teamy-git files checks --session projections --kind modified
teamy-git files checks --session projections --query main/java --topic guard
teamy-git files checks --session projections --focus "performance of loops"
```

A check points to a line on the base or head side and a numbered change. The `topics` section gives the review question and count for each category. Use `--topic` to narrow the list while retaining the original numbers. Use `--path` for a single file or the same `--query`, `--kind`, `--status` and `--content` as `files list`.

These are text patterns in changed UTF-8 lines. Conflict markers are checked in all text files. Code checks cover Java, Kotlin, Rust, JavaScript, TypeScript, Go, C, C++ and C#. They look for changed guards, comparisons, sensitive logging, work near loops, unfinished work, explicit failures, console output, removed assertions or disabled tests, and empty catches. They can miss problems and flag intentional changes. Ordinary throw statements in entirely new files are counted in `skipped_throws`. Use `--include-new-throws` to see those too.

`--focus` asks the local Julia model to match a topic to your text using two candidate orders. The model receives only your focus and the ten topic labels. Look for `focus.suggested_topic`. Disagreement leaves this empty. All checks remain available. Checking a comparison leaves review progress and drafts unchanged.

In a review, press **F8** or choose **Checks**. The list uses the current file filters. Select **Current file only** to check just the file in the reader. Choose a topic to narrow the list, then press ↑ or ↓ and Enter to open a result. Esc closes the list. A removed line opens on the base side. Markdown opens in source mode for the jump. Alt+Left restores the earlier location and view mode.

```powershell
$state = teamy-git --output-format json window checks --window $windowId --topic guard | ConvertFrom-Json
if ($state.check_picker.visible_count) {
    teamy-git window checks --window $windowId --pick $state.check_picker.selected_number --if-revision $state.view_revision
}
teamy-git window checks --window $windowId --current-file --include-new-throws
teamy-git window checks --window $windowId --focus "performance of loops"
teamy-git window checks --window $windowId --dismiss
```

`window show` includes the selected check, topic counts and scope in `check_picker`. A local suggestion highlights the first matching check and keeps the full list available. Select the suggested topic to narrow the list. The model setup is described under [Compare possible definitions locally](#compare-possible-definitions-locally).

### Return to a call site

Use Alt+Left and Alt+Right, the mouse Back and Forward buttons or the arrows beside the file tabs. Each window remembers up to 100 file and line visits for the attached comparison. A definition jump across files is a single visit. Following a new path after Back clears Forward. Changing the comparison clears both directions.

```powershell
$view = teamy-git --output-format json window show --window $windowId | ConvertFrom-Json
$prior = teamy-git --output-format json window navigate --window $windowId --direction back --if-revision $view.view_revision | ConvertFrom-Json
teamy-git window navigate --window $windowId --direction forward --if-revision $prior.view_revision
```

Use `back_count` and `forward_count` to check availability. Each visit through the history updates the saved view selection and revision. The history itself stays in memory.

### Find declarations in a comparison

```powershell
teamy-git files definitions --session projections --symbol onInputStatementExecution
teamy-git files definitions --session projections --path main/java/ca/teamdman/sfml/ast/InputStatement.java
teamy-git files definitions --session editor --symbol SFMContextActionsOpenAction --scope head
teamy-git files definitions --session editor --symbol SFMTextEditorPointerAction --side base
```

The first command finds exact, case-sensitive declaration names. The second lists the selected file’s outline. Use both arguments to search inside a single file. Results are in path and source order. Each includes a pinned blob, one-based line and column, and half-open UTF-8 byte offsets for the name. Columns count Unicode scalar values.

To investigate a deletion, use `--side base`. This reads the merge base, with original names for renamed files. Use those names for `--path` and `--from`. Searches by name and standalone file outlines default to head. The report's `side` applies to every result, including any local ranking request.

Arborium finds named declarations in regular UTF-8 Java, Rust, JavaScript and TypeScript files. A declaration is a candidate. Overloads and names in tests can yield several matches. Lookup consults only the saved commits.

| `--scope` | Files searched |
|---|---|
| `auto` (default) | Try the changes first. If no declaration matches in a Git review, include unchanged files on the selected side. |
| `changed` | Stay within changes on the selected side. This is also the extent of folder and JAR snapshots. |
| `head` | Search both changed and unchanged files in the pinned Git head, even if a changed file already matches. |
| `base` | Search the full merge base. As with `head`, you can omit `--side`. A conflicting side is an error. |

`files_searched` counts readable sources. `searched_unchanged` records whether the search widened. Matches outside the diff have `unchanged: true` and can be inspected with `files preview`. Unchanged sources must pass the preview limits of 2 MiB and 100,000 lines. `skipped_unchanged` counts unsupported content and oversized sources. A wide scan stops above 100,000 regular files or 128 MiB of eligible unchanged sources. Use `--path` to narrow it.

Identical pinned blobs can occur at many paths. Teamy Git reads each unchanged blob once per lookup. It checks the language and template directory before sharing a parse. Every path still counts toward the search limits and keeps its own result and navigation target.

For SFM-style Java templates, lookup parses standalone `if`, `elsif`, `else`, `case` and `when` alternatives separately. The parser keeps original line endings and byte positions. Repeated headers have separate line numbers and carry their enclosing directives in `template_branch`. A shared method appears once. The optional `parameters` field shows Java types where the parser can distinguish them. Matches marked `template` are candidates across branches. Teamy Git never evaluates a condition or chooses a target. For a target-specific answer, review that target's generated sources. Recognition requires a directory ending in `liquid-template` or a leading `project_file_` directive. Unsupported blocks, inputs above 2 MiB and layouts needing more than 16 parser passes fall back to ordinary Java parsing.

In the reader, press Ctrl+T to search or Ctrl+Shift+O for the current file’s outline. Ctrl+click a name or put the caret on it and press F12. The search follows the selected side. Shared lines in a unified diff use head. Switch **Base** and **Head** in the picker to compare results or outlines with the same filter. **Changes first** follows the same policy as `--scope auto`. Choose **Changes only** to stay in the diff or **All files** to include unchanged candidates. A single match opens immediately when no unchanged sources were skipped. For multiple matches, use ↑ and ↓ to choose, Enter to open and Esc to dismiss.

Type in the file outline to filter it in place. Each word must occur in the name, containing type, Java parameter types, declaration kind or template branch. Case and word order do not matter. For example, `method openReview` and `class else` narrow a long Java template to a method or an alternate class header. Clear the field to restore all declarations. Use **Find symbol** for an exact search across files.

Both `files definitions --session editor --path $path --query "method openReview"` and `window definition --window $windowId --outline --query "method openReview"` use this filter. `total_count` records the full size, and picks refer to the filtered rows starting at one. Reopen `--outline` without a query to clear it.

A changed declaration opens in its diff. An unchanged one opens at the matching line in a read-only preview. Esc returns to the caller without changing the tabs, view revision or history. When you chose from a list, **Back to definitions** or Alt+Left restores the selected result.

```powershell
$hits = teamy-git --output-format json window definition --window $windowId --symbol onInputStatementExecution | ConvertFrom-Json
teamy-git window definition --window $windowId --pick 1 --if-revision $hits.view_revision
teamy-git window definition --window $windowId --outline
teamy-git window definition --window $windowId --outline --query "method openReview"
teamy-git window definition --window $windowId --dismiss
```

Use `window definition --window $windowId --symbol NAME --scope head` to include unchanged results. You can also supply `--scope` with `--at-cursor`. When `preview.definition_number` is present, `window definition --window $windowId --resume` returns to the results. `window preview --window $windowId --dismiss` closes the preview.

`window show` includes the open `definition_picker`, selected declaration and result number. Numbers follow the order from `files definitions` and start at one. Supply `--if-revision` with `--symbol` to jump if there is exactly one match. Use `window definition --window $windowId` alone for the search prompt. Use `--side` with a prompt, an outline or a symbol. A new live outline defaults to the cursor side. Filtering an open outline keeps its pin. For cursor lookup the side comes from the selection or caret. Supply `--if-revision` to follow a unique result.

```powershell
# Follow a removed call in the earlier SFM editor panel.
teamy-git window jump --window $windowId --base-line 1559 --column 55
teamy-git window definition --window $windowId --at-cursor
teamy-git window definition --window $windowId --outline --side base --query "openReviewSurface"
```

### Compare possible definitions locally

When a name has 2–20 results, select **Suggest locally** to ask the native Julia model which declaration fits the call site. The picker keeps the original order and selects a suggestion only if both candidate orders yield the same single winner. **No agreement** leaves the choice to you. Even an agreed suggestion can be wrong. Press Enter to follow the selection or choose another result.

This requires `teamy-llm` on PATH and its native Julia model already configured. You can set `TEAMY_GIT_LLM_EXE` to an absolute executable path. Teamy Git starts `teamy-llm decide` on the CPU without a daemon. Only an explicit ranking request sends the file name, line number, line on the chosen side, up to six preceding lines (2,048 bytes of source in total) and declaration labels to the local process over stdin. Each pass has a 20-second timeout. Ordinary lookups run entirely in Teamy Git.

```powershell
$path = 'main/java/ca/teamdman/sfml/ast/InputStatement.java'
teamy-git files definitions --session projections --symbol onInputStatementExecution --rank --from $path --line 81

# In a window with that file selected
teamy-git window jump --window $windowId --line 81
teamy-git window definition --window $windowId --symbol onInputStatementExecution
teamy-git window definition --window $windowId --rank
```

Read `definition_picker.suggested_number` from the live reply or `recommendation.decision.suggested_number` from the headless result. The two score lists follow the original order. Their weights are relative to these options and do not measure correctness.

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

In a second terminal, use the window ID from `window list`. It belongs to the window and stays the same when you switch sessions. The `state` field is `Launcher` or `Review`. Only a review has a session ID, view ID and revisions.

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

`window launcher` can fill fields and open a picker without creating a session. Pass absolute paths when the window has a different working directory. `window show` reports `launcher_mode` and `launcher_picker`. To start a review from the CLI, create it with `review open`, `review github`, `review folders` or `review jars`, then use `window attach`.

Use `window close --window $windowId` to close either screen. Unsaved edits open the same confirmation as the window’s close button. When `editor.confirming_close` is true, inspect the note and respond with `window close --window $windowId --decision cancel --if-edit $edit`, where `$edit` is the inspected `editor.revision`. Use `save` to save locally and close, or `discard` to close and lose the unsaved text. Esc keeps the editor open. A failed save leaves the window open.

Capture saves the client area to a new PNG and can include private text in the editor. It fails if the file exists or the window has closed. Use the same build for the CLI and GUI. Live `window select-file`, `window explorer set` and `window render-mode set` save changes to the attached view and report `no review attached` on the launcher. Save or discard draft edits before switching. You can pass `--view` to attach a particular saved view.

[Design discussion](https://github.com/TeamDman/teamy-git/discussions/1)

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
