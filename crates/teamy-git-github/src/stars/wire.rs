//! Keep a narrow projection of GitHub's timestamped wire response. The
//! repository's own `created_at`, `updated_at` and `pushed_at` describe the repository.
use super::StarRecord;
use super::StarTime;
use eyre::ensure;
use facet::Facet;

#[derive(Debug, PartialEq, Eq, Facet)]
pub(super) struct Starred {
    pub starred_at: StarTime,
    repo: Repository,
}

#[derive(Debug, PartialEq, Eq, Facet)]
struct Repository {
    id: u64,
    full_name: String,
    html_url: String,
    #[facet(default)]
    private: bool,
    #[facet(default)]
    description: Option<String>,
    #[facet(default)]
    language: Option<String>,
    #[facet(default)]
    topics: Option<Vec<String>>,
}

impl Starred {
    pub fn into_record(self, observed_at: StarTime) -> eyre::Result<StarRecord> {
        let repo = self.repo;
        ensure!(!repo.private, "Expected only public repositories");
        let row = StarRecord {
            id: repo.id,
            full_name: repo.full_name,
            url: repo.html_url,
            description: repo.description,
            language: repo.language,
            topics: repo.topics.unwrap_or_default(),
            starred_at: self.starred_at,
            observed_at,
        };
        row.validate()?;
        Ok(row)
    }
}
