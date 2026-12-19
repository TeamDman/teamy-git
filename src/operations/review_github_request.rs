use crate::domain::SessionId;
use crate::domain::ViewId;
use teamy_git_github::PullRequestLink;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReviewGithubRequest {
    pub link: PullRequestLink,
    pub session_id: Option<SessionId>,
    pub view_id: Option<ViewId>,
}
