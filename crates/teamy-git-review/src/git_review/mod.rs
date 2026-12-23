mod change_content;
mod rust_formatting;
mod file_hunk_summary;
mod pinned_listing;
pub(crate) use change_content::ChangeContent;
mod blob_pair;
pub(crate) use blob_pair::BlobPair;
mod git_review_error;
mod git_review_reader;
mod loaded_blob_content;
// Keep the original Git CLI parser as a test oracle for the in-process reader.
#[cfg(test)]
mod unified_diff_parser;

pub use file_hunk_summary::FileHunkSummary;
pub use git_review_error::GitReviewError;
pub use git_review_reader::GitReviewReader;
pub use loaded_blob_content::LoadedBlobContent;
