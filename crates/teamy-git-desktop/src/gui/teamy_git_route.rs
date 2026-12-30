use super::ReviewLabel;
use super::teamy_git_review_section::TeamyGitReviewSection;
use crate::domain::LauncherMode;
use crate::domain::RepoRelativePath;
use crate::domain::SessionId;
use crate::operations::SessionListEntry;
use cloud_terrastodon_ui_shell::portal_route::PortalRoute;
use cloud_terrastodon_ui_shell::shell_omnibar_resolution::ShellOmnibarResolution;
use cloud_terrastodon_ui_shell::shell_theme_id::ShellThemeId;
use cloud_terrastodon_ui_shell::shell_theme_route::ShellThemeRoute;
use cloud_terrastodon_ui_shell::shell_theme_section::ShellThemeSection;

/// Navigation destination stored in Teamy Git's shared desktop shell tabs and history.
#[derive(Clone, Debug, Eq, PartialEq)]
pub(super) enum TeamyGitRoute {
    Home,
    CreateReview(LauncherMode),
    Reviews,
    ReposActivity,
    Workspace,
    Hotkeys,
    Themes,
    Theme {
        theme_id: ShellThemeId,
        section: ShellThemeSection,
    },
    Review {
        session_id: SessionId,
        section: TeamyGitReviewSection,
    },
    ReviewFile {
        session_id: SessionId,
        path: RepoRelativePath,
    },
}

impl PortalRoute for TeamyGitRoute {
    fn home() -> Self {
        Self::Home
    }

    fn fallback_after_delete(&self) -> Self {
        match self {
            Self::Review { .. } | Self::ReviewFile { .. } => Self::Reviews,
            Self::Theme { .. } => Self::Themes,
            Self::Home
            | Self::CreateReview(_)
            | Self::Reviews
            | Self::ReposActivity
            | Self::Workspace
            | Self::Hotkeys
            | Self::Themes => Self::Home,
        }
    }
}

impl ShellThemeRoute for TeamyGitRoute {
    fn themes_inventory_route() -> Self {
        Self::Themes
    }

    fn theme_detail_route(id: ShellThemeId, section: ShellThemeSection) -> Self {
        Self::Theme {
            theme_id: id,
            section,
        }
    }
}

impl TeamyGitRoute {
    #[must_use]
    pub(super) fn review(session_id: SessionId) -> Self {
        Self::Review {
            session_id,
            section: TeamyGitReviewSection::ChangeList,
        }
    }

    #[must_use]
    pub(super) fn review_section(session_id: SessionId, section: TeamyGitReviewSection) -> Self {
        Self::Review {
            session_id,
            section,
        }
    }

    #[must_use]
    pub(super) fn review_file(session_id: SessionId, path: RepoRelativePath) -> Self {
        Self::ReviewFile { session_id, path }
    }

    #[must_use]
    pub(super) fn session_id(&self) -> Option<&SessionId> {
        match self {
            Self::Review { session_id, .. } | Self::ReviewFile { session_id, .. } => {
                Some(session_id)
            }
            Self::Home
            | Self::CreateReview(_)
            | Self::Reviews
            | Self::ReposActivity
            | Self::Workspace
            | Self::Hotkeys
            | Self::Themes
            | Self::Theme { .. } => None,
        }
    }

    #[must_use]
    pub(super) fn cli_address(&self) -> String {
        match self {
            Self::Home => "teamy-git home".to_owned(),
            Self::CreateReview(mode) => {
                let name = match mode {
                    LauncherMode::Commits => "commits",
                    LauncherMode::Folders => "folders",
                    LauncherMode::Jars => "jars",
                    LauncherMode::Github => "github",
                };
                format!("teamy-git create-review --mode {name}")
            }
            Self::Reviews => "teamy-git reviews".to_owned(),
            Self::ReposActivity => "teamy-git repos activity".to_owned(),
            Self::Workspace => "teamy-git workspace".to_owned(),
            Self::Hotkeys => "teamy-git hotkeys".to_owned(),
            Self::Themes => "teamy-git themes".to_owned(),
            Self::Theme { theme_id, section } => {
                if *section == ShellThemeSection::Overview {
                    format!("teamy-git theme show {theme_id}")
                } else {
                    format!(
                        "teamy-git theme show {theme_id} --section {}",
                        section.cli_key()
                    )
                }
            }
            Self::Review {
                session_id,
                section,
            } => {
                if *section == TeamyGitReviewSection::ChangeList {
                    format!("teamy-git review show {session_id}")
                } else {
                    format!(
                        "teamy-git review show {session_id} --section {}",
                        section.cli_key()
                    )
                }
            }
            Self::ReviewFile { session_id, path } => {
                if path.as_str().chars().any(char::is_whitespace) {
                    format!("teamy-git review show {session_id} --file \"{path}\"")
                } else {
                    format!("teamy-git review show {session_id} --file {path}")
                }
            }
        }
    }

    #[must_use]
    pub(super) fn hierarchy(&self) -> Vec<Self> {
        match self {
            Self::Home => vec![Self::Home],
            Self::CreateReview(_)
            | Self::Reviews
            | Self::ReposActivity
            | Self::Workspace
            | Self::Hotkeys
            | Self::Themes => {
                vec![Self::Home, self.clone()]
            }
            Self::Theme { theme_id, section } => {
                let root = Self::Theme {
                    theme_id: theme_id.clone(),
                    section: ShellThemeSection::Overview,
                };
                if *section == ShellThemeSection::Overview {
                    vec![Self::Home, Self::Themes, root]
                } else {
                    vec![Self::Home, Self::Themes, root, self.clone()]
                }
            }
            Self::Review {
                session_id,
                section,
            } => {
                let root = Self::review(session_id.clone());
                if *section == TeamyGitReviewSection::ChangeList {
                    vec![Self::Home, Self::Reviews, root]
                } else {
                    vec![Self::Home, Self::Reviews, root, self.clone()]
                }
            }
            Self::ReviewFile { session_id, .. } => vec![
                Self::Home,
                Self::Reviews,
                Self::review(session_id.clone()),
                self.clone(),
            ],
        }
    }

    #[must_use]
    pub(super) fn parse_omnibar(
        query: &str,
        sessions: &[SessionListEntry],
    ) -> ShellOmnibarResolution<Self> {
        let trimmed = query.trim();
        if trimmed.is_empty() {
            return ShellOmnibarResolution::NoOp;
        }
        let normalized = trimmed.strip_prefix("teamy-git").map_or(trimmed, str::trim);
        if normalized.is_empty() {
            return ShellOmnibarResolution::Navigate(Self::Home);
        }
        let tokens: Vec<&str> = normalized.split_whitespace().collect();
        match tokens
            .first()
            .copied()
            .map(str::to_ascii_lowercase)
            .as_deref()
        {
            Some("home") => return ShellOmnibarResolution::Navigate(Self::Home),
            Some("reviews" | "list") => return ShellOmnibarResolution::Navigate(Self::Reviews),
            Some("activity" | "repos-activity" | "repo-activity") => {
                return ShellOmnibarResolution::Navigate(Self::ReposActivity);
            }
            Some("repos" | "repositories") => {
                if tokens
                    .get(1)
                    .is_some_and(|token| token.eq_ignore_ascii_case("activity"))
                {
                    return ShellOmnibarResolution::Navigate(Self::ReposActivity);
                }
                return ShellOmnibarResolution::Navigate(Self::Workspace);
            }
            Some("workspace") => {
                return ShellOmnibarResolution::Navigate(Self::Workspace);
            }
            Some("hotkeys" | "shortcuts") => {
                return ShellOmnibarResolution::Navigate(Self::Hotkeys);
            }
            Some("themes") => return ShellOmnibarResolution::Navigate(Self::Themes),
            Some("theme") => {
                let rest = if tokens
                    .get(1)
                    .is_some_and(|t| t.eq_ignore_ascii_case("show"))
                {
                    &tokens[2..]
                } else {
                    &tokens[1..]
                };
                if let Some(target) = rest.first() {
                    let section = parse_theme_section_tokens(&rest[1..]).unwrap_or_default();
                    return match target.parse::<ShellThemeId>() {
                        Ok(theme_id) => {
                            ShellOmnibarResolution::Navigate(Self::Theme { theme_id, section })
                        }
                        Err(error) => ShellOmnibarResolution::Error(error.to_string()),
                    };
                }
                return ShellOmnibarResolution::Navigate(Self::Themes);
            }
            Some("create" | "create-review" | "new") => {
                let mode = parse_mode_tokens(&tokens[1..]).unwrap_or(LauncherMode::Commits);
                return ShellOmnibarResolution::Navigate(Self::CreateReview(mode));
            }
            Some("commits") => {
                return ShellOmnibarResolution::Navigate(Self::CreateReview(LauncherMode::Commits));
            }
            Some("folders") => {
                return ShellOmnibarResolution::Navigate(Self::CreateReview(LauncherMode::Folders));
            }
            Some("jars") => {
                return ShellOmnibarResolution::Navigate(Self::CreateReview(LauncherMode::Jars));
            }
            Some("github" | "pr") => {
                return ShellOmnibarResolution::Navigate(Self::CreateReview(LauncherMode::Github));
            }
            Some("review") => {
                let rest = if tokens
                    .get(1)
                    .is_some_and(|t| t.eq_ignore_ascii_case("show"))
                {
                    &tokens[2..]
                } else {
                    &tokens[1..]
                };
                return Self::parse_review_command(normalized, rest, sessions);
            }
            _ => {}
        }

        let lower = normalized.to_ascii_lowercase();
        if let Some(entry) = sessions.iter().find(|entry| {
            let label = ReviewLabel::new(&entry.session_id, &entry.source);
            entry.session_id.as_str().eq_ignore_ascii_case(normalized)
                || label.matches(&lower, &entry.session_id, &entry.source)
        }) {
            return ShellOmnibarResolution::Navigate(Self::review(entry.session_id.clone()));
        }

        ShellOmnibarResolution::Error(format!(
            "No route or saved review matched \"{trimmed}\". Try: home, create-review, reviews, repos activity, workspace, hotkeys, themes, or review show <id>"
        ))
    }

    fn parse_review_command(
        normalized: &str,
        rest: &[&str],
        sessions: &[SessionListEntry],
    ) -> ShellOmnibarResolution<Self> {
        let Some(target) = rest.first() else {
            return ShellOmnibarResolution::Navigate(Self::Reviews);
        };
        let resolved_id = sessions
            .iter()
            .find(|entry| entry.session_id.as_str().eq_ignore_ascii_case(target))
            .map(|entry| entry.session_id.clone())
            .or_else(|| SessionId::parse(target).ok());
        let Some(session_id) = resolved_id else {
            return ShellOmnibarResolution::Error(format!("Unknown review ID: {target}"));
        };
        if let Some(raw_file) = parse_file_arg(normalized) {
            return match RepoRelativePath::parse(raw_file) {
                Ok(path) => ShellOmnibarResolution::Navigate(Self::ReviewFile { session_id, path }),
                Err(error) => ShellOmnibarResolution::Error(error.to_string()),
            };
        }
        let section = parse_section_tokens(&rest[1..]).unwrap_or_default();
        ShellOmnibarResolution::Navigate(Self::Review {
            session_id,
            section,
        })
    }
}

fn parse_mode_tokens(tokens: &[&str]) -> Option<LauncherMode> {
    let mut index = 0;
    while index < tokens.len() {
        let token = tokens[index];
        let candidate = if token == "--mode" {
            index += 1;
            tokens.get(index).copied()
        } else if let Some(value) = token.strip_prefix("--mode=") {
            Some(value)
        } else {
            Some(token)
        };
        if let Some(mode) = candidate.and_then(parse_mode) {
            return Some(mode);
        }
        index += 1;
    }
    None
}

fn parse_mode(raw: &str) -> Option<LauncherMode> {
    match raw.trim().to_ascii_lowercase().as_str() {
        "commits" | "commit" | "git" => Some(LauncherMode::Commits),
        "folders" | "folder" => Some(LauncherMode::Folders),
        "jars" | "jar" => Some(LauncherMode::Jars),
        "github" | "gh" | "pr" => Some(LauncherMode::Github),
        _ => None,
    }
}

fn parse_file_arg(normalized: &str) -> Option<&str> {
    let tail = if let Some((_, after)) = normalized.split_once("--file=") {
        after.trim()
    } else if let Some((_, after)) = normalized.split_once("--file ") {
        after.trim()
    } else {
        return None;
    };
    if tail.is_empty() {
        return None;
    }
    if let Some(quoted) = tail.strip_prefix('"') {
        quoted.split('"').next()
    } else {
        Some(tail.split(" --").next().unwrap_or(tail).trim())
    }
}

fn parse_section_tokens(tokens: &[&str]) -> Option<TeamyGitReviewSection> {
    let mut index = 0;
    while index < tokens.len() {
        let token = tokens[index];
        let candidate = if token == "--section" {
            index += 1;
            tokens.get(index).copied()
        } else if let Some(value) = token.strip_prefix("--section=") {
            Some(value)
        } else {
            Some(token)
        };
        if let Some(section) = candidate.and_then(TeamyGitReviewSection::parse_cli) {
            return Some(section);
        }
        index += 1;
    }
    None
}

fn parse_theme_section_tokens(tokens: &[&str]) -> Option<ShellThemeSection> {
    let mut index = 0;
    while index < tokens.len() {
        let token = tokens[index];
        let candidate = if token == "--section" {
            index += 1;
            tokens.get(index).copied()
        } else if let Some(value) = token.strip_prefix("--section=") {
            Some(value)
        } else {
            Some(token)
        };
        if let Some(section) = candidate.and_then(ShellThemeSection::parse_cli) {
            return Some(section);
        }
        index += 1;
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cli_address_and_omnibar_round_trip_all_primary_routes() {
        let session = SessionId::parse("review-1").unwrap();
        let routes = [
            TeamyGitRoute::Home,
            TeamyGitRoute::CreateReview(LauncherMode::Commits),
            TeamyGitRoute::CreateReview(LauncherMode::Folders),
            TeamyGitRoute::CreateReview(LauncherMode::Jars),
            TeamyGitRoute::CreateReview(LauncherMode::Github),
            TeamyGitRoute::Reviews,
            TeamyGitRoute::ReposActivity,
            TeamyGitRoute::Workspace,
            TeamyGitRoute::Hotkeys,
            TeamyGitRoute::Themes,
            TeamyGitRoute::Theme {
                theme_id: ShellThemeId::teamy_slate(),
                section: ShellThemeSection::Overview,
            },
            TeamyGitRoute::Theme {
                theme_id: ShellThemeId::azure_light(),
                section: ShellThemeSection::Syntax,
            },
            TeamyGitRoute::review(session.clone()),
            TeamyGitRoute::Review {
                session_id: session.clone(),
                section: TeamyGitReviewSection::Reader,
            },
            TeamyGitRoute::Review {
                session_id: session.clone(),
                section: TeamyGitReviewSection::ChangeTree,
            },
            TeamyGitRoute::Review {
                session_id: session.clone(),
                section: TeamyGitReviewSection::Overview,
            },
            TeamyGitRoute::Review {
                session_id: session.clone(),
                section: TeamyGitReviewSection::Drafts,
            },
            TeamyGitRoute::ReviewFile {
                session_id: session.clone(),
                path: RepoRelativePath::parse("src/main.rs").unwrap(),
            },
            TeamyGitRoute::ReviewFile {
                session_id: session,
                path: RepoRelativePath::parse("docs/with spaces/guide.md").unwrap(),
            },
        ];
        for route in routes {
            let address = route.cli_address();
            assert_eq!(
                TeamyGitRoute::parse_omnibar(&address, &[]),
                ShellOmnibarResolution::Navigate(route)
            );
        }
        assert!(matches!(
            TeamyGitRoute::parse_omnibar("does-not-exist", &[]),
            ShellOmnibarResolution::Error(_)
        ));
    }

    #[test]
    fn route_hierarchy_anchors_at_home() {
        let session = SessionId::parse("review-1").unwrap();
        assert_eq!(TeamyGitRoute::Home.hierarchy(), [TeamyGitRoute::Home]);
        assert_eq!(
            TeamyGitRoute::Reviews.hierarchy(),
            [TeamyGitRoute::Home, TeamyGitRoute::Reviews]
        );
        assert_eq!(
            TeamyGitRoute::Review {
                session_id: session.clone(),
                section: TeamyGitReviewSection::Checks,
            }
            .hierarchy(),
            [
                TeamyGitRoute::Home,
                TeamyGitRoute::Reviews,
                TeamyGitRoute::review(session.clone()),
                TeamyGitRoute::Review {
                    session_id: session.clone(),
                    section: TeamyGitReviewSection::Checks,
                },
            ]
        );
        let file_path = RepoRelativePath::parse("crates/app/src/lib.rs").unwrap();
        assert_eq!(
            TeamyGitRoute::review_file(session.clone(), file_path.clone()).hierarchy(),
            [
                TeamyGitRoute::Home,
                TeamyGitRoute::Reviews,
                TeamyGitRoute::review(session.clone()),
                TeamyGitRoute::review_file(session, file_path),
            ]
        );
    }
}
