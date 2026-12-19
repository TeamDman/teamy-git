mod app_home;
mod cache;

pub use app_home::*;
pub use cache::*;

// TODO(template): replace these environment variable names and directory names in generated repositories.
pub const APP_HOME_ENV_VAR: &str = "TEAMY_GIT_HOME"; // TODO: REPLACE ME
pub const APP_HOME_DIR_NAME: &str = "teamy-git"; // TODO: REPLACE ME

pub const APP_CACHE_ENV_VAR: &str = "TEAMY_GIT_CACHE"; // TODO: REPLACE ME
pub const APP_CACHE_DIR_NAME: &str = "teamy-git"; // TODO: REPLACE ME
