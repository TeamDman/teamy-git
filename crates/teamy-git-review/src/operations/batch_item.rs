use super::FilesListOperation;
use super::ReviewBatchEntry;
use super::ReviewOpenReport;
use super::prepared_review::PreparedReview;
use crate::domain::SessionId;
use crate::domain::StateProvenance;
use crate::domain::ViewId;
use crate::store::SessionStore;
use crate::store::StoredSession;
use gix::hash::Kind as HashKind;
use gix::objs::Kind;
use gix::objs::compute_hash;

/// Repeating an unchanged batch should reopen the marked-up reviews.
/// Give each pair a stable name scoped to its input locations and pins.
/// Always verify the full saved identity before treating it as a match.
#[derive(Debug)]
pub(super) enum BatchItem {
    Existing(ReviewOpenReport),
    New(PreparedReview),
}

impl BatchItem {
    pub fn prefix(key: &str) -> String {
        let label = key
            .strip_suffix("/src")
            .unwrap_or(key)
            .chars()
            .take(16)
            .map(|c| if c.is_ascii_alphanumeric() { c } else { '-' })
            .collect::<String>();
        format!("batch-{label}-")
    }
    pub fn id(key: &str, identity: &str) -> eyre::Result<SessionId> {
        let digest = compute_hash(HashKind::Sha1, Kind::Blob, identity.as_bytes())?;
        SessionId::parse(format!("{}{digest}", Self::prefix(key)))
    }

    pub(super) fn stage(
        store: &SessionStore,
        key: &str,
        mut staged: PreparedReview,
    ) -> eyre::Result<Self> {
        let identity = staged.identity()?;
        let request = &mut staged.request;
        let id = Self::id(key, &identity)?;
        if !store.session_file_path(&id).try_exists()? {
            request.session_id = Some(id);
            return Ok(Self::New(staged));
        }
        let saved = store.load_session(&id)?;
        eyre::ensure!(
            staged.source.matches(&saved.source)
                && saved.comparison.base == request.base
                && saved.comparison.merge_base == request.base
                && saved.comparison.head == request.head,
            "The saved review {id} has different inputs. It will not be overwritten."
        );
        Self::reopen(store, saved)
    }

    pub fn reopen(store: &SessionStore, saved: StoredSession) -> eyre::Result<Self> {
        let view = store.load_view(&saved.session_id, &ViewId::default_view())?;
        let (_, changes) = FilesListOperation::changes(&saved)?;
        if let Some(jars) = &saved.source.jars {
            eyre::ensure!(
                jars.counts.total() == changes.len(),
                "JAR inventory and pinned paths disagree for {}",
                saved.session_id
            );
        }
        Ok(Self::Existing(ReviewOpenReport {
            session_id: saved.session_id,
            session_revision: saved.revision,
            provenance: StateProvenance::Saved,
            view_id: view.view_id,
            view_revision: view.revision,
            source: saved.source,
            comparison: saved.comparison,
            file_count: changes.len(),
        }))
    }

    pub(super) fn finish(
        self,
        store: &SessionStore,
        pair: String,
    ) -> eyre::Result<ReviewBatchEntry> {
        let (review, reused) = match self {
            Self::Existing(review) => (review, true),
            Self::New(staged) => (staged.publish(store)?, false),
        };
        Ok(ReviewBatchEntry {
            pair,
            reused,
            review,
        })
    }
}
