use super::FilesListOperation;
use super::ReviewBatchEntry;
use super::ReviewOpenReport;
use super::prepared_folder_review::PreparedFolderReview;
use crate::domain::SessionId;
use crate::domain::StateProvenance;
use crate::domain::ViewId;
use crate::store::SessionStore;
use gix::hash::Kind as HashKind;
use gix::objs::Kind;
use gix::objs::compute_hash;
use std::fmt::Write;

/// Repeating an unchanged batch should reopen the marked-up reviews.
/// Give each pair a stable name scoped to its input locations and pins.
/// Always verify the full saved identity before treating it as a match.
#[derive(Debug)]
pub(super) enum BatchItem {
    Existing(ReviewOpenReport),
    New(PreparedFolderReview),
}

impl BatchItem {
    pub(super) fn stage(
        store: &SessionStore,
        key: &str,
        mut staged: PreparedFolderReview,
    ) -> eyre::Result<Self> {
        let request = &mut staged.request;
        let mut identity = format!(
            "{}\0{}\0{}\0{}",
            staged.pair.base, staged.pair.head, request.base, request.head
        );
        // The private trees only include changed paths. A different tag or
        // different subtree can produce exactly the same snapshot commits.
        // Keep plain folder batch IDs compatible with earlier versions.
        if let Some(pin) = &staged.pair.base_git {
            let prefix = pin.prefix.as_ref().map_or("", |p| p.as_str());
            write!(identity, "\0{}\0{}\0{}", pin.revision, pin.commit, prefix)?;
        }
        let digest = compute_hash(HashKind::Sha1, Kind::Blob, identity.as_bytes())?;
        let label = key
            .strip_suffix("/src")
            .unwrap_or(key)
            .chars()
            .take(16)
            .map(|c| if c.is_ascii_alphanumeric() { c } else { '-' })
            .collect::<String>();
        let id = SessionId::parse(format!("batch-{label}-{digest}"))?;
        if !store.session_file_path(&id).try_exists()? {
            request.session_id = Some(id);
            return Ok(Self::New(staged));
        }
        let saved = store.load_session(&id)?;
        eyre::ensure!(
            saved.source.folders.as_ref() == Some(&staged.pair)
                && saved.comparison.base == request.base
                && saved.comparison.merge_base == request.base
                && saved.comparison.head == request.head,
            "The saved review {id} has different inputs. It will not be overwritten."
        );
        let view = store.load_view(&id, &ViewId::default_view())?;
        let (_, changes) = FilesListOperation::changes(&saved)?;
        Ok(Self::Existing(ReviewOpenReport {
            session_id: id,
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
