//! Anonymous, timestamped public stars. Only a refresh performs HTTP.
//! Readers open a single committed snapshot. A refresh never reads a prior
//! response artifact, even when the durable catalog already has this account.

mod artifact;
mod catalog;
mod hub_user;
mod interactive;
mod pagination;
mod pending_refresh;
mod progress;
mod quota_wait;
mod refresh_receipt;
mod refresh_status;
mod scan;
mod staged_scan;
mod star_list;
mod star_query;
mod star_record;
mod star_store;
mod star_time;
mod star_user;
#[cfg(test)]
mod tests;
mod transport;
mod wire;

pub use hub_user::HubUser;
pub use hub_user::HubUserSource;
pub use interactive::RefreshMode;
pub use progress::StarEvent;
pub use progress::StarProgress;
pub use quota_wait::QuotaWait;
pub use refresh_receipt::RefreshReceipt;
pub use refresh_status::RefreshStatus;
pub use star_list::StarList;
pub use star_query::StarQuery;
pub use star_record::StarRecord;
pub use star_store::StarStore;
pub use star_time::StarTime;
pub use star_user::StarUser;

const HOST: &str = "api.github.com";
const PAGE_SIZE: usize = 100;
const MAX_PAGES: u32 = 100;
const MEDIA_TYPE: &str = "application/vnd.github.star+json";
