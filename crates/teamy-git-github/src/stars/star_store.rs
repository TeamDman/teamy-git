use super::MAX_PAGES;
use super::RefreshReceipt;
use super::RefreshStatus;
use super::StarEvent;
use super::StarList;
use super::StarQuery;
use super::StarTime;
use super::StarUser;
use super::catalog::Catalog;
use super::catalog::NO_ACCOUNT;
use super::progress::Observer;
use super::scan::Scan;
use super::scan::scan;
use super::staged_scan::StagedScan;
use super::transport::Transport;
use eyre::Context;
use eyre::bail;
use eyre::ensure;
use eyre::eyre;
use facet::Facet;
use std::fs;
use std::fs::File;
use std::fs::OpenOptions;
use std::fs::TryLockError;
use std::io;
use std::io::ErrorKind;
use std::io::Read;
use std::io::Write;
use std::path::Path;
use std::path::PathBuf;
use std::time::Duration;
use teamy_cancellation::CancellationScope;
use tempfile::NamedTempFile;
use tokio::task::spawn_blocking;
use tokio::time::sleep;
use tokio::time::timeout;

const MAX_CATALOG: u64 = 64 * 1024 * 1024;
const FILE: &str = "catalog.json";
const MAX_CHECKPOINT: u64 = 2 * 1024 * 1024;
pub(super) const MAX_FAILURE: u64 = 1024 * 1024;
// Include the location without echoing contents from a damaged local file.
pub(super) fn json_location(error: &facet_json::DeserializeError) -> String {
    error
        .span
        .map_or_else(String::new, |span| format!(" at byte {}", span.offset))
}

const SCAN_TIMEOUT: Duration = Duration::from_mins(10);

fn checkpoint_name(user: &StarUser) -> String {
    format!("pending-{user}.json")
}

/// An explicit application-owned path. No CLI, ambient account or shared cache.
#[derive(Clone, Debug)]
pub struct StarStore {
    pub(super) observer: Observer,
    pub(super) hub: PathBuf,
    pub(super) directory: PathBuf,
    #[cfg(test)]
    fixture: Option<reqwest::Url>,
}

impl StarStore {
    #[must_use]
    pub fn new(app_home: &Path) -> Self {
        Self {
            observer: Observer::default(),
            hub: app_home.join("hub"),
            directory: app_home.join("hub/stars"),
            #[cfg(test)]
            fixture: None,
        }
    }

    /// Attach a nonblocking progress listener scoped to this store handle.
    #[must_use]
    pub fn with_events(mut self, listener: impl Fn(StarEvent) + Send + Sync + 'static) -> Self {
        self.observer = Observer::new(listener);
        self
    }

    #[cfg(test)]
    pub(super) fn fixture(home: &Path, origin: reqwest::Url) -> Self {
        assert_eq!(origin.host_str(), Some("127.0.0.1"));
        Self {
            fixture: Some(origin),
            ..Self::new(home)
        }
    }

    pub(super) fn load(&self) -> eyre::Result<Catalog> {
        let file = match File::open(self.directory.join(FILE)) {
            Err(e) if e.kind() == ErrorKind::NotFound => return Ok(Catalog::default()),
            other => other.wrap_err("Cannot read the saved GitHub stars catalog")?,
        };
        let mut bytes = Vec::new();
        file.take(MAX_CATALOG + 1).read_to_end(&mut bytes)?;
        ensure!(
            bytes.len() as u64 <= MAX_CATALOG,
            "Stars catalog exceeds 64 MiB"
        );
        let catalog: Catalog = facet_json::from_slice(&bytes).map_err(|err| {
            eyre!(
                "Invalid stars catalog{}. Restore a valid catalog before updating it",
                json_location(&err)
            )
        })?;
        catalog.validate()?;
        Ok(catalog)
    }

    pub(super) fn load_checkpoint(&self, user: &StarUser) -> eyre::Result<StagedScan> {
        let input = File::open(self.directory.join(checkpoint_name(user))).wrap_err_with(|| {
            format!("No readable checkpoint for {user}. Start a full refresh without --resume")
        })?;
        let mut bytes = Vec::new();
        input.take(MAX_CHECKPOINT + 1).read_to_end(&mut bytes)?;
        ensure!(
            bytes.len() as u64 <= MAX_CHECKPOINT,
            "Stars checkpoint exceeds 2 MiB"
        );
        facet_json::from_slice(&bytes).map_err(|err| {
            eyre!(
                "Invalid stars checkpoint{}. Start a new full refresh without --resume",
                json_location(&err)
            )
        })
    }

    /// Read a single committed snapshot without locking, creating files or initializing HTTP.
    /// # Errors
    /// Rejects unreadable catalogs and accounts without a successful refresh.
    pub fn list(&self, query: &StarQuery) -> eyre::Result<StarList> {
        let query = self.preferred(query)?;
        let catalog = self.load()?;
        let user = catalog.select(&query)?;
        catalog.snapshot(&query)?.ok_or_else(|| {
            eyre!(
                "No local catalog for {user}. Run teamy-git hub stars refresh --user {user} first"
            )
        })
    }

    /// # Errors
    /// A missing snapshot is a first use. Invalid storage remains an error.
    pub fn snapshot(&self, query: &StarQuery) -> eyre::Result<Option<StarList>> {
        self.load()?.snapshot(&self.preferred(query)?)
    }

    async fn publish<T: Facet<'static>>(
        &self,
        name: &str,
        value: &T,
        limit: u64,
        cancel: Option<&CancellationScope>,
    ) -> eyre::Result<()> {
        Self::publish_at(&self.directory, name, value, limit, cancel).await
    }

    pub(super) async fn publish_at<T: Facet<'static>>(
        directory: &Path,
        name: &str,
        value: &T,
        limit: u64,
        cancel: Option<&CancellationScope>,
    ) -> eyre::Result<()> {
        let bytes =
            facet_json::to_string(value).map_err(|e| eyre!("Cannot encode {name} ({e})"))?;
        ensure!(
            bytes.len() as u64 <= limit,
            "{name} exceeds the {limit}-byte limit"
        );
        let parent = directory.to_owned();
        let mut staged = spawn_blocking(move || -> io::Result<_> {
            let mut staged = NamedTempFile::new_in(parent)?;
            staged.write_all(bytes.as_bytes())?;
            staged.as_file().sync_all()?;
            Ok(staged)
        })
        .await
        .wrap_err("Could not join the GitHub file writer")??;
        // Publication is the commit point. A cancellation before this handoff
        // leaves the old file byte-for-byte unchanged.
        let target = directory.join(name);
        let mut delays = [20, 50, 100].into_iter();
        loop {
            if cancel.is_some_and(CancellationScope::is_cancelled) {
                bail!("Star refresh cancelled before publication");
            }
            let Err(failure) = staged.persist(&target) else {
                break;
            };
            // A Windows editor or scanner can briefly deny DELETE sharing.
            // Reuse the flushed stage and recheck cancellation before retry.
            if cfg!(windows)
                && matches!(failure.error.raw_os_error(), Some(5 | 32 | 33))
                && let Some(delay) = delays.next()
            {
                staged = failure.file;
                sleep(Duration::from_millis(delay)).await;
            } else {
                return Err(failure.error.into());
            }
        }
        #[cfg(unix)]
        if let Ok(directory) = File::open(directory) {
            let _ = directory.sync_all();
        }
        Ok(())
    }

    /// Public access only. The last successful refresh supplies a fallback
    /// when no account is configured. An inclusive cutoff always produces a partial merge.
    /// # Errors
    /// Configuration and storage failures return errors. A started refresh
    /// produces a typed receipt, including on unsuccessful HTTP attempts.
    pub async fn refresh(
        &self,
        query: &StarQuery,
        max_pages: Option<u32>,
        cancel: &CancellationScope,
    ) -> eyre::Result<RefreshReceipt> {
        self.attempt(query, max_pages, cancel, false).await
    }

    /// Resume an incomplete full verification for the selected account.
    /// # Errors
    /// Rejects partial queries and invalid storage. A missing, expired or
    /// superseded checkpoint produces a failed receipt without any HTTP.
    pub async fn resume(
        &self,
        query: &StarQuery,
        max_pages: Option<u32>,
        cancel: &CancellationScope,
    ) -> eyre::Result<RefreshReceipt> {
        ensure!(
            query.since.is_none(),
            "--resume cannot be combined with --since"
        );
        self.attempt(query, max_pages, cancel, true).await
    }

    async fn attempt(
        &self,
        query: &StarQuery,
        max_pages: Option<u32>,
        cancel: &CancellationScope,
        resume: bool,
    ) -> eyre::Result<RefreshReceipt> {
        let limit = max_pages.unwrap_or(MAX_PAGES);
        ensure!(
            (1..=MAX_PAGES).contains(&limit),
            "--max-pages must be between 1 and {MAX_PAGES}"
        );
        cancel.bail_if_cancelled()?;
        let query = self.preferred(query)?;
        if query.user.is_none() && !self.directory.join(FILE).try_exists()? {
            bail!(NO_ACCOUNT);
        }
        fs::create_dir_all(&self.directory)?;
        let lease = OpenOptions::new()
            .read(true)
            .write(true)
            .create(true)
            .truncate(false)
            .open(self.directory.join("refresh.lock"))?;
        let busy = match lease.try_lock() {
            Ok(()) => false,
            Err(TryLockError::WouldBlock) => true,
            Err(TryLockError::Error(e)) => return Err(e.into()),
        };
        let mut catalog = self.load()?;
        let mut receipt = catalog.begin(&query)?;
        if busy {
            receipt.status = RefreshStatus::Busy;
            receipt.error =
                Some("Another stars refresh owns this catalog. Retry after it finishes".to_owned());
            return Ok(receipt);
        }
        // The parent must keep polling until we can record cancellation. The
        // network operation itself remains immediately interruptible.
        cancel
            .deferred("Record star refresh outcome", |scope| async move {
                let outcome = self
                    .collect(&mut catalog, &mut receipt, limit, &scope, resume)
                    .await;
                let result = match outcome {
                    Ok(saved) => saved,
                    Err(error) => {
                        receipt.finished_at = StarTime::now();
                        if scope.is_cancelled() {
                            receipt.status = RefreshStatus::Cancelled;
                            receipt.error = Some("Star refresh cancelled".to_owned());
                        } else {
                            receipt.error = Some(error.to_string());
                        }
                        let name = format!("last-failure-{}.json", receipt.user);
                        if let Err(write_error) =
                            self.publish(&name, &receipt, MAX_FAILURE, None).await
                        {
                            receipt.error = Some(format!(
                                "{}. Could not save failure receipt ({write_error})",
                                receipt.error.as_deref().unwrap_or_default()
                            ));
                        }
                        receipt
                    }
                };
                drop(lease);
                Ok(result)
            })
            .await
    }

    async fn collect(
        &self,
        catalog: &mut Catalog,
        receipt: &mut RefreshReceipt,
        limit: u32,
        cancel: &CancellationScope,
        resume: bool,
    ) -> eyre::Result<RefreshReceipt> {
        let baseline = catalog.last_update(&receipt.user);
        let checkpoint = resume
            .then(|| self.load_checkpoint(&receipt.user))
            .transpose()?;
        let source = Transport::new(
            &receipt.user,
            self.observer.clone(),
            #[cfg(test)]
            self.fixture.as_ref(),
        )?;
        let outcome = tokio::select! {
            biased;
            () = cancel.cancelled() => { bail!("Star refresh cancelled"); },
            response = timeout(SCAN_TIMEOUT, scan(source, receipt, limit, cancel, baseline, checkpoint)) =>
                response.wrap_err("Star refresh exceeded ten minutes")??,
        };
        let rows = match outcome {
            Scan::Verified(rows) => rows,
            Scan::NeedsQuota(stage) => {
                let user = &receipt.user;
                stage
                    .validate(user, baseline, limit, StarTime::now())
                    .inspect_err(|_| receipt.status = RefreshStatus::Failed)?;
                self.publish(&checkpoint_name(user), &stage, MAX_CHECKPOINT, Some(cancel))
                    .await
                    .wrap_err(
                        "Insufficient quota and unable to save the verification checkpoint",
                    )?;
                receipt.resume_until = Some(stage.deadline());
                let remaining = receipt
                    .rate_remaining
                    .map_or_else(|| "unknown".to_owned(), |r| r.to_string());
                bail!(
                    "Full refresh needs {} requests for {} pages including reverse verification. Sent {}, GitHub last reported {remaining} remaining. Catalog unchanged. After quota reset run teamy-git hub stars refresh --user {user} --resume with at least {} requests available before {}",
                    2 * receipt.pages,
                    receipt.pages,
                    receipt.requests,
                    receipt.pages,
                    stage.deadline()
                );
            }
        };
        let saved = catalog.reconcile(receipt.clone(), rows);
        catalog.validate()?;
        self.publish(FILE, catalog, MAX_CATALOG, Some(cancel))
            .await?;
        Ok(saved)
    }
}
