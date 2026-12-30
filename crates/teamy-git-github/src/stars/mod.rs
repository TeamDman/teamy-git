//! Anonymous, timestamped public stars. Only a refresh performs HTTP.
//! Readers open a single committed snapshot. A refresh never reads a prior
//! response artifact, even when the durable catalog already has this account.

mod artifact;
mod catalog;
mod pagination;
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
