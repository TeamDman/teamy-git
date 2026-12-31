//! A default public login is a preference independent of the star catalog.
//! Changing it neither creates star data nor changes a refresh checkpoint.
use super::StarQuery;
use super::StarStore;
use super::StarUser;
use super::star_store::json_location;
use eyre::Context;
use eyre::ensure;
use eyre::eyre;
use facet::Facet;
use std::fs;
use std::fs::File;
use std::fs::OpenOptions;
use std::io::ErrorKind;
use std::io::Read;

const FILE: &str = "user.json";
const MAX_USER: u64 = 4096;
const VERSION: u32 = 1;

#[derive(Debug, Facet)]
#[facet(deny_unknown_fields)]
struct Preference {
    version: u32,
    user: StarUser,
}

#[derive(Debug, Clone, PartialEq, Eq, Facet)]
pub struct HubUser {
    pub user: Option<StarUser>,
    pub source: HubUserSource,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Facet)]
#[repr(u8)]
#[facet(rename_all = "kebab-case")]
pub enum HubUserSource {
    Configured,
    LastRefresh,
    Unset,
}

impl HubUserSource {
    #[must_use]
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Configured => "configured",
            Self::LastRefresh => "last-refresh",
            Self::Unset => "unset",
        }
    }
}

impl StarStore {
    fn preference(&self) -> eyre::Result<Option<StarUser>> {
        let file = match File::open(self.hub.join(FILE)) {
            Err(err) if err.kind() == ErrorKind::NotFound => return Ok(None),
            result => result.wrap_err("Could not read the default GitHub login")?,
        };
        let mut data = Vec::new();
        file.take(MAX_USER + 1).read_to_end(&mut data)?;
        ensure!(
            data.len() as u64 <= MAX_USER,
            "GitHub login preference is too large"
        );
        let saved: Preference = facet_json::from_slice(&data).map_err(|err| {
            eyre!(
                "Invalid GitHub login preference{}. Run teamy-git hub user set USERNAME",
                json_location(&err)
            )
        })?;
        ensure!(
            saved.version == VERSION,
            "Unsupported GitHub login preference version"
        );
        Ok(Some(StarUser::parse(saved.user.as_str())?))
    }

    /// # Errors
    /// Validates the login, serializes writers and atomically replaces only
    /// the preference. A concurrent refresh continues with its original login.
    pub async fn set_user(&self, user: StarUser) -> eyre::Result<HubUser> {
        let user = StarUser::parse(user.as_str())?;
        fs::create_dir_all(&self.hub)?;
        let lease = OpenOptions::new()
            .create(true)
            .truncate(false)
            .read(true)
            .write(true)
            .open(self.hub.join("user.lock"))?;
        lease
            .try_lock()
            .wrap_err("Another process is changing the default GitHub login")?;
        let data = Preference {
            version: VERSION,
            user: user.clone(),
        };
        Self::publish_at(&self.hub, FILE, &data, MAX_USER, None)
            .await
            .wrap_err("Could not save the default GitHub login")?;
        Ok(HubUser {
            user: Some(user),
            source: HubUserSource::Configured,
        })
    }

    /// # Errors
    /// Returns invalid local state rather than silently switching accounts.
    pub fn show_user(&self) -> eyre::Result<HubUser> {
        if let Some(user) = self.preference()? {
            return Ok(HubUser {
                user: Some(user),
                source: HubUserSource::Configured,
            });
        }
        let user = self.load()?.default_user();
        let source = if user.is_some() {
            HubUserSource::LastRefresh
        } else {
            HubUserSource::Unset
        };
        Ok(HubUser { user, source })
    }

    pub(super) fn preferred(&self, query: &StarQuery) -> eyre::Result<StarQuery> {
        let mut out = query.clone();
        if out.user.is_none() {
            out.user = self.preference()?;
        }
        Ok(out)
    }

    /// Pin a long-lived session to one login, even if the preference changes.
    /// # Errors
    /// Rejects a missing, unreadable or malformed login.
    pub fn bind(&self, query: &StarQuery) -> eyre::Result<StarQuery> {
        let mut selected = self.preferred(query)?;
        if selected.user.is_none() {
            selected.user = Some(self.load()?.select(&selected)?);
        }
        Ok(selected)
    }
}
