use super::RepoRelativePath;
use facet::Facet;

#[derive(Clone, Debug, Facet, PartialEq, Eq)]
#[facet(rename_all = "kebab-case")]
#[repr(u8)]
pub enum TabAction {
    Next,
    Previous,
    Close(Option<RepoRelativePath>),
    CloseOthers(Option<RepoRelativePath>),
    CloseAll,
    Keep(Option<RepoRelativePath>),
    Preview(RepoRelativePath),
}

impl TabAction {
    /// # Errors
    /// Rejects unknown actions and paths for actions without a target.
    pub fn parse(action: &str, path: Option<String>) -> eyre::Result<Self> {
        let path = path.map(RepoRelativePath::parse).transpose()?;
        Ok(match action {
            "preview" => {
                Self::Preview(path.ok_or_else(|| eyre::eyre!("--action preview requires --path"))?)
            }
            "keep" => Self::Keep(path),
            "close" => Self::Close(path),
            "close-others" => Self::CloseOthers(path),
            "next" | "previous" | "close-all" if path.is_some() => {
                eyre::bail!("--path only applies to preview, keep, close or close-others");
            }
            "next" => Self::Next,
            "previous" => Self::Previous,
            "close-all" => Self::CloseAll,
            _ => {
                eyre::bail!(
                    "choose next, previous, preview, keep, close, close-others or close-all"
                );
            }
        })
    }
}
