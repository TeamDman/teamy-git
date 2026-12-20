# Compare folders, release tags and generated versions

[Teamy Git](../README.md)

Choose two folders, a Git revision and a folder, or a set of matching targets. To review compiled classes and resources, use [JAR reviews](jar-reviews.md).

The PowerShell examples use `$windowId` from [window list](windows.md#inspect-a-live-window).

- [Compare generated source folders](#compare-generated-source-folders)
- [Compare a Git revision with a folder](#compare-a-git-revision-with-a-folder)
- [Match release tags with generated folders](#match-release-tags-with-generated-folders)
- [Separate banner and line ending changes](#separate-banner-and-line-ending-changes)
- [Review several generated versions together](#review-several-generated-versions-together)
- [Compare versions across saved reviews](#compare-versions-across-saved-reviews)

## Compare generated source folders

Choose **Folders**. Use **Browse…** beside **Original folder** and **Updated folder**. On Windows this opens the system folder dialog, where you can switch drives under **This PC**. You can also drop two folders onto the launcher. Check their order and choose **Compare folders** or press Ctrl+Enter. The original folder is `--base` and the updated folder is `--head`. Neither folder needs to be a Git repository.

To [choose paths in Teamy Git](start-a-review.md#browse-folders-and-jars), use **In app**. When one field is empty, its picker starts in the other folder’s parent so you can choose a sibling. To replace both paths, you can also paste paths copied from Explorer.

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

In **Folders**, choose the two parent folders and click **Match subfolders**. Filter by version, use ↑ and ↓, then press Enter. When both sides have a `src` folder, Enter selects it. **Whole folder** includes that version’s build and run directories too. Check **Compare only** before opening. Returning to the launcher with Ctrl+O keeps the parent folders and selected pair. **Clear** removes the restriction. Replacing a folder clears the previous pair selection.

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

## Compare a Git revision with a folder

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

## Match release tags with generated folders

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

## Separate banner and line ending changes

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

## Review several generated versions together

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

## Compare versions across saved reviews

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

For a `.class` path in [two JAR reviews](jar-reviews.md#compare-two-versions-of-a-class), `files variants` shows bytecode. Pass `--class-view raw` for the differing bytes, or `--method` and `--descriptor` to focus a changed overload. The line numbers belong to the listing.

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
