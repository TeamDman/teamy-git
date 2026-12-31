//! GitHub's Link relation selects the next page. Validate the entire
//! endpoint and query before constructing a fresh, canonical request.
use super::PAGE_SIZE;
use eyre::Context;
use eyre::ensure;
use eyre::eyre;
use reqwest::Url;
use reqwest::header::HeaderMap;
use reqwest::header::LINK;
use std::collections::BTreeMap;

/// GitHub may advertise a canonical numeric alias even when the request
/// targets a login. Bind that alias for this scan. Never request a URL from
/// the header directly, even if its path and origin passed validation.
#[derive(Debug, Default)]
pub(super) struct Pagination {
    pub(super) user_id: Option<u64>,
    pub(super) last_page: Option<u32>,
}

impl Pagination {
    fn validate(&mut self, url: &Url, endpoint: &Url) -> eyre::Result<u32> {
        ensure!(
            url.origin() == endpoint.origin()
                && url.username().is_empty()
                && url.password().is_none()
                && url.fragment().is_none(),
            "Unsafe GitHub pagination endpoint"
        );
        if !url.path().eq_ignore_ascii_case(endpoint.path()) {
            let id = url
                .path()
                .strip_prefix("/user/")
                .and_then(|path| path.strip_suffix("/starred"))
                .filter(|id| !id.starts_with('0') && id.bytes().all(|c| c.is_ascii_digit()))
                .and_then(|id| id.parse::<u64>().ok())
                .ok_or_else(|| eyre!("Unsafe GitHub pagination path"))?;
            ensure!(
                *self.user_id.get_or_insert(id) == id,
                "GitHub pagination account changed"
            );
        }
        let mut params = BTreeMap::new();
        for (key, value) in url.query_pairs() {
            ensure!(
                params.insert(key, value).is_none(),
                "Repeated pagination parameter"
            );
        }
        let page = params
            .remove("page")
            .and_then(|s| s.parse::<u32>().ok())
            .filter(|p| *p > 0)
            .ok_or_else(|| eyre!("Invalid pagination page number"))?;
        ensure!(
            params.len() == 3
                && params
                    .get("per_page")
                    .is_some_and(|n| n.as_ref() == PAGE_SIZE.to_string())
                && params.get("direction").is_some_and(|v| v == "desc")
                && params.get("sort").is_some_and(|v| v == "created"),
            "GitHub changed the star pagination parameters"
        );
        Ok(page)
    }

    pub(super) fn has_next(
        &mut self,
        headers: &HeaderMap,
        endpoint: &Url,
        page: u32,
    ) -> eyre::Result<bool> {
        let mut next = false;
        let mut last = None;
        for header in headers.get_all(LINK) {
            let value = header.to_str().wrap_err("Invalid GitHub Link header")?;
            for link in value.split(',') {
                let (address, attributes) = link
                    .trim()
                    .strip_prefix('<')
                    .and_then(|s| s.split_once('>'))
                    .ok_or_else(|| eyre!("Malformed GitHub pagination link"))?;
                let url = Url::parse(address).wrap_err("Invalid GitHub pagination URL")?;
                let number = self.validate(&url, endpoint)?;
                match relation(attributes)? {
                    "\"next\"" | "next" => {
                        ensure!(
                            !next && number == page + 1,
                            "Nonconsecutive or repeated next page"
                        );
                        next = true;
                    }
                    "\"last\"" | "last" => {
                        ensure!(
                            last.replace(number).is_none() && number >= page,
                            "Invalid last page"
                        );
                    }
                    "\"prev\"" | "prev" => {
                        ensure!(number == page.saturating_sub(1), "Invalid previous page");
                    }
                    "\"first\"" | "first" => ensure!(number == 1, "Invalid first page"),
                    _ => {
                        eyre::bail!("Unknown GitHub pagination relation");
                    }
                }
            }
        }
        ensure!(
            last.is_none_or(|n| (n > page) == next),
            "Incomplete GitHub pagination links"
        );
        if let Some(number) = last {
            self.last_page = Some(number);
        } else if !next {
            self.last_page = Some(page);
        }
        Ok(next)
    }
}

fn relation(attributes: &str) -> eyre::Result<&str> {
    let attributes = attributes
        .trim()
        .strip_prefix(';')
        .ok_or_else(|| eyre!("Missing GitHub pagination relation"))?;
    let mut rel = None;
    for attribute in attributes.split(';') {
        let (key, value) = attribute
            .trim()
            .split_once('=')
            .ok_or_else(|| eyre!("Invalid GitHub pagination attribute"))?;
        ensure!(
            !key.trim().eq_ignore_ascii_case("anchor"),
            "Unexpected pagination anchor"
        );
        if key.trim().eq_ignore_ascii_case("rel") {
            ensure!(
                rel.replace(value.trim()).is_none(),
                "Repeated pagination relation"
            );
        }
    }
    rel.ok_or_else(|| eyre!("Missing GitHub pagination relation"))
}
