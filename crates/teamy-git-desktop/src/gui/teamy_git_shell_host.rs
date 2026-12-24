use super::LauncherAction;
use super::ReviewGuiApp;
use super::ReviewIcon;
use super::ReviewLabel;
use super::teamy_git_changed_file_row::TeamyGitChangedFileRow;
use super::teamy_git_review_section::TeamyGitReviewSection;
use super::teamy_git_route::TeamyGitRoute;
use crate::domain::ExplorerAction;
use crate::domain::ExplorerLayout;
use crate::domain::RepoRelativePath;
use crate::domain::SessionId;
use crate::window_ipc::CompareAction;
use crate::window_ipc::LauncherOptions;
use cloud_terrastodon_ui_shell::cross_window_tab_drag::CrossWindowTabDrag;
use cloud_terrastodon_ui_shell::portal_pane_id::PortalPaneId;
use cloud_terrastodon_ui_shell::portal_shell_host::PortalShellHost;
use cloud_terrastodon_ui_shell::portal_tab_id::PortalTabId;
use cloud_terrastodon_ui_shell::portal_tabs::PortalTabs;
use cloud_terrastodon_ui_shell::portal_window_id::PortalWindowId;
use cloud_terrastodon_ui_shell::shell_icon::ShellIcon;
use cloud_terrastodon_ui_shell::shell_nav_item::ShellNavItem;
use cloud_terrastodon_ui_shell::shell_navigation_tile::navigation_tile;
use cloud_terrastodon_ui_shell::shell_omnibar_resolution::ShellOmnibarResolution;
use cloud_terrastodon_ui_shell::shell_resource_header::ShellResourceHeader;
use cloud_terrastodon_ui_shell::shell_tab_open::ShellTabOpen;
use cloud_terrastodon_ui_shell::shell_theme_resource::ShellThemeResource;
use cloud_terrastodon_ui_shell::shell_theme_section::ShellThemeSection;
use cloud_terrastodon_ui_shell::shell_theme_store::ShellThemeStore;
use cloud_terrastodon_ui_shell::shell_theme_views::show_theme_resource_nav;
use cloud_terrastodon_ui_shell::shell_theme_views::show_theme_resource_view;
use cloud_terrastodon_ui_shell::shell_theme_views::show_themes_inventory_view;
use cloud_terrastodon_ui_shell::shell_theme_views::theme_resource_header;
use eframe::egui::Color32;
use eframe::egui::Frame;
use eframe::egui::Key;
use eframe::egui::Margin;
use eframe::egui::Modifiers;
use eframe::egui::Painter;
use eframe::egui::Rect;
use eframe::egui::Stroke;
use eframe::egui::Ui;
use eframe::egui::vec2;
use std::borrow::Cow;

fn paint_home(painter: &Painter, rect: Rect, color: Color32) {
    ReviewIcon::Branch.paint(painter, rect, color);
}

fn paint_create(painter: &Painter, rect: Rect, color: Color32) {
    ReviewIcon::Pull.paint(painter, rect, color);
}

fn paint_reviews(painter: &Painter, rect: Rect, color: Color32) {
    ReviewIcon::History.paint(painter, rect, color);
}

fn paint_workspace(painter: &Painter, rect: Rect, color: Color32) {
    ReviewIcon::Folder.paint(painter, rect, color);
}

fn paint_review_tab(painter: &Painter, rect: Rect, color: Color32) {
    ReviewIcon::Branch.paint(painter, rect, color);
}

fn paint_overview(painter: &Painter, rect: Rect, color: Color32) {
    ReviewIcon::History.paint(painter, rect, color);
}

fn paint_change_list(painter: &Painter, rect: Rect, color: Color32) {
    let scale = rect.width() / 24.0;
    let stroke = Stroke::new(scale * 1.9, color);
    for y in [6.0, 12.0, 18.0] {
        let dot = rect.min + vec2(4.5, y) * scale;
        painter.circle_filled(dot, scale * 1.3, color);
        painter.line_segment(
            [
                rect.min + vec2(9.0, y) * scale,
                rect.min + vec2(20.5, y) * scale,
            ],
            stroke,
        );
    }
}

fn paint_change_tree(painter: &Painter, rect: Rect, color: Color32) {
    ReviewIcon::Folder.paint(painter, rect, color);
}

fn paint_drafts(painter: &Painter, rect: Rect, color: Color32) {
    ReviewIcon::File.paint(painter, rect, color);
}

fn paint_checks(painter: &Painter, rect: Rect, color: Color32) {
    ReviewIcon::Check.paint(painter, rect, color);
}

fn section_icon(section: TeamyGitReviewSection) -> ShellIcon {
    match section {
        TeamyGitReviewSection::Overview => ShellIcon::from_vector(paint_overview),
        TeamyGitReviewSection::ChangeList => ShellIcon::from_vector(paint_change_list),
        TeamyGitReviewSection::ChangeTree => ShellIcon::from_vector(paint_change_tree),
        TeamyGitReviewSection::Drafts => ShellIcon::from_vector(paint_drafts),
        TeamyGitReviewSection::Checks => ShellIcon::from_vector(paint_checks),
    }
}

impl ReviewGuiApp {
    fn review_label_for(&self, session_id: &SessionId) -> Option<String> {
        if let Some(active) = &self.active
            && active.state.session.session_id == *session_id
        {
            return Some(ReviewLabel::new(session_id, &active.state.session.source).title);
        }
        if let Some(other) = self.open_reviews.get(session_id) {
            return Some(ReviewLabel::new(session_id, &other.state.session.source).title);
        }
        self.launcher
            .form
            .sessions
            .iter()
            .find(|entry| entry.session_id == *session_id)
            .map(|entry| ReviewLabel::new(&entry.session_id, &entry.source).title)
    }

    fn review_file_metadata_for(
        &self,
        session_id: &SessionId,
        path: &RepoRelativePath,
    ) -> Vec<String> {
        let attached = self
            .active
            .as_ref()
            .filter(|a| a.state.session.session_id == *session_id)
            .or_else(|| self.open_reviews.get(session_id));
        let mut items = Vec::new();
        if let Some(review) = attached {
            if let Some(file) = review.state.files.iter().find(|file| file.path == *path) {
                items.push(TeamyGitChangedFileRow::change_label(file.change_kind).to_owned());
                items.push(format!(
                    "+{} −{}",
                    file.added_line_count, file.deleted_line_count
                ));
                items.push(TeamyGitChangedFileRow::review_state_label(file.status).to_owned());
            }
            let progress = review.state.review_progress();
            items.push(format!(
                "{}/{} reviewed",
                progress.reviewed_count, progress.file_count
            ));
        }
        items.push("Read-only".to_owned());
        items
    }

    fn review_metadata_for(&self, session_id: &SessionId) -> Vec<String> {
        let attached = self
            .active
            .as_ref()
            .filter(|a| a.state.session.session_id == *session_id)
            .or_else(|| self.open_reviews.get(session_id));
        if let Some(review) = attached {
            let cmp = &review.state.session.comparison;
            let progress = review.state.review_progress();
            let mut items = vec![
                format!("{:.8}..{:.8}", cmp.merge_base.as_str(), cmp.head.as_str()),
                format!(
                    "{}/{} reviewed",
                    progress.reviewed_count, progress.file_count
                ),
            ];
            let drafts = review.state.session.drafts.len();
            if drafts > 0 {
                items.push(format!("{drafts} drafts"));
            }
            items.push("Read-only".to_owned());
            return items;
        }
        if let Some(entry) = self
            .launcher
            .form
            .sessions
            .iter()
            .find(|entry| entry.session_id == *session_id)
        {
            return vec![
                format!(
                    "{:.8}..{:.8}",
                    entry.comparison.merge_base.as_str(),
                    entry.comparison.head.as_str()
                ),
                format!("{} reviewed", entry.reviewed_count),
                "Read-only".to_owned(),
            ];
        }
        vec!["Read-only".to_owned()]
    }

    fn preferred_changes_section(&self, session_id: &SessionId) -> TeamyGitReviewSection {
        let attached = self
            .active
            .as_ref()
            .filter(|a| a.state.session.session_id == *session_id)
            .or_else(|| self.open_reviews.get(session_id));
        attached.map_or(TeamyGitReviewSection::ChangeList, |review| {
            TeamyGitReviewSection::for_layout(review.state.view.explorer_layout)
        })
    }

    fn apply_review_section(&mut self, session_id: &SessionId, section: TeamyGitReviewSection) {
        let target = if self
            .active
            .as_ref()
            .is_some_and(|active| active.state.session.session_id == *session_id)
        {
            self.active.as_mut()
        } else {
            self.open_reviews.get_mut(session_id)
        };
        let Some(review) = target else {
            return;
        };
        if let Some(layout) = section.explorer_layout()
            && !review.state.editor.dirty
            && review.state.view.explorer_layout != layout
            && let Err(error) = review.state.configure_explorer(
                ExplorerAction::Layout(layout),
                review.state.view.view_revision,
            )
        {
            self.notice = Some(error.to_string());
        }
    }
}

impl PortalShellHost<TeamyGitRoute> for ReviewGuiApp {
    fn tabs(&self) -> &PortalTabs<TeamyGitRoute> {
        &self.tabs
    }

    fn tabs_mut(&mut self) -> &mut PortalTabs<TeamyGitRoute> {
        &mut self.tabs
    }

    fn cross_window_drag(&self) -> Option<&CrossWindowTabDrag> {
        self.cross_window_drag.as_ref()
    }

    fn cross_window_drag_mut(&mut self) -> &mut Option<CrossWindowTabDrag> {
        &mut self.cross_window_drag
    }

    #[expect(
        clippy::unnecessary_literal_bound,
        reason = "PortalShellHost trait method signature returns &str"
    )]
    fn app_title(&self) -> &str {
        "Teamy Git"
    }

    fn route_title<'a>(
        &'a self,
        _tab: Option<PortalTabId>,
        route: &'a TeamyGitRoute,
    ) -> Cow<'a, str> {
        match route {
            TeamyGitRoute::Home => Cow::Borrowed("Home"),
            TeamyGitRoute::CreateReview(_) => Cow::Borrowed("Create Review"),
            TeamyGitRoute::Reviews => Cow::Borrowed("Reviews"),
            TeamyGitRoute::Workspace => Cow::Borrowed("Workspace"),
            TeamyGitRoute::Themes => Cow::Borrowed("Themes"),
            TeamyGitRoute::Theme { theme_id, .. } => {
                let store = ShellThemeStore::cached(&self.ctx);
                if let Some(theme) = store.get(theme_id) {
                    Cow::Owned(theme.name.clone())
                } else {
                    Cow::Borrowed(theme_id.as_str())
                }
            }
            TeamyGitRoute::Review { session_id, .. } => {
                if let Some(title) = self.review_label_for(session_id) {
                    Cow::Owned(title)
                } else {
                    Cow::Borrowed(session_id.as_str())
                }
            }
            TeamyGitRoute::ReviewFile { path, .. } => Cow::Borrowed(path.file_name()),
        }
    }

    fn route_breadcrumb_title<'a>(
        &'a self,
        tab: Option<PortalTabId>,
        route: &'a TeamyGitRoute,
    ) -> Cow<'a, str> {
        match route {
            TeamyGitRoute::Review { section, .. }
                if *section != TeamyGitReviewSection::ChangeList =>
            {
                Cow::Borrowed(section.label())
            }
            TeamyGitRoute::Theme { section, .. } if *section != ShellThemeSection::Overview => {
                Cow::Borrowed(section.label())
            }
            other => self.route_title(tab, other),
        }
    }

    fn route_icon(&self, _tab: Option<PortalTabId>, route: &TeamyGitRoute) -> ShellIcon {
        match route {
            TeamyGitRoute::Home => ShellIcon::from_vector(paint_home),
            TeamyGitRoute::CreateReview(_) => ShellIcon::from_vector(paint_create),
            TeamyGitRoute::Reviews => ShellIcon::from_vector(paint_reviews),
            TeamyGitRoute::Workspace => ShellIcon::from_vector(paint_workspace),
            TeamyGitRoute::Themes | TeamyGitRoute::Theme { .. } => ShellIcon::Glyph("◆"),
            TeamyGitRoute::Review { section, .. } => {
                if *section == TeamyGitReviewSection::ChangeList {
                    ShellIcon::from_vector(paint_review_tab)
                } else {
                    section_icon(*section)
                }
            }
            TeamyGitRoute::ReviewFile { .. } => ShellIcon::from_vector(paint_drafts),
        }
    }

    fn route_hierarchy(&self, route: &TeamyGitRoute) -> Vec<TeamyGitRoute> {
        route.hierarchy()
    }

    fn history_route(&self) -> Option<TeamyGitRoute> {
        Some(TeamyGitRoute::Reviews)
    }

    fn themes_route(&self) -> Option<TeamyGitRoute> {
        Some(TeamyGitRoute::Themes)
    }

    fn resource_header(
        &self,
        _tab: PortalTabId,
        route: &TeamyGitRoute,
    ) -> Option<ShellResourceHeader<TeamyGitRoute>> {
        match route {
            TeamyGitRoute::Review { session_id, .. } => {
                let title = self
                    .review_label_for(session_id)
                    .unwrap_or_else(|| session_id.as_str().to_owned());
                Some(
                    ShellResourceHeader::new(
                        ShellIcon::from_vector(paint_review_tab),
                        title,
                        "Review",
                    )
                    .with_parent("Reviews", TeamyGitRoute::Reviews)
                    .with_metadata(self.review_metadata_for(session_id)),
                )
            }
            TeamyGitRoute::ReviewFile { session_id, path } => {
                let review_title = self
                    .review_label_for(session_id)
                    .unwrap_or_else(|| session_id.as_str().to_owned());
                let subtitle = path
                    .as_str()
                    .rsplit_once('/')
                    .map_or("Changed file · Root", |(dir, _)| dir);
                let parent_section = self.preferred_changes_section(session_id);
                Some(
                    ShellResourceHeader::new(
                        ShellIcon::from_vector(paint_drafts),
                        path.file_name(),
                        subtitle,
                    )
                    .with_parent(
                        review_title,
                        TeamyGitRoute::review_section(session_id.clone(), parent_section),
                    )
                    .with_metadata(self.review_file_metadata_for(session_id, path)),
                )
            }
            TeamyGitRoute::Theme { theme_id, .. } => {
                Some(theme_resource_header(&self.ctx, theme_id))
            }
            TeamyGitRoute::Home
            | TeamyGitRoute::CreateReview(_)
            | TeamyGitRoute::Reviews
            | TeamyGitRoute::Workspace
            | TeamyGitRoute::Themes => None,
        }
    }

    fn show_resource_header_actions(
        &mut self,
        ui: &mut Ui,
        _window: PortalWindowId,
        _pane: PortalPaneId,
        _tab: PortalTabId,
        route: &TeamyGitRoute,
    ) {
        let mut commands = false;
        let mut compare = false;
        let mut step_file = None;
        match route {
            TeamyGitRoute::Review {
                session_id,
                section,
            } => {
                let in_changes = section.is_changes_view();
                if let Some(active) = &mut self.active
                    && active.state.session.session_id == *session_id
                {
                    active.show_resource_header_actions(
                        ui,
                        &mut self.notice,
                        &mut commands,
                        &mut compare,
                        in_changes,
                    );
                } else if let Some(other) = self.open_reviews.get_mut(session_id) {
                    other.show_resource_header_actions(
                        ui,
                        &mut self.notice,
                        &mut commands,
                        &mut compare,
                        in_changes,
                    );
                }
            }
            TeamyGitRoute::ReviewFile { session_id, .. } => {
                if let Some(active) = &mut self.active
                    && active.state.session.session_id == *session_id
                {
                    step_file = active.show_file_header_actions(
                        ui,
                        &mut self.notice,
                        &mut commands,
                        &mut compare,
                    );
                } else if let Some(other) = self.open_reviews.get_mut(session_id) {
                    step_file = other.show_file_header_actions(
                        ui,
                        &mut self.notice,
                        &mut commands,
                        &mut compare,
                    );
                }
                if let Some(next_path) = step_file {
                    self.shell_opens
                        .push(ShellTabOpen::Current(TeamyGitRoute::review_file(
                            session_id.clone(),
                            next_path,
                        )));
                }
            }
            TeamyGitRoute::Home
            | TeamyGitRoute::CreateReview(_)
            | TeamyGitRoute::Reviews
            | TeamyGitRoute::Workspace
            | TeamyGitRoute::Themes
            | TeamyGitRoute::Theme { .. } => return,
        }
        if compare && ui.is_enabled() {
            self.compare_action(CompareAction::Resume, None);
        } else if commands && ui.is_enabled() {
            self.commands = Some(super::CommandPalette::new(String::new()));
        }
    }

    fn route_address(&self, route: &TeamyGitRoute) -> String {
        route.cli_address()
    }

    #[expect(
        clippy::unnecessary_literal_bound,
        reason = "PortalShellHost trait method signature returns &str"
    )]
    fn omnibar_hint(&self) -> &str {
        "Search or open a route…"
    }

    fn resolve_omnibar(&mut self, query: &str) -> ShellOmnibarResolution<TeamyGitRoute> {
        TeamyGitRoute::parse_omnibar(query, &self.launcher.form.sessions)
    }

    fn can_refresh(&self, _tab: PortalTabId, route: &TeamyGitRoute) -> bool {
        matches!(
            route,
            TeamyGitRoute::Home
                | TeamyGitRoute::Reviews
                | TeamyGitRoute::Workspace
                | TeamyGitRoute::Themes
                | TeamyGitRoute::Theme { .. }
                | TeamyGitRoute::Review { .. }
                | TeamyGitRoute::ReviewFile { .. }
        )
    }

    fn refresh(&mut self, ui: &mut Ui, _tab: PortalTabId, route: &TeamyGitRoute) {
        match route {
            TeamyGitRoute::Review { session_id, .. }
            | TeamyGitRoute::ReviewFile { session_id, .. } => {
                if let Some(active) = &mut self.active
                    && active.state.session.session_id == *session_id
                    && let Err(error) =
                        active.update_state(super::ReviewWindowState::reload_from_store)
                {
                    self.notice = Some(error.to_string());
                }
            }
            TeamyGitRoute::Themes | TeamyGitRoute::Theme { .. } => {
                let _ = ShellThemeStore::reload(ui.ctx());
            }
            TeamyGitRoute::Home
            | TeamyGitRoute::CreateReview(_)
            | TeamyGitRoute::Reviews
            | TeamyGitRoute::Workspace => {
                self.shell_actions.push(LauncherAction::Refresh);
            }
        }
    }

    fn main_nav_items(
        &self,
        _ui: &Ui,
        _window: PortalWindowId,
        _pane: PortalPaneId,
    ) -> Vec<ShellNavItem<TeamyGitRoute>> {
        let active = self.tabs.active();
        vec![
            ShellNavItem::new(
                "home",
                "Home",
                ShellIcon::from_vector(paint_home),
                TeamyGitRoute::Home,
                matches!(active, TeamyGitRoute::Home),
            ),
            ShellNavItem::new(
                "create-review",
                "Create Review",
                ShellIcon::from_vector(paint_create),
                TeamyGitRoute::CreateReview(self.launcher.form.mode),
                matches!(active, TeamyGitRoute::CreateReview(_)),
            ),
            ShellNavItem::new(
                "reviews",
                "Reviews",
                ShellIcon::from_vector(paint_reviews),
                TeamyGitRoute::Reviews,
                matches!(active, TeamyGitRoute::Reviews),
            ),
            ShellNavItem::new(
                "workspace",
                "Workspace",
                ShellIcon::from_vector(paint_workspace),
                TeamyGitRoute::Workspace,
                matches!(active, TeamyGitRoute::Workspace),
            ),
            ShellNavItem::new(
                "themes",
                "Themes",
                ShellIcon::Glyph("◆"),
                TeamyGitRoute::Themes,
                matches!(active, TeamyGitRoute::Themes | TeamyGitRoute::Theme { .. }),
            ),
        ]
    }

    fn has_resource_nav(&self, route: &TeamyGitRoute) -> bool {
        matches!(
            route,
            TeamyGitRoute::Review { .. }
                | TeamyGitRoute::ReviewFile { .. }
                | TeamyGitRoute::Theme { .. }
        )
    }

    fn show_resource_nav(
        &mut self,
        ui: &mut Ui,
        _window: PortalWindowId,
        pane: PortalPaneId,
        route: &TeamyGitRoute,
    ) -> Option<ShellTabOpen<TeamyGitRoute>> {
        match route {
            TeamyGitRoute::Theme { theme_id, section } => {
                show_theme_resource_nav(ui, &mut self.tabs, pane, theme_id, *section)
            }
            TeamyGitRoute::Review {
                session_id,
                section,
            } => self.show_review_resource_nav(ui, pane, session_id, *section),
            TeamyGitRoute::ReviewFile { session_id, .. } => {
                let section = self.preferred_changes_section(session_id);
                self.show_review_resource_nav(ui, pane, session_id, section)
            }
            TeamyGitRoute::Home
            | TeamyGitRoute::CreateReview(_)
            | TeamyGitRoute::Reviews
            | TeamyGitRoute::Workspace
            | TeamyGitRoute::Themes => None,
        }
    }

    fn view_margin(&self, route: &TeamyGitRoute) -> Margin {
        match route {
            TeamyGitRoute::Review { section, .. } if section.is_changes_view() => Margin::ZERO,
            TeamyGitRoute::ReviewFile { .. } => Margin::ZERO,
            TeamyGitRoute::Review { .. }
            | TeamyGitRoute::Home
            | TeamyGitRoute::CreateReview(_)
            | TeamyGitRoute::Reviews
            | TeamyGitRoute::Workspace
            | TeamyGitRoute::Themes
            | TeamyGitRoute::Theme { .. } => Margin::symmetric(18, 12),
        }
    }

    fn shortcuts_enabled(&self) -> bool {
        self.can_show_commands()
    }

    fn on_tabs_changed(&mut self) {
        self.sync_active_tab_session();
    }

    fn on_active_context_changed(&mut self) {
        self.sync_active_tab_session();
    }

    fn show_status_bar_items(
        &mut self,
        ui: &mut Ui,
        _window: PortalWindowId,
        _pane: Option<PortalPaneId>,
    ) {
        if let Some(pending) = &self.pending {
            ui.spinner();
            if let Some(batch) = &pending.batch {
                batch.show(ui);
            } else if let Some(work) = &pending.work {
                work.show(ui);
            } else {
                ui.label(pending.label);
            }
            return;
        }
        let active_theme = ShellThemeResource::active(ui);
        if let Some(active) = &self.active {
            let progress = active.state.review_progress();
            let comparison = &active.state.session.comparison;
            ui.label(format!(
                "Read-only  ·  {}/{} files reviewed  ·  {:.8}..{:.8}  ·  {}",
                progress.reviewed_count,
                progress.file_count,
                comparison.merge_base.as_str(),
                comparison.head.as_str(),
                active_theme.name
            ));
        } else {
            ui.label(format!(
                "Read-only  ·  {} reviews  ·  {} workspace folders  ·  {}",
                self.launcher.form.sessions.len(),
                self.launcher.form.workspace.roots.len(),
                active_theme.name
            ));
        }
    }

    fn show_view(
        &mut self,
        ui: &mut Ui,
        window: PortalWindowId,
        pane: PortalPaneId,
        _tab: PortalTabId,
        route: &TeamyGitRoute,
    ) {
        match route.clone() {
            TeamyGitRoute::Home => {
                let (action, navigate) = self.launcher.show_shell_home(ui, &mut self.notice);
                if let Some(next_route) = navigate {
                    self.tabs.open(next_route);
                }
                if let Some(action) = action
                    && self.pending.is_none()
                    && ui.is_enabled()
                {
                    self.shell_actions.push(action);
                }
            }
            TeamyGitRoute::CreateReview(mode) => {
                let (action, navigate) =
                    self.launcher
                        .show_shell_create_review(ui, &mut self.notice, mode);
                if let Some(next_route) = navigate {
                    self.tabs.replace_current(next_route);
                }
                if let Some(action) = action
                    && self.pending.is_none()
                    && ui.is_enabled()
                {
                    self.shell_actions.push(action);
                }
            }
            TeamyGitRoute::Reviews => {
                let (actions, open) = self.launcher.show_shell_reviews(
                    ui,
                    &mut self.notice,
                    &mut self.selected_reviews,
                );
                if let Some(open) = open {
                    self.shell_opens.push(open);
                }
                if self.pending.is_none() && ui.is_enabled() {
                    self.shell_actions.extend(actions);
                }
            }
            TeamyGitRoute::Workspace => {
                let (action, navigate) = self.launcher.show_shell_workspace(ui, &mut self.notice);
                if let Some(next_route) = navigate {
                    self.tabs.open(next_route);
                }
                if let Some(action) = action
                    && self.pending.is_none()
                    && ui.is_enabled()
                {
                    self.shell_actions.push(action);
                }
            }
            TeamyGitRoute::Themes => {
                if let Some(open) = show_themes_inventory_view::<TeamyGitRoute>(ui, window) {
                    self.shell_opens.push(open);
                }
            }
            TeamyGitRoute::Theme { theme_id, section } => {
                if let Some(open) =
                    show_theme_resource_view::<TeamyGitRoute>(ui, window, &theme_id, section)
                {
                    self.shell_opens.push(open);
                }
            }
            TeamyGitRoute::Review {
                session_id,
                section,
            } => {
                self.show_review_view(ui, session_id, section);
            }
            TeamyGitRoute::ReviewFile { session_id, path } => {
                self.show_review_file_view(ui, pane, session_id, &path);
            }
        }
    }
}

impl ReviewGuiApp {
    fn show_review_resource_nav(
        &mut self,
        ui: &mut Ui,
        pane: PortalPaneId,
        session_id: &SessionId,
        active_section: TeamyGitReviewSection,
    ) -> Option<ShellTabOpen<TeamyGitRoute>> {
        let mut sidebar = self.tabs.pane_resource_navigation(pane);
        let canvas_fill = ShellThemeResource::active(ui).palette.canvas_color();
        let open = sidebar.show_resource(
            ui,
            "review navigation",
            156.0,
            Frame::new().fill(canvas_fill),
            |ui, show_labels| {
                let mut destination = None;
                for candidate in TeamyGitReviewSection::ALL {
                    if let Some(open) = navigation_tile(
                        ui,
                        candidate.label(),
                        section_icon(candidate),
                        active_section == candidate,
                        show_labels,
                        || TeamyGitRoute::Review {
                            session_id: session_id.clone(),
                            section: candidate,
                        },
                    ) {
                        destination = Some(open);
                    }
                }
                destination
            },
        );
        self.tabs.set_pane_resource_navigation(pane, sidebar);
        if let Some(ShellTabOpen::Current(TeamyGitRoute::Review {
            session_id: next_id,
            section: next_section,
        })) = &open
        {
            self.apply_review_section(next_id, *next_section);
        }
        open
    }

    fn show_review_view(
        &mut self,
        ui: &mut Ui,
        session_id: SessionId,
        section: TeamyGitReviewSection,
    ) {
        let mut switch_section = None;
        let mut to_launcher = false;
        let is_active = self
            .active
            .as_ref()
            .is_some_and(|active| active.state.session.session_id == session_id);
        let has_review = is_active || self.open_reviews.contains_key(&session_id);
        if !has_review {
            ui.vertical_centered(|ui| {
                ui.add_space(32.0);
                ui.spinner();
                ui.label(format!("Opening review {session_id}…"));
            });
            if self.pending.is_none() {
                self.shell_actions.push(LauncherAction::Resume(session_id));
            }
            return;
        }
        match section {
            TeamyGitReviewSection::ChangeList | TeamyGitReviewSection::ChangeTree => {
                if is_active && let Some(review) = &mut self.active {
                    review.explorer.probe = self
                        .inspect
                        .as_ref()
                        .map(|_| super::ExplorerProbe::new(&review.state));
                }
                let layout = section.explorer_layout().unwrap_or(ExplorerLayout::List);
                self.show_changed_files_view(ui, &session_id, layout);
                to_launcher = ui.is_enabled()
                    && ui.input_mut(|input| {
                        !input.modifiers.shift && input.consume_key(Modifiers::COMMAND, Key::O)
                    });
            }
            TeamyGitReviewSection::Overview => {
                let target_review = if is_active {
                    self.active.as_mut()
                } else {
                    self.open_reviews.get_mut(&session_id)
                };
                if let Some(review) = target_review {
                    review.show_overview(ui, &mut self.notice, &mut switch_section);
                }
            }
            TeamyGitReviewSection::Drafts => {
                let target_review = if is_active {
                    self.active.as_mut()
                } else {
                    self.open_reviews.get_mut(&session_id)
                };
                if let Some(review) = target_review {
                    review.show_drafts_section(ui, &mut self.notice);
                }
            }
            TeamyGitReviewSection::Checks => {
                let target_review = if is_active {
                    self.active.as_mut()
                } else {
                    self.open_reviews.get_mut(&session_id)
                };
                if let Some(review) = target_review {
                    review.show_checks_section(ui, &mut self.notice);
                }
            }
        }
        if let Some(next_section) = switch_section {
            self.tabs.replace_current(TeamyGitRoute::Review {
                session_id,
                section: next_section,
            });
        } else if to_launcher && self.pending.is_none() && ui.is_enabled() {
            if self.dirty() {
                self.notice = Some(Self::DIRTY_HINT.into());
            } else {
                self.return_to_launcher(LauncherOptions::default(), None);
            }
        }
    }

    fn show_review_file_view(
        &mut self,
        ui: &mut Ui,
        pane: PortalPaneId,
        session_id: SessionId,
        path: &RepoRelativePath,
    ) {
        let is_active_review = self
            .active
            .as_ref()
            .is_some_and(|active| active.state.session.session_id == session_id);
        let has_review = is_active_review || self.open_reviews.contains_key(&session_id);
        if !has_review {
            ui.vertical_centered(|ui| {
                ui.add_space(32.0);
                ui.spinner();
                ui.label(format!("Opening {}…", path.file_name()));
            });
            if self.pending.is_none() {
                self.shell_actions.push(LauncherAction::Resume(session_id));
            }
            return;
        }
        let is_active_pane = self.tabs.active_pane() == pane;
        let active_conflicts = !is_active_pane
            && matches!(
                self.tabs.active(),
                TeamyGitRoute::ReviewFile {
                    session_id: active_session,
                    path: active_path,
                } if active_session == &session_id && active_path != path
            );
        if active_conflicts {
            let palette = super::theme::palette(ui);
            Frame::new()
                .fill(palette.canvas_color())
                .inner_margin(Margin::symmetric(24, 24))
                .show(ui, |ui| {
                    ui.label(super::theme::title(path.file_name(), 18.0));
                    ui.label(super::theme::secondary(path.as_str()));
                    ui.add_space(8.0);
                    if ui.button("Focus pane to view this diff").clicked()
                        && let Some(tab_id) = self.tabs.pane_active(pane)
                        && let Some(index) = self.tabs.index_of(tab_id)
                    {
                        self.tabs.select(index);
                    }
                });
            return;
        }

        let target_review = if is_active_review {
            self.active.as_mut()
        } else {
            self.open_reviews.get_mut(&session_id)
        };
        let Some(review) = target_review else {
            return;
        };
        if !review.state.editor.dirty
            && review.state.view.selected_file.as_ref() != Some(path)
            && let Err(error) = review.state.select_file(path.clone(), None)
        {
            self.notice = Some(error.to_string());
        }
        review.show_file_reader(ui, &mut self.notice);

        // If an internal action (Go-to-Definition, Backtick stepper, Search picker, Link follow)
        // switched the loaded file inside the active pane, keep the shell tab route in sync.
        if is_active_pane
            && let Some(updated_path) = review.state.view.selected_file.clone()
            && &updated_path != path
        {
            self.shell_opens
                .push(ShellTabOpen::Current(TeamyGitRoute::review_file(
                    session_id,
                    updated_path,
                )));
        }

        let to_launcher = ui.is_enabled()
            && ui.input_mut(|input| {
                !input.modifiers.shift && input.consume_key(Modifiers::COMMAND, Key::O)
            });
        if to_launcher && self.pending.is_none() {
            if self.dirty() {
                self.notice = Some(Self::DIRTY_HINT.into());
            } else {
                self.return_to_launcher(LauncherOptions::default(), None);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::SessionLauncherState;
    use super::super::test_review::markdown_fixture;
    use super::super::theme;
    use super::*;
    use crate::domain::LauncherMode;
    use crate::window_ipc::WindowDisplay;
    use crate::window_ipc::WindowIpcServer;
    use cloud_terrastodon_ui_shell::portal_shell::PortalShell;
    use cloud_terrastodon_ui_shell::portal_split_side::PortalSplitSide;
    use cloud_terrastodon_ui_shell::shell_theme_id::ShellThemeId;
    use cloud_terrastodon_ui_shell::sidebar_state::SidebarState;
    use eframe::egui::Context;
    use eframe::egui::Event;
    use eframe::egui::FullOutput;
    use eframe::egui::Pos2;
    use eframe::egui::RawInput;
    use eframe::egui::Shape;
    use tokio::runtime::Builder;
    use tokio::sync::mpsc;

    fn texts(output: &FullOutput) -> Vec<String> {
        output
            .shapes
            .iter()
            .filter_map(|shape| match &shape.shape {
                Shape::Text(text) => Some(text.galley.text().to_owned()),
                _ => None,
            })
            .collect()
    }

    fn assert_reviews_reflected_table(rendered: &[String]) {
        for expected in ["Group by · None", "+ Add filter", "Showing 1 of 1 entries"] {
            assert!(
                rendered.iter().any(|t| t.contains(expected)),
                "Expected reflected table control {expected:?} in Reviews: {rendered:?}"
            );
        }
    }

    fn run_shell_frame(ctx: &Context, app: &mut ReviewGuiApp) -> FullOutput {
        let screen = Rect::from_min_size(Pos2::ZERO, vec2(1280.0, 800.0));
        let mut output = ctx.run_ui(
            RawInput {
                screen_rect: Some(screen),
                ..RawInput::default()
            },
            |ui| {
                PortalShell::draw(app, ui);
            },
        );
        output.textures_delta.clear();
        output
    }

    fn text_y(out: &FullOutput, needle: &str) -> Option<f32> {
        out.shapes.iter().find_map(|shape| match &shape.shape {
            Shape::Text(text) if text.galley.text() == needle => {
                Some(text.visual_bounding_rect().top())
            }
            _ => None,
        })
    }

    fn assert_primary_routes(ctx: &Context, app: &mut ReviewGuiApp, session_id: &SessionId) {
        // Visit Review Overview before navigating the review tab away (which unloads the session).
        for (route, expected) in [
            (
                TeamyGitRoute::Review {
                    session_id: session_id.clone(),
                    section: TeamyGitReviewSection::Overview,
                },
                "Essentials",
            ),
            (TeamyGitRoute::Home, "START A REVIEW"),
            (
                TeamyGitRoute::CreateReview(LauncherMode::Commits),
                "New review",
            ),
            (TeamyGitRoute::Reviews, "Compare reviews"),
            (TeamyGitRoute::Workspace, "WORKSPACE FOLDERS"),
            (TeamyGitRoute::Themes, "Active theme cascade"),
            (
                TeamyGitRoute::Theme {
                    theme_id: ShellThemeId::teamy_slate(),
                    section: ShellThemeSection::Overview,
                },
                "Live preview",
            ),
            (
                TeamyGitRoute::Theme {
                    theme_id: ShellThemeId::teamy_slate(),
                    section: ShellThemeSection::Palette,
                },
                "Canvas background",
            ),
        ] {
            app.tabs_mut().navigate_current(route.clone());
            app.sync_active_tab_session();
            let rendered = texts(&run_shell_frame(ctx, app));
            assert!(
                rendered.iter().any(|t| t.contains(expected)),
                "Expected {expected:?} in {rendered:?}"
            );
            if matches!(route, TeamyGitRoute::Reviews) {
                assert_reviews_reflected_table(&rendered);
            }
        }
    }

    fn assert_review_changes_and_file_routes(
        ctx: &Context,
        app: &mut ReviewGuiApp,
        session_id: &SessionId,
        first_file: &RepoRelativePath,
    ) {
        let review_out = run_shell_frame(ctx, app);
        let review_texts = texts(&review_out);
        assert!(
            review_texts
                .iter()
                .any(|t| t.contains(session_id.as_str()) || t.contains("teamy-git review show")),
            "Review Omnibar missing: {review_texts:?}"
        );
        for expected in [
            "Read-only",
            "Change list",
            "Change tree",
            "Preview on hover",
            "Group by · None",
            "+ Add filter",
        ] {
            assert!(
                review_texts.iter().any(|t| t.contains(expected)),
                "Expected {expected:?} in Change list view: {review_texts:?}"
            );
        }
        let subtitle_y = text_y(&review_out, "Review").expect("Resource header subtitle missing");
        let checks_nav_y = text_y(&review_out, "Checks").expect("Resource nav Checks missing");
        assert!(
            subtitle_y < checks_nav_y,
            "Resource header ({subtitle_y}) must render above Resource nav ({checks_nav_y})"
        );

        app.tabs_mut()
            .navigate_current(TeamyGitRoute::review_section(
                session_id.clone(),
                TeamyGitReviewSection::ChangeTree,
            ));
        app.sync_active_tab_session();
        let tree_texts = texts(&run_shell_frame(ctx, app));
        for expected in [
            "Change · All",
            "Review state · All",
            "Preview on hover",
            "entries",
        ] {
            assert!(
                tree_texts.iter().any(|t| t.contains(expected)),
                "Expected {expected:?} in Change tree view: {tree_texts:?}"
            );
        }

        app.tabs_mut().navigate_current(TeamyGitRoute::review_file(
            session_id.clone(),
            first_file.clone(),
        ));
        app.sync_active_tab_session();
        let file_texts = texts(&run_shell_frame(ctx, app));
        assert!(
            file_texts
                .iter()
                .any(|t| t.contains("--file") && t.contains(first_file.as_str())),
            "ReviewFile Omnibar missing --file: {file_texts:?}"
        );
        assert!(
            file_texts.iter().any(|t| t.contains("Reviewed")),
            "ReviewFile Reviewed toggle missing: {file_texts:?}"
        );
        assert!(
            !file_texts.iter().any(|t| t == "View & sort"),
            "Legacy cramped Changed files rail must not appear in ReviewFile: {file_texts:?}"
        );
    }

    #[test]
    fn shared_shell_renders_all_views_resource_header_themes_and_splits() {
        let (_dir, state) = markdown_fixture("# Hello Review\n");
        let store = state.store.clone();
        let app_home = store.app_home().clone();
        let session_id = state.session.session_id.clone();
        let launcher = SessionLauncherState::load(&store);
        let runtime = Builder::new_current_thread().enable_all().build().unwrap();
        let _guard = runtime.enter();

        let ctx = Context::default();
        theme::configure(&ctx);
        let (tx, ipc_rx) = mpsc::channel(8);
        let server =
            WindowIpcServer::start(app_home, tx, WindowIpcServer::egui_waker(ctx.clone())).unwrap();
        let mut app = ReviewGuiApp::new(
            store,
            launcher,
            Some(state),
            None,
            server,
            ipc_rx,
            ctx.clone(),
        );
        app.display = WindowDisplay::Headless;

        let first_file = app
            .active
            .as_ref()
            .and_then(|active| active.state.files.first().map(|file| file.path.clone()))
            .expect("markdown fixture has at least one changed file");

        // 1. Verify Change list, Change tree, and ReviewFile routes inside the shared shell.
        assert_review_changes_and_file_routes(&ctx, &mut app, &session_id, &first_file);

        // 2. Render all primary routes including Review Overview, Themes, and Theme detail.
        assert_primary_routes(&ctx, &mut app, &session_id);

        // 3. Split Workspace beside the open Review tab and verify both panes render simultaneously.
        app.tabs_mut().navigate_current(TeamyGitRoute::Workspace);
        app.sync_active_tab_session();
        let pane = app.tabs().active_pane();
        app.tabs_mut().open_in_split(
            TeamyGitRoute::review(session_id),
            pane,
            PortalSplitSide::Right,
        );
        app.sync_active_tab_session();
        let split_texts = texts(&run_shell_frame(&ctx, &mut app));
        assert!(app.tabs().is_split());
        assert!(
            split_texts.iter().any(|t| t.contains("WORKSPACE FOLDERS")),
            "Left split Workspace missing: {split_texts:?}"
        );
        assert!(
            split_texts
                .iter()
                .any(|t| t.contains("teamy-git review show")),
            "Right split Review Omnibar missing: {split_texts:?}"
        );
    }

    #[test]
    fn portal_shell_sidebar_shortcuts_toggle_tabs_and_resource_nav() {
        let (_dir, state) = markdown_fixture("# Hello Review\n");
        let store = state.store.clone();
        let app_home = store.app_home().clone();
        let launcher = SessionLauncherState::load(&store);
        let runtime = Builder::new_current_thread().enable_all().build().unwrap();
        let _guard = runtime.enter();

        let ctx = Context::default();
        theme::configure(&ctx);
        let (tx, ipc_rx) = mpsc::channel(8);
        let server =
            WindowIpcServer::start(app_home, tx, WindowIpcServer::egui_waker(ctx.clone())).unwrap();
        let mut app = ReviewGuiApp::new(
            store,
            launcher,
            Some(state),
            None,
            server,
            ipc_rx,
            ctx.clone(),
        );
        app.display = WindowDisplay::Headless;
        let pane = app.tabs().active_pane();
        let initial_diff = app.active.as_ref().unwrap().state.view.diff;
        let initial_render_mode = app.active.as_ref().unwrap().state.view.render_mode;

        let screen = Rect::from_min_size(Pos2::ZERO, vec2(1280.0, 800.0));
        let press = |app: &mut ReviewGuiApp, key: Key, modifiers: Modifiers| {
            let mut output = ctx.run_ui(
                RawInput {
                    screen_rect: Some(screen),
                    focused: true,
                    events: vec![
                        Event::Key {
                            key,
                            physical_key: Some(key),
                            pressed: true,
                            repeat: false,
                            modifiers,
                        },
                        Event::Key {
                            key,
                            physical_key: Some(key),
                            pressed: false,
                            repeat: false,
                            modifiers,
                        },
                    ],
                    ..RawInput::default()
                },
                |ui| {
                    app.draw(ui);
                },
            );
            output.textures_delta.clear();
        };

        press(&mut app, Key::B, Modifiers::CTRL);
        assert_eq!(app.tabs().pane_tabs_rail(pane), SidebarState::icons_only());
        press(&mut app, Key::B, Modifiers::CTRL | Modifiers::SHIFT);
        assert_eq!(
            app.tabs().pane_tabs_rail(pane),
            SidebarState::icons_only().collapsed_vertically()
        );
        press(&mut app, Key::H, Modifiers::CTRL);
        assert_eq!(
            app.tabs().pane_resource_navigation(pane),
            SidebarState::icons_only()
        );
        press(&mut app, Key::H, Modifiers::CTRL | Modifiers::SHIFT);
        assert_eq!(
            app.tabs().pane_resource_navigation(pane),
            SidebarState::icons_only().collapsed_vertically()
        );

        // Neither Ctrl+Shift+H nor Ctrl+Shift+B may leak into diff context or markdown split.
        assert_eq!(app.active.as_ref().unwrap().state.view.diff, initial_diff);
        assert_eq!(
            app.active.as_ref().unwrap().state.view.render_mode,
            initial_render_mode
        );
    }
}
