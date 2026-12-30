//! Headless review model, immutable inputs and revision-checked persistence.
//! Neither the command-line parser nor a desktop backend is needed here.
pub mod content_zoom;
pub mod document;
pub mod domain;
pub mod git_review;
pub mod hotkeys;
pub mod operations;
pub mod paths;
pub mod store;
pub mod test_run;
