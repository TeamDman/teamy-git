//! Automatic recovery reads a validated witness, never the saved diagnostic
//! alone. Explicit --resume uses the strict path in `StarStore::collect`.
use super::HOST;
use super::RefreshReceipt;
use super::RefreshStatus;
use super::StarProgress;
use super::StarStore;
use super::StarTime;
use super::StarUser;
use super::star_store::MAX_FAILURE;
use std::fs::File;
use std::io;
use std::io::ErrorKind;
use std::io::Read;

pub(super) struct PendingRefresh {
    pub progress: StarProgress,
    pub quota: Option<RefreshReceipt>,
}

impl StarStore {
    pub(super) fn pending(
        &self,
        user: &StarUser,
        baseline: Option<StarTime>,
        limit: u32,
    ) -> eyre::Result<Option<PendingRefresh>> {
        let now = StarTime::now();
        let stage = match self.load_checkpoint(user) {
            Ok(stage) => stage,
            // A disposable checkpoint may be missing or malformed. A real
            // access failure still warrants a diagnostic.
            Err(error)
                if error
                    .downcast_ref::<io::Error>()
                    .is_some_and(|io| io.kind() != ErrorKind::NotFound) =>
            {
                return Err(error);
            }
            Err(_) => return Ok(None),
        };
        let Ok(pages) = stage.validate(user, baseline, limit, now) else {
            return Ok(None);
        };
        let hint = self.last_failure(user)?.filter(|last| {
            last.host == HOST
                && &last.user == user
                && last.started_at >= stage.started_at()
                && last.since.is_none()
                && last.pages == pages
        });
        // A failed comparison or uncertain visibility is not a signal to
        // retry the same invalid evidence on every Ctrl+R. A transport failure
        // (no reply or a server error), cancellation, or missing diagnostic
        // still permits an independent, unconditional recheck of every page.
        if hint.as_ref().is_some_and(|last| {
            last.resumed_pages == pages
                && (last.status == RefreshStatus::VisibilityUnknown
                    || (last.status == RefreshStatus::Failed
                        && last.http_status.is_some_and(|code| code < 500)))
        }) {
            return Ok(None);
        }
        let quota = hint.filter(|last| {
            last.status == RefreshStatus::RateLimited && last.resume_until == Some(stage.deadline())
        });
        let stars = stage.star_count();
        Ok(Some(PendingRefresh {
            progress: StarProgress {
                stars,
                total: Some(stars),
                pages: Some(pages),
                verifying: true,
                ..StarProgress::default()
            },
            quota,
        }))
    }

    fn last_failure(&self, user: &StarUser) -> eyre::Result<Option<RefreshReceipt>> {
        let path = self.directory.join(format!("last-failure-{user}.json"));
        let input = match File::open(path) {
            Err(error) if error.kind() == ErrorKind::NotFound => return Ok(None),
            result => result?,
        };
        let mut bytes = Vec::new();
        input.take(MAX_FAILURE + 1).read_to_end(&mut bytes)?;
        if bytes.len() as u64 > MAX_FAILURE {
            return Ok(None);
        }
        // A failure receipt can optionally save a request by predicting a
        // quota wait. Only the verified checkpoint can authorize a resume.
        Ok(facet_json::from_slice(&bytes).ok())
    }
}
