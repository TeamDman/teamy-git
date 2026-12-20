# Review two JAR builds

Use this when you have two local JVM builds and want to know **which files and methods differ**. Teamy Git compares the entries and their uncompressed bytes. It never runs either input, loads a reviewed class into a JVM, builds the project or fetches dependencies. The bytecode reader works without Java.

## Start from the launcher or PowerShell

Choose **JARs**. Browse for the older build in **Base JAR** and the newer build in **Head JAR**, or drop both files and check their order. Use **Swap sides** if needed. Press Ctrl+Enter. During a large scan use **Cancel** or Esc before the review is saved.

For an equivalent saved review, start in the directory containing the two builds.

```powershell
teamy-git repo browse --jars
$review = teamy-git --output-format json review jars --base base.jar --head head.jar --session builds | ConvertFrom-Json
$review.source.jars.inventory
$review.source.jars.counts
$changes = teamy-git --output-format json files list --session builds | ConvertFrom-Json
$changes.files | Format-Table path, @{Name='Evidence'; Expression={$_.jar.kind}}, @{Name='Methods'; Expression={$_.jar.changed_methods}}
```

The inventory records both archive SHA-256 values, byte sizes and counts of entries. `unchanged`, `added`, `removed` and `modified` count file payloads. Directory records belong to packaging. When packaging also changed, one extra synthetic file explains it. Use `inventory.metadata_path` to find that report, even when the input already contains a file named `@archive/ZIP metadata.txt`.

Only changes are pinned in private Git objects in the application home. Reopening with `teamy-git review gui --session builds` works after the builds move. Use a new session to compare a subsequent rebuild. Embedded archives remain ordinary resources. Refreshing a session does not scan the original inputs again.

## Compare the same builds across versions

When both filenames come from the same version under `build/libs` or `target`, choose **Match versions**. Teamy Git uses those builds as examples. It checks sibling directories for the same filenames and shows the matching versions before reading either archive. **Compare JARs** still opens just the two samples unless you make a selection.

Use Ctrl+Space to check a version and Enter to accept your selection. You can filter the list without losing checked versions. Choose **Clear** to return to the original sample. With multiple versions selected, Ctrl+Enter opens the results in the same window. Use Esc to cancel a scan before saving.

For other layouts, replace one directory name with `*` in each path. Use **literal filenames**. For example, `releases/*/build/libs/before.jar` matches `releases/mc-1.21.0/build/libs/before.jar`. It skips similarly named files and ignores links below the root. The two roots, subpaths and filenames may differ. The name in place of `*` must match on both sides.

```powershell
$base = 'releases/*/build/libs/before.jar'
$head = 'releases/*/build/libs/after.jar'
$matchesFound = teamy-git --output-format json review pairs --jars --base $base --head $head | ConvertFrom-Json
$matchesFound.pairs.name
$matchesFound.base_only
$matchesFound.head_only

# Inspect one target.
teamy-git review jars --base $base --head $head --pair mc-1.21.0

# Save each matching pair, then group repeated changes across the reviews.
$batch = teamy-git --output-format json review batch --base $base --head $head --all-jars | ConvertFrom-Json
$batch.reviews | Format-Table pair, file_count, reused, session_id
$ids = foreach ($review in $batch.reviews) { '--session'; $review.session_id }
teamy-git session compare @ids
```

To review only some targets, replace `--all-jars` with `--jars --pair mc-1.20.1 --pair mc-1.21.0`. Batch mode needs at least two names. Discovery checks the paths without opening archives. A failed scan or cancellation before saving leaves no new reviews. Running the same batch reuses each identical pair, preserving its marks and drafts. New bytes in either archive produce a new review, even if a common resource changed identically on both sides.

The CLI also accepts a pair of sample paths for matching. With an existing launcher and the paths above, preview, select and open in place.

```powershell
teamy-git window launcher --window $windowId --mode jars --base $base --head $head --picker pairs
teamy-git window launcher --window $windowId --all-jars
$comparison = teamy-git --output-format json window submit --window $windowId | ConvertFrom-Json
$comparison.compare_picker.sessions
```

`--all-jars` selects every matching version, even if the picker has a filter. Use repeated `--pair` options on `window launcher` for a subset. The selection records the names at that moment. A newly built version will only join after you select it. Use `--clear-pair` to clear the selection. To cancel from another terminal, run `teamy-git window submit --window $windowId --cancel`.

Choose a changed path with `window compare --window $windowId --path $path`. Inspect `compare_picker.targets` in the JSON reply. Open a target with `window compare --window $windowId --path $path --open $sessionId --if-revision $viewRevision`, using the target's `session_id` and `view_revision`.

## Which methods changed across the builds?

`session methods` groups the changes **within each saved pair** by JVM method name and descriptor. It's useful when different compilers or dependencies produce different class bytes for each target. Two signatures with the same name remain separate. A method changed in every review can have different edits in each.

```powershell
$path = 'demo/Counter.class'
$report = teamy-git --output-format json session methods @ids --path $path | ConvertFrom-Json
$report.methods | Format-Table name, signature, coverage, @{Name='Changes'; Expression={$_.changes.Count}}
$report.targets | Format-Table session_id, target, reviewed
teamy-git session methods @ids --path $path --coverage every
teamy-git session methods @ids --path $path --coverage subset --query 'value bytecode'
```

The `signature` column uses Java names, including packages when types share a name. The labels stay stable when you filter. Use the exact `descriptor` from the same row to open a particular overload.

The first rows cover the most reviews. `--coverage every` requires a change in **every requested session**. `subset` includes methods changed in fewer sessions. `--query` searches the name, readable signature, JVM descriptor and evidence labels, including `added`, `line numbers` and `indices same`. Each matching method includes all its changes, even when just one change matched the words. Use `--offset` and `--limit` to page through the results.

Each target retains its pins and its class classification. A target with no changed entry for this path has no `jar` value. The snapshot cannot tell an unchanged entry from a missing one. A changed class can also have no method evidence. Inspect its `jar.kind` and `jar.reason` and check raw bytes. To bound the result in memory, compare fewer reviews at a time if a single class exceeds 65,536 method changes or 32 MiB of unique names and descriptors.

In **Compare reviews**, select a class and choose **Methods** or press Ctrl+Shift+O. Use the arrows to select a method. Compare its complete JVM descriptor and per-review evidence on the right. Choose a build to open it directly at that overload, or press Enter to open the first listed change. Esc returns to the selected path. The short `signature` with readable type names is for display only. Different Java packages can have the same short name.

```powershell
teamy-git window compare --window $windowId @ids --path $path
$w = teamy-git --output-format json window compare-methods --window $windowId --path $path --query value | ConvertFrom-Json
$picked = $w.compare_picker.methods.selected
if ($picked) {
    $id = $picked.changes[0].session_id
    $target = $w.compare_picker.targets | Where-Object session_id -eq $id
    teamy-git window compare-methods --window $windowId --path $path --method $picked.name --descriptor $picked.descriptor --open $id --if-revision $target.view_revision
}
```

To select a different overload, pass `--method` and `--descriptor` without `--open`. `--query` and `--coverage` set the filters for that call. `window show` reads the current selection without changing it. Use `window compare-methods --window $windowId --dismiss` to return to the path list without opening a review.

## Compare two versions of a class

When a class changed in two reviews, `files variants` compares the resulting classes directly. Pass `--side base` to compare the originals. Use the batch above and a shared path from `session compare`.

```powershell
$versions = @('--left', $batch.reviews[0].session_id, '--right', $batch.reviews[1].session_id)
$path = 'demo/Counter.class'
teamy-git files variants @versions --path $path --split --context 3
teamy-git files variants @versions --path $path --side base --class-view raw
teamy-git files variants @versions --path $path --method value --descriptor '(I)I'
```

`jar` describes differences **between the two selected versions**. A method listed in one review may be unchanged across versions. Check `class.methods` in the version diff for exact method names and descriptors. `same_entry` checks the whole class even when viewing one method or a truncated listing. A missing class and a zero-length payload remain distinct. The left and right line counts refer to the generated listing. Its rows carry no blob byte ranges. Java source is available within a single saved review.

In **Compare reviews**, select a class and press Ctrl+D. Change the versions with the two selectors. **Heads** compares the results and **Bases** compares the originals. Ctrl+Shift+O lets you search for a changed method. **Swap** preserves the method. Choosing another pair or switching between bases and heads resets the method filter because the changes can differ.

```powershell
teamy-git window compare --window $windowId @ids --path $path
teamy-git window variants --window $windowId @versions --path $path
teamy-git window variants --window $windowId --methods --query value
teamy-git window variants --window $windowId --method value --descriptor '(I)I'
teamy-git window variants --window $windowId --class-view raw
teamy-git window variants --window $windowId --dismiss
```

`window show` reports the current pair at `compare_picker.variant_diff`. Check `jar`, `class_selection`, `class_truncated` and `method_picker` there. Use `--class-view bytecode` with no method to return to the default listing. Esc or `window variants --dismiss` closes the method picker first, then the diff. These actions leave progress in both reviews untouched.

## Read the evidence

The reader initially favors a class with changed instructions. Use the entry filter above **Changed files** or pass `--jar-kind` to `files list`, `files tree` or `window filter`. Keep the default filter for the complete review.

| Filter | Meaning |
| --- | --- |
| `bytecode` | Changed instruction bytes or exception table in a method matched by JVM name and descriptor. Constant-pool reordering alone can change the operand bytes. |
| `signature` | A class, field or method declaration or membership changed. A changed descriptor produces a removed and an added method. |
| `line-numbers-only` | Every differing byte belongs to a validated two-byte [line number](https://docs.oracle.com/javase/specs/jvms/se25/html/jvms-4.html#jvms-4.7.12). The offsets, code and remaining bytes match. |
| `unclassified` | Other byte differences or a class the reader could not parse. Inspect `jar.reason`, changed constant references and **Raw bytes**. |
| `class-added` / `class-removed` | A parsed class is present only on one side. |
| `resource` | Any other changed payload, including the manifest and signatures under `META-INF`. |
| `archive-metadata` | A separate report of ZIP header, order, directory, comment or compression differences. |

Each file has one primary category. A class with a new method and a changed method body appears under **Bytecode** with `signature_changed` set. Method rows retain the individual evidence. Equal printed instructions can still reference different constants or methods. The **Constant ref.** label calls out that case. Even matching generated Java does not establish that execution will be equivalent.

Search for `indices` in the method picker to see where **only constant pool indices differ in the instruction bytes**. Each matching method has `code_changes.pool_indices_only` in `files diff`. It counts all instruction references, including unchanged indices. **Same symbols** means that all of them resolve to matching pool entries after following their links. **Changed symbols** means at least one target differs. Dynamic constants and calls require the separate bootstrap table, so they count as unresolved. The exception table, declarations and other class bytes can still change. These methods remain under **Bytecode**.

When you choose a method in **Bytecode**, the reader jumps to the first instruction with a changed symbol if only pool indices differ. For identical instructions referencing a changed pool entry, it jumps to the first affected use. The label `@0012` means bytecode offset 12 inside this method. These offsets appear as `code_changes.pool_indices_only.first_changed_symbol_pc` and `code_changes.first_constant_pc` respectively. `class.reference_head_line` in the focused `files diff` or `files variants` report gives the corresponding one-based line in the full listing when available. This address helps locate evidence. It makes no claim about behavior at runtime.

Exception handlers show both the slot number and the caught type. Slot zero catches any exception. Search the picker for `catch` or `handler` to find them. In `code_changes.catch_change`, `reindexed` means only indices changed in the table and all caught types still match. `different-type` compares aligned handlers, including references that changed at the same slot. `layout` reports a different handler count, protected range or destination. The separate `exception_table` flag compares the raw table bytes.

Select a class in the tree. Use the method button to focus on one overload. **Bytecode** shows offsets, instructions and their original bytes. **Raw bytes** compares the complete class in differing 16-byte blocks. Switch back to bytecode at any time. Ctrl+F searches the displayed text. Ctrl+Shift+S toggles split layout. Alt+Z wraps long lines. You can mark an entry reviewed. Draft anchors require original text from a resource and are unavailable on generated listings.

The example paths and descriptors below match the generated test pair. Substitute a path and method from your own results. Quote descriptors in PowerShell, including the return type.

```powershell
$entry = 'demo/Counter.class'
$diff = teamy-git --output-format json files diff --session builds --path $entry | ConvertFrom-Json
$diff.class.methods | Format-Table name, descriptor, kind
teamy-git files diff --session builds --path $entry --method value --descriptor '(I)I'
teamy-git files diff --session builds --path $entry --class-view raw
teamy-git files list --session builds --jar-kind line-numbers-only
teamy-git files search --session builds --jar-kind bytecode --text iconst_2 --changes-only
```

Use **Ctrl+Shift+F** to search the filtered entries. Cross-file search uses the default class listing, resource text and the ZIP report. It never runs a decompiler. Opening a hit in the same class can switch from a method, Java or raw bytes back to the full bytecode listing. Alt+Left returns to your previous view. In the JSON report, `listing` identifies generated coordinates and `truncated_listings` counts incomplete listings.

## Optional Java source

Set these variables **before starting the reader**. Use absolute paths to a trusted local Java runtime and the unmodified [Vineflower](https://vineflower.org/usage/) 1.12.0 artifact. Java 17 is the tested runtime. If `TEAMY_GIT_JAVA` is unset, the provider looks under `JAVA_HOME/bin`.

```powershell
$env:TEAMY_GIT_JAVA = (Get-Command java.exe).Source
$env:TEAMY_GIT_VINEFLOWER = (Resolve-Path .\tools\vineflower-1.12.0.jar).Path
$java = teamy-git --output-format json files diff --session builds --path $entry --class-view source --method value --descriptor '(I)I' --syntax --inline | ConvertFrom-Json
$java.class.source
$java.class.java_methods
$java.lines.text
```

Select **Java** to generate text for that class only. A focused method uses the JVM name and descriptor, a declaration token from the provider and a checked Java syntax range. If the match is ambiguous or missing, the whole class stays visible with a reason. `class.java_methods` reports inclusive line ranges in the complete generated files. Focused diff line numbers start at 1. `class.source.provenance` records provider, input and full Java hashes, plus per-side diagnostics. Isolated classes can lack their enum helpers or anonymous classes. Look for a warning above the diff and consult the original bytecode.

The window retains one result in memory so switching methods can reuse it. Returning through history never starts Java. A timeout, failure or cancellation leaves the prior view intact. Nothing is downloaded.

## Control a running window

Use the same app home and executable for both terminals. With the provider configured, start `teamy-git gui --headless` for [background screenshots](../README.md#capture-screenshots-in-the-background) or use the visible app. Choose the intended window ID from `window list`.

```powershell
$windows = (teamy-git --output-format json window list | ConvertFrom-Json).windows
$windows | Format-Table window_id, pid, display, state
$win = Read-Host 'Window ID'
$w = teamy-git --output-format json window attach --window $win --session builds | ConvertFrom-Json
$w = teamy-git --output-format json window select-file --window $win --path $entry --if-revision $w.view_revision | ConvertFrom-Json
teamy-git window class --window $win --class-view source --method value --descriptor '(I)I' --if-revision $w.view_revision
teamy-git window capture --window $win --no-tooltips --out method.png
teamy-git window class --window $win --class-view bytecode --if-revision $w.view_revision
```

Use **Ctrl+Shift+O** or the method button to find a changed overload. Each word can match the name, readable signature, JVM descriptor or change type. Try `value (int)` to pick out a single integer argument. For example, `write added` finds new overloads of writers. Use ↑ and ↓ to move and Enter to choose. The numbers are one-based positions in `files diff`’s `class.methods` list. Filtering preserves the numbers. Choose **All changes** in Bytecode or **Whole class** in Java to clear the method focus. From Raw bytes the picker returns to Bytecode. The command palette (F1) also lists all three views.

```powershell
$methods = teamy-git --output-format json window methods --window $win --query 'value (I)I' | ConvertFrom-Json
if ($methods.method_picker.visible_count -eq 1) {
    teamy-git window methods --window $win --pick $methods.method_picker.selected_number --if-revision $methods.view_revision
} else {
    teamy-git window methods --window $win --dismiss
}
```

Each `window class` invocation specifies the complete selection. Pass the method and descriptor again to keep the focus when changing views. With just `--class-view source`, the command shows the whole Java class. The view buttons in the app retain the current method between Bytecode and Java.

With the picker open, use `window methods --window $win --all --if-revision $methods.view_revision` to clear a focus. A hidden number or a stale revision leaves the current selection in place.

`window show` exposes `jar`, `jar_counts`, `class_selection`, `java_source` and `pending_operation`. Changing the class view is temporary. Other commands may advance the saved view revision. Use a fresh `window show` after changing the file, layout or reviewed state.

To open a new pair from the same window, use `window launcher --window $win --mode jars --base $basePath --head $headPath` with absolute paths. Optional `--picker base-jar` or `--picker head-jar` browses candidates and `--swap` exchanges sides. Finish choosing files before `window submit --window $win`. A second terminal can use `window submit --window $win --cancel` during a scan or `window class --window $win --cancel` during Java preparation.

## Bounds and repeatable checks

- Single-volume ZIP32 with stored or deflated payloads. Each archive may contain up to 20,000 entries in a 128 MiB file. The central directory limit is 16 MiB. Expanded data is limited to 32 MiB per entry and 512 MiB per archive. Ambiguous names, conflicting headers, unsupported compression, encrypted entries, symlinks and incomplete payloads are rejected. No archive paths are extracted to disk.
- Class analysis supports up to 8 MiB and 8,192 methods or fields per class. Listings stop at 32,768 rows or 2 MiB per side. See `class.truncated`. Selecting one changed method can reduce the output.
- The optional provider must match SHA-256 `1dfcfe974395734fa467ce620661c7623d05ba83670de0529b1fbd63ff548b9d`. Only the verified tool goes on the classpath. Each side gets one class file of at most 1 MiB. The pair has a 12-second process deadline. Each process uses a 192 MiB Java heap, one decompiler thread and output limits of 2 MiB on stdout and 64 KiB on stderr. These limits do not isolate an untrusted runtime.
- The fixture compares a line shift in `demo/Shifted.class`, an instruction change in `demo/Counter.value(I)I` with the other overload intact, and a changed JSON resource. The normal tests work without a JDK. The last two commands below explicitly use the configured provider and no native window.

```powershell
cargo test -p teamy-git-jar
cargo test -p teamy-git --test folder_review -- jars::
cargo test -p teamy-git --test gui_live_window -- live_jars::
cargo test -p teamy-git --test folder_review -- --ignored jars::java_source_is_derived_from_pins_and_keeps_raw_evidence --exact
cargo test -p teamy-git --test gui_live_window -- --ignored live_jars::live_java_matches_cli_and_preserves_evidence --exact
```
