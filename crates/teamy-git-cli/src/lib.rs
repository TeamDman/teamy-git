//! Command-line interface, independent of native graphics and executable metadata.

mod cli_host;
pub use cli_host::CliHost;
pub mod cli;
pub mod operations;

use teamy_git_review::domain;
use teamy_git_review::paths;
use teamy_git_review::store;
use teamy_git_window::window_ipc;
