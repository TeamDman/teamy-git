# Browse public GitHub stars

Choose a public login once. Both user commands work offline.

```powershell
teamy-git hub user set TeamDman
teamy-git hub user show
teamy-git hub stars list
```

Logins are case-insensitive. `show` prints the normalized login and its source. An explicit `--user` wins for one invocation, then the configured login, then the last successful refresh for older catalogs. A configured login stays selected when you refresh another account. An open picker stays on the login it started with.

## Find a repository in the terminal

With interactive input and output, `list` opens an inline picker. Its first visit imports that account. Later visits show saved rows immediately and check for recent stars. Type any part of a repository name, topic, language or description to filter the results.

| Key | Effect |
| --- | --- |
| ↑ / ↓, Page Up / Down, Home / End | Move through matches. |
| Backspace, Ctrl+U | Delete a character or clear the query. |
| Ctrl+R | Check for recent stars again, keeping the query and the selected repository when it still matches. Only one refresh runs at a time. |
| Enter | Close the picker and print the selected GitHub URL. |
| Esc or Ctrl+C | Close the picker and cancel any outstanding work. |

The status line counts HTTP requests, pages and stars read. GitHub initially tells us only the last page. For example, `≤4800` is the upper bound for 48 pages. The final page supplies the exact count. During a quota wait you can still search saved stars. For a first import the picker can show the forward pass marked **Unverified** until verification finishes. These rows are never written to the catalog without verification.

An update stops as soon as a page contains a star older than the newest saved star. This usually costs one request when nothing has changed. Ties can span pages, so the cutoff is inclusive. Use `hub stars refresh` periodically to reconcile removals and older changes. On `list`, `--since` filters what you see independently of this update.

## Read saved stars offline

```powershell
teamy-git hub stars list --offline
teamy-git hub stars list --since 7d --output-format json
teamy-git hub stars list --user octocat --output-format csv > stars.csv
teamy-git hub stars list --output-format text
```

`--offline` opens the picker without network access and disables Ctrl+R. Redirection, a noninteractive terminal or an explicit output format gives a one-shot offline report. Rows are ordered by descending star time, then numeric repository ID. The ID stays the same through a rename.

Both `list --since` and `refresh --since` accept a duration such as `1d 2h` or an RFC 3339 timestamp with an explicit offset. Teamy Git resolves a duration once and includes stars at the cutoff. `starred_at` is when the user starred the repository. `observed_at` records when Teamy Git read that row from GitHub.

* Text shows the user, coverage, star times, repository names and links.
* JSON contains `records`, `filtered_since` and the saved `refresh` receipt. The receipt counts refer to the saved catalog before the list filter.
* CSV has one row per star and a header even for an empty list. The topics field is a JSON array. CSV prefixes possible spreadsheet formulas with an apostrophe. JSON preserves the original text.

Use `--output-format text`, `json` or `csv` to override the terminal default. Redirected stdout defaults to JSON.

## Refresh and reconcile

```powershell
teamy-git hub stars refresh
teamy-git hub stars refresh --since 24h
teamy-git hub stars refresh --since 2026-12-01T00:00:00Z --output-format text
```

Teamy Git uses the [public stars endpoint](https://docs.github.com/en/rest/activity/starring#list-repositories-starred-by-a-user). The client connects directly to `api.github.com` without a token, cookies, redirects or automatic proxy credentials. Networks that require an outbound proxy may block the refresh.

`teamy-git hub stars refresh [--user USERNAME] [--since WHEN | --resume] [--max-pages N]` returns a receipt. JSON and CSV include request counts, observed and stored counts, removals, the newest saved star time, the last complete refresh, HTTP status and quota information when available. Check `status` for `complete`, `partial`, `busy`, `failed`, `rate-limited`, `visibility-unknown` or `cancelled`. A failed attempt exits with a nonzero status even when it returns a structured receipt. Invalid inputs and unreadable catalogs fail before a scan starts.

| Command | What changes |
| --- | --- |
| `teamy-git hub stars refresh` | A complete scan replaces this user's visible membership. Only a verified full result can remove a saved row. |
| `teamy-git hub stars refresh --resume` | Recheck a saved full pass after quota reset. Every page must match before the results can be published. |
| `teamy-git hub stars refresh --since 7d` | A partial scan merges matching records by ID. It keeps unobserved rows, even those that may have disappeared within the selected range. |

Run a complete refresh periodically. Old names and visibility can change. GitHub returns current visible stars. A missing repository does not prove that the user unstarred it, and the catalog cannot reconstruct event history.

GitHub has no server-side star-time cutoff. Teamy Git requests `application/vnd.github.star+json` in descending creation order, with 100 rows per page. It checks the origin, account path, query and consecutive page number in the next link. GitHub can use a numeric account alias in these links. That alias must stay consistent, and every request still uses the chosen login. The scan stops at a strictly older star or the end of the list.

For a multi-page result, Teamy Git rechecks every page in reverse order. Full refreshes require fresh responses for every page. A repository ID that crosses a page boundary during a full scan stops the scan before a checkpoint can be saved. Only a partial scan can reuse a nonterminal page after an ETag check. A changed pagination boundary, repository ID or star instant aborts the refresh. An ordinary rename or description update can pass when the ordered membership is unchanged. This reduces page drift but cannot turn GitHub's live endpoint into an atomic snapshot.

The default limit is 100 logical pages. `--max-pages N` can lower the limit. Reaching it before coverage is established fails the refresh. Each response is limited to 4 MiB. Each scan attempt has a 128 MiB network budget and a ten-minute deadline. The terminal can wait between attempts.

## Resume a large public catalog

GitHub [allows 60 anonymous requests per hour](https://docs.github.com/en/rest/using-the-rest-api/rate-limits-for-the-rest-api#primary-rate-limit-for-unauthenticated-users), shared by IP address. A single page takes one request. Multiple pages take one request per page in each direction. GitHub's [conditional request exemption](https://docs.github.com/en/rest/using-the-rest-api/best-practices-for-using-the-rest-api#use-conditional-requests-if-appropriate) for a `304` requires authorization, so the anonymous client counts every recheck.

For 4,761 visible stars, 48 pages require 96 requests. With a fresh 60-request budget, the first pass reads 48 pages and leaves 12 requests unused. Interactive `list` and `refresh` show a countdown, release the writer lock and automatically continue verification after reset. A matching checkpoint allows `list` to continue if you closed it during the wait or partway through verification. A missing or damaged diagnostic cannot invalidate the checkpoint. A missing or invalid checkpoint starts a fresh update instead. The client honors Retry-After and the primary quota reset. It stops if the required budget exceeds the advertised limit, the checkpoint will expire, or it would wait more than five times or three hours in total. This allows two hourly resets if the first window started nearly exhausted. Each checkpoint still expires two hours after its own scan started. The progress line and final interactive summary count requests across waits in this invocation. A saved receipt always describes the final attempt.

For scripts, redirect output or specify an output format. Each command makes one attempt and returns a receipt. When there is too little quota to verify the completed first pass, the receipt says `rate-limited`, even if the last HTTP response was `200`. It exits nonzero and leaves the catalog, default user and last complete time unchanged. Check `resume_until` before proceeding. The quota fields show the most recent values GitHub reported. When a response omits the remaining count, Teamy Git subtracts that request from the last known budget before deciding whether to continue.

```powershell
teamy-git hub stars refresh --user octocat --output-format json
# Only when the receipt offers a checkpoint, after quota resets
teamy-git hub stars refresh --user octocat --resume --output-format json
```

Use the same login, especially on the first refresh. Observe `retry_after_seconds` and `rate_reset_unix` and allow enough quota for the entire reverse pass. Finish within two hours of the first scan's start. The second command reads pages 48 through 1 with fresh requests. The ordered IDs, star instants and page boundaries must all match. Only these fresh responses supply the saved metadata. A changed page, a different account, an expired checkpoint or a newer successful refresh for that account requires a new full scan.

| Receipt field | First pass in this example | Successful resume |
| --- | ---: | ---: |
| `pages` | 48 | 48 |
| `requests` made by this attempt | 48 | 48 |
| `required_requests` to finish this attempt | 96 | 48 |
| `resumed_pages` from the checkpoint | 0 | 48 |
| `rechecked_pages` verified by this attempt | 0 | 48 |
| `rate_remaining` with fresh budgets | 12 | 12 |

Only a complete forward pass can be staged. An interrupted resume starts verification again from the last page. If the forward pass ran out of quota, retry after reset. With 60 requests per window the two-pass method can verify up to 6,000 stars when the full quota is available both times. If either pass needs more than one full quota window, use a narrower `--since` range to update recent stars. That leaves older membership unresolved. `--since` and `--resume` are mutually exclusive. There is no authenticated mode. The client never selects a token, broker lease or private repository scope.

## What an empty response means

[GitHub can return an empty list for a private profile](https://docs.github.com/en/rest/activity/starring#list-repositories-starred-by-a-user) even when the account has stars. A bare anonymous `[]` yields `visibility-unknown` and a nonzero exit, even on a later page or during `--resume`. An empty page inside linked pagination also fails without publishing. Check the profile's public visibility. A genuinely empty account cannot be confirmed through this endpoint anonymously, so this command cannot clear the last saved row. A nonempty response with no stars inside the requested time range is still a valid partial observation.

## Storage and recovery

`hub user set` atomically saves a versioned login preference in `hub/user.json` under the application home. It never changes the catalog or requires a credential. The versioned catalog lives in `hub/stars/catalog.json` under the application home, selectable with `TEAMY_GIT_HOME`. A successful refresh publishes the records, fallback login, latest receipt and last complete refresh time together. One writer holds a separate lock for the scan. Readers keep using the previous commit. Windows sharing violations get three short retries before publication fails. A second writer gets a busy receipt and a nonzero exit.

Teamy Git reads the original version 1 catalog. The next successful refresh publishes version 2 with explicit quota and resume fields. Older builds may reject that version. Keep using the same build for both passes.

The separate `hub/stars/pending-LOGIN.json` file holds one checkpoint of at most 2 MiB per login. It records account and visibility scope, the prior catalog timestamp and the ordered ID and star time for each row on each page. It contains no repository descriptions, HTTP response bodies, ETags or credentials. The file can remain after a successful refresh. Its old baseline prevents replay, and the next staged pass replaces it.

An unsuccessful network attempt leaves the catalog and its frontier unchanged. The command exits unsuccessfully and writes the latest failure to `hub/stars/last-failure-LOGIN.json` when storage is available. This diagnostic records the latest failure for that login, even after a later success. The authoritative receipt is in the catalog. Cancellation can suppress stdout. If interrupted around publication, inspect the saved receipt with `list --output-format json`. A malformed saved catalog must be recovered before refreshing.

## Implementation references

The [inline picker](../src/terminal/stars/picker.rs) uses Nucleo 0.5 to match one searchable text column per repository with smart case and normalization. Cloud Terrastodon's `crates/user_input/src/picker/picker_ui.rs` and `picker_candidate_store.rs` inspired the matcher and stable selection. Teamy Git keeps the repository ID across reloads and uses its own inline viewport so the selected URL goes to the shell after restoration.

The [GitHub crate](../crates/teamy-git-github/src/stars/mod.rs) reuses Teamy Git's reqwest, Facet and HTTP policy. The asynchronous stars reader can interrupt a pending body read. Chrono and humantime already appear in the lockfile. Octocrab 0.55.6 implements the same [timestamped request](https://github.com/XAMPPRocky/octocrab/blob/024c9930527b4f881c9056aacf2c580f52cba6c3/src/api/activity/starring.rs#L278-L292) and returns a page of [timestamped repository records](https://github.com/XAMPPRocky/octocrab/blob/024c9930527b4f881c9056aacf2c580f52cba6c3/src/models/activity.rs#L58-L64). The existing stack lets the reader validate pagination, byte limits and per-page evidence directly without another client.

Cloud Terrastodon's [cache implementation](https://github.com/AAFC-Cloud/Cloud-Terrastodon/tree/ca43c85c249d1d459e776dea42581885e3e90cfe/crates/cache/src) separates `WorkCache` ownership, `CacheScope`, `AuthPartition`, `ArtifactEntry` and `CachedWorkSpec`. Its [Gitea adapter](https://github.com/AAFC-Cloud/Cloud-Terrastodon/blob/ca43c85c249d1d459e776dea42581885e3e90cfe/crates/gitea/src/gitea_api_support.rs#L124-L150) checks cancellation between pages. The [cache manifest](https://github.com/AAFC-Cloud/Cloud-Terrastodon/blob/ca43c85c249d1d459e776dea42581885e3e90cfe/crates/cache/Cargo.toml) also depends on CT registry and pathing. Teamy Git owns a [small in-memory artifact](../crates/teamy-git-github/src/stars/artifact.rs) scoped to one refresh. Its identity includes the canonical URL with user, sort and page, the media type and a public anonymous partition. There is no shared cache root or reuse across refreshes.

For a shared implementation, extract CT's logical identity, partition validation, artifact lifecycle and work coordination into a provider-neutral library with an injected cache root. Leave registry discovery and default paths in the CT adapter. Make `crates/teamy-git-github/src/stars/artifact.rs` the adapter for that library. Retain the short-lived anonymous scope in `stars/transport.rs` and revalidate each page before reuse. Keep pagination, timestamp filtering, numeric ID reconciliation and durable publication in the GitHub crate.
