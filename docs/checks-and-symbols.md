# Check changes and find definitions

[Teamy Git](../README.md)

Press F8 to inspect review checks or F12 to look up a declaration. The examples use [SFM source reviews](folder-reviews.md). Both actions work offline. The optional local model can help prioritize checks and rank ambiguous matches.

The PowerShell examples use `$windowId` from [window list](windows.md#inspect-a-live-window).

- [Check a comparison](#check-a-comparison)
- [Return to a call site](#return-to-a-call-site)
- [Find declarations in a comparison](#find-declarations-in-a-comparison)
- [Compare possible definitions locally](#compare-possible-definitions-locally)

## Check a comparison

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

## Return to a call site

Use Alt+Left and Alt+Right, the mouse Back and Forward buttons or the arrows beside the file tabs. Each window remembers up to 100 file and line visits for the attached comparison. A definition jump across files is a single visit. Following a new path after Back clears Forward. Changing the comparison clears both directions.

```powershell
$view = teamy-git --output-format json window show --window $windowId | ConvertFrom-Json
$prior = teamy-git --output-format json window navigate --window $windowId --direction back --if-revision $view.view_revision | ConvertFrom-Json
teamy-git window navigate --window $windowId --direction forward --if-revision $prior.view_revision
```

Use `back_count` and `forward_count` to check availability. Each visit through the history updates the saved view selection and revision. The history itself stays in memory.

## Find declarations in a comparison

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

## SFM Java definition pane

In a folder review of complete SFM projections, open **Definition** and
put the caret on a Java identifier. The pane follows the caret after a short
pause. Ctrl+click, F12 or the pane's **Pin** control keep the definition visible
without changing the diff tab. **Base** and **Candidate** use their own
projection roots. The installed `sfm` executable is located on PATH; the app
does not run Gradle or automatically acquire missing dependency sources.

`window definition --at-cursor` with the default scope uses the same pane for
SFM Java. Use `window show` to inspect its `sfm_definition` state. An explicit
definition search or a non-default scope still uses the existing pinned
declaration lookup.

For a review made from a `src` subfolder pair (`--pair mc-1.21.1/src` or
`--all-sources`), the pane resolves the parent projection root containing
`sfm-toolchain.lock.json`. For a review made from a temporary snapshot or
tracked export, Teamy Git checks the review's own checkout catalog when one
side references an SFM checkout, or you can launch Teamy Git with
`TEAMY_GIT_SFM_BASE_PROJECT` and/or `TEAMY_GIT_SFM_HEAD_PROJECT` set to the
actual absolute projection folders inside the SFM checkout. When both the
reviewed folder and override contain `sfm-toolchain.lock.json`, their locks
must match; in all cases, the live caller file must match the caller's pinned
bytes. If `sfm-toolchain.lock.json` is missing or the `sfm` CLI fails, the pane
and `window show` report the searched paths or captured subprocess error
output directly.
Definition previews are labeled **Live source** and accepted only below the
selected projection and when the source hash still agrees with SFM's result.
When SFM cannot fully resolve a call, the pane labels declarations as
**candidates**. If several match, choose by qualified name, JVM descriptor when
available, path, and line; the pane will not select one automatically. Only
sources inside the selected projection can be previewed.

The **Follow** tab previews the diff caret. Ctrl+click or F12 opens an
italic preview tab. The same shortcuts work inside the syntax-highlighted
definition. A preview reuses its tab and gains Back and Forward controls (Alt+Left and Alt+Right while its source has focus).
Double-click a tab or choose **Keep open** to make its title nonitalic and
keep its current source while the next jump opens a fresh preview.
Right-click another tab and choose **Split below** or **Split right**, then drag
the divider. Definition tabs belong to the open window, not the saved review.

Use **Definitions → Actions → Rebuild SFM index…** and confirm to rebuild the index for the side shown
above the preview. SFM may fetch dependency sources into its configured cache.
The diff does not change, and the pane retries the lookup after a successful
rebuild. It does not build the mod.

```powershell
$state = teamy-git window show --window $windowId | ConvertFrom-Json
teamy-git window definition --window $windowId --sfm-pick 2 --if-revision $state.view_revision
teamy-git window definition --window $windowId --rebuild-sfm-index --if-revision $state.view_revision
# Follow a symbol in the active preview at the desired physical source coordinates.
$preview = $state.sfm_definition
teamy-git window definition --window $windowId --sfm-tab $preview.tab --sfm-from $preview.path --sfm-line $line --sfm-column $column --sfm-split --if-revision $state.view_revision
```

## Compare possible definitions locally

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
