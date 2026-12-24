# Choose what to review

[Teamy Git](../README.md)

Use the launcher or PowerShell to select a repository, branch, commit or pull request. For generated output, see [folder comparisons](folder-reviews.md) or [JAR reviews](jar-reviews.md).

The PowerShell examples use `$windowId` from [window list](windows.md#inspect-a-live-window).

- [Open a review](#open-a-review)
- [Recent folders and archived reviews](#recent-folders-and-archived-reviews)
- [Browse folders and JARs](#browse-folders-and-jars)
- [Choose a revision in the launcher](#choose-a-revision-in-the-launcher)
- [Review a public GitHub pull request](#review-a-public-github-pull-request)
- [Find local projects](#find-local-projects)
- [Propose a checkout path](#propose-a-checkout-path)
- [Compare JAR builds](#compare-jar-builds)

## Open a review

Run these PowerShell commands in a repository with at least two commits. Branches, tags, revision expressions and unambiguous short IDs resolve locally to pinned commits. The example creates a session named `example` and its first view, `default`.

```powershell
teamy-git repo browse --path ..
teamy-git repo browse --path .. --query 'teamy docs'
teamy-git repo inspect --repo . --from HEAD --limit 25
teamy-git review open --repo . --base HEAD^ --head HEAD --session example
teamy-git session list
teamy-git session show --session example
teamy-git files list --session example
teamy-git view show --session example
teamy-git review gui --session example
```

`repo browse` reads one directory. On Windows, `drives` lists drive roots such as `D:\` without opening each one. Its `git_marker` field is a hint for the current folder and each child. `--jars` includes JAR filenames without reading archive contents. `--query` requires every word to occur in the same name and treats case, hyphens and underscores as in project search.

`repo inspect` lists local branches, tags, remote-tracking branches and a page of first-parent history. Restrict it with `--kind branch|tag|remote|commit`. In a query, every word must match the same full ref name or the same commit's ID, author and subject taken together. The search ignores case.

```powershell
teamy-git repo inspect --repo . --kind tag --query '1.21 4.34'
teamy-git repo inspect --repo . --kind commit --from main --query 'TeamDman docs'
```

The commit limit applies **before** filtering. Pass the returned `next` ID to `--from` to search the next page, even when this page has no matches. Reference-only searches return all matching names in one call.


### Recent folders and archived reviews

In **Folders**, drag an entry from **Recent folders** into either folder path field. The list combines previously used folder comparisons and paths you add explicitly. The **Refresh** button reloads paths added by the CLI. Forgetting a path only hides it from this list, including older review history; adding it again restores it. Neither command changes source files.

```powershell
teamy-git recent-folders list
teamy-git recent-folders add --path 'D:\source\sfm\platform\minecraft\projections\sfm-4.34.0' --path 'D:\source\sfm\platform\minecraft\projections\sfm-dev'
teamy-git recent-folders remove --path 'D:\source\sfm\platform\minecraft\projections\sfm-dev'
```

Click **Archive** below a recent review to hide it from the sidebar. Check **Show archived** to see archived reviews, and click **Restore** to return one to the normal list. This preserves its session, notes, views and snapshot. The CLI can also archive or restore a session:

```powershell
teamy-git session archive --session example
teamy-git session archive --session example --restore
```

### Browse folders and JARs

On Windows, **Browse…** opens the system dialog for that field. **+ Add folder** opens it for a workspace root. Cancel leaves the previous values intact. To choose a different drive, use **This PC** or select **In app** and click a drive letter above the filter.

In the built-in picker, type a few words to filter names, then move with ↑, ↓, Page Up, Page Down, Ctrl+Home or Ctrl+End. The filter stays focused as you move. **Windows…** opens the system dialog in the displayed directory.

| Goal | Keyboard | `window choices` |
| --- | --- | --- |
| Enter a folder or choose a JAR | Enter or double click | `--action open` |
| Fill the field with the highlighted result | Shift+Enter | `--action choose` |
| Use the directory currently displayed | Ctrl+Enter in a folder picker | `--action use-current` |
| Browse the parent and highlight the folder you left | Alt+↑ | `--action up` |
| Restore the previous folder, filter and selection | Alt+Left | `--action back` |
| Switch drives on Windows | Click a drive or type `D:` in the path field and press Enter | `--path D:` |
| Enter a relative path or an absolute path | Ctrl+L or Alt+D, type, Enter | `--path <path>` |
| Return to the name filter | Ctrl+F | `--query <words>` |
| Cancel without choosing | Esc | `--action dismiss` |

With a native Windows window and a path picker open, `window choices --window $windowId --action native` starts the system dialog and returns immediately. `window show` reports `pending_operation` until the dialog closes. Check the form for the selected path. Cancelling leaves the built-in picker open. Headless windows reject this action and support choosing paths with `--path` and `--to` without opening any system dialogs.

In the **Add folder** picker, choosing a directory saves a workspace root. In the other pickers, choosing only fills the form. A JAR picker lists JARs first, then directories. Only a file can fill a JAR field.

This example starts in the parent of your current checkout and selects the checkout by name. It leaves the comparison unopened.

```powershell
$repo = Get-Item .
teamy-git window launcher --window $windowId --mode commits --repo $repo.Parent.FullName --picker repository
$state = teamy-git --output-format json window choices --window $windowId --query $repo.Name --to $repo.Name | ConvertFrom-Json
$state.choices.selected
teamy-git window choices --window $windowId --action open
teamy-git window choices --window $windowId --action use-current
```

Other path pickers are `base-folder`, `head-folder`, `base-jar`, `head-jar` and `workspace-folder`. A path change comes before filtering. `--to` requires an exact visible name in the filtered list. Move with `--action first|previous|next|last|page-up|page-down`. Omit the action to inspect the current choice. Use `window show` to read `choices`, including `location.drives`, the current path and the selected number, and `commit_form` or `path_form` to check the field values.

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

## Review a public GitHub pull request

Choose **GitHub** and paste a PR link. Press Enter or click **Open PR #4** for the example below. To browse instead, enter `TeamDman/teamy-docs` or the address of its pull request list and choose **Browse PRs**. The list shows open pull requests. GitHub web filters in the address are ignored.

Filter by title, branch or number. Use `#4` for an exact number. Click anywhere on a result or move with ↑ and ↓ and press Enter. The review opens in the same window. If opening fails, you can retry from the list with your filter intact. Esc returns to the form. Typing validates the address locally. Browsing and opening contact GitHub.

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
teamy-git window launcher --window $windowId --mode github --url TeamDman/teamy-docs --picker pulls
teamy-git window choices --window $windowId --query '#4' --to 4 --action open
```

`window show` reports the selected number in `choices.selected.key`, its address in `choices.selected.value` and the title, branches and pagination in `choices.pulls`. Use `window choices --window $windowId --action more` if another page is available. You can also open a PR directly from its address without browsing.

```powershell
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

Use **Match versions** for the same filenames in sibling Gradle or Maven build folders. Check the versions to compare, then press Ctrl+Enter to see which entries differ across targets. Use `review pairs --jars` to preview and `review batch --all-jars` to save every match. Group changes to a class by JVM name and descriptor with [`session methods`](jar-reviews.md#which-methods-changed-across-the-builds).

See [Review two JAR builds](jar-reviews.md) for raw bytes, optional Java source with a local Vineflower provider, background captures, limits and reproducible checks.
