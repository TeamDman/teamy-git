# Read Markdown and preview pinned files

[Teamy Git](../README.md)

Read an article beside the exact source used for drafts. Follow citations, check links or browse unchanged files without leaving your review. The examples use [the teamy-docs pull request](start-a-review.md#review-a-public-github-pull-request).

The PowerShell examples use `$windowId` from [window list](windows.md#inspect-a-live-window).

- [Read Markdown beside its source](#read-markdown-beside-its-source)
- [Read Markdown links and headings](#read-markdown-links-and-headings)
- [Browse the pinned tree](#browse-the-pinned-tree)
- [Preview pinned files](#preview-pinned-files)
- [Follow links in the reader](#follow-links-in-the-reader)

## Read Markdown beside its source

Choose **Both** from the **Preview** menu or press Ctrl+Shift+B. On a narrow screen the preview moves below the source. Ctrl+Shift+B again returns to the preview. The two panes scroll independently. Jumping to a heading moves both panes. Clicking a source line or using Ctrl+G reveals the corresponding passage where one exists.

Ctrl+F searches the diff in this mode, including removed text, Markdown punctuation and link destinations. The preview highlights the current match if the text is visible there. Select text in either pane to draft a comment on the same pinned head. A source selection stays exact even for a URL that appears only as linked text in the preview.

```powershell
$window = teamy-git --output-format json window show --window $windowId | ConvertFrom-Json
teamy-git window render-mode set --window $windowId --mode split-markdown --if-revision $window.view_revision
teamy-git window find --window $windowId --text "Program Manager"
```

Use `view render-mode set --session example --mode split-markdown --if-revision 1` to set the saved preference without a live window. Both commands also accept `rendered-markdown` or `plain-source`. The source pane uses the saved diff layout and context settings.

## Read Markdown links and headings

```powershell
teamy-git --output-format json files links --session docs-pr-4 --path src/SUMMARY.md
teamy-git --output-format json files links --session docs-pr-4 --path src/cursor-hero-uia.md
```

The report contains text and destinations from the pinned head. Link and heading numbers and source lines start at one. Each link includes a half-open UTF-8 byte range for the source token, a zero-based block index and a half-open character range for the displayed label. Headings include their level and a generated fragment. Identical fragments receive numeric suffixes.

A `Local` link identifies a file relative to the document or a heading in it. A `Github` link includes a full commit ID and a blob path. Web links without a pinned file are `External`. Other schemes, absolute paths and attempts to leave the tree are `Unsupported`. Listing links reads no destinations. Images, raw HTML and empty labels are omitted. Check `links_truncated` on documents with over 10,000 links or more than 4 MiB of expanded destinations.

### Check links without opening each target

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

## Browse the pinned tree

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

## Preview pinned files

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

## Follow links in the reader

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
