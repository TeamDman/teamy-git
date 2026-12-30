use super::LauncherAction;
use super::ReviewGuiApp;
use super::ReviewIcon;
use super::ReviewLabel;
use super::teamy_git_review_section::TeamyGitReviewSection;
use super::teamy_git_route::TeamyGitRoute;
use crate::domain::ExplorerAction;
use crate::domain::ExplorerLayout;
use crate::domain::RepoRelativePath;
use crate::domain::SessionId;
use crate::window_ipc::CompareAction;
use crate::window_ipc::WindowDisplay;
use cloud_terrastodon_ui_shell::cross_window_tab_drag::CrossWindowTabDrag;
use cloud_terrastodon_ui_shell::portal_pane_id::PortalPaneId;
use cloud_terrastodon_ui_shell::portal_shell::PortalShell;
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
use eframe::egui::Context;
use eframe::egui::Frame;
use eframe::egui::Key;
use eframe::egui::Margin;
use eframe::egui::Modifiers;
use eframe::egui::Painter;
use eframe::egui::PointerButton;
use eframe::egui::Rect;
use eframe::egui::Stroke;
use eframe::egui::Ui;
use eframe::egui::Visuals;
use eframe::egui::vec2;
use std::borrow::Cow;
use std::time::Instant;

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

fn paint_repos_activity(painter: &Painter, rect: Rect, color: Color32) {
    let scale = rect.width() / 24.0;
    let stroke = Stroke::new(scale * 1.9, color);
    let points = [
        rect.min + vec2(3.0, 13.0) * scale,
        rect.min + vec2(7.5, 13.0) * scale,
        rect.min + vec2(10.5, 6.0) * scale,
        rect.min + vec2(14.0, 18.0) * scale,
        rect.min + vec2(17.0, 11.0) * scale,
        rect.min + vec2(21.0, 11.0) * scale,
    ];
    for pair in points.windows(2) {
        painter.line_segment([pair[0], pair[1]], stroke);
    }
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
        TeamyGitReviewSection::Reader => ShellIcon::from_vector(|painter, rect, color| {
            ReviewIcon::File.paint(painter, rect, color);
        }),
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
    fn visuals_for_window(
        &self,
        ctx: &Context,
        window: PortalWindowId,
        system_dark: bool,
    ) -> Visuals {
        let mut visuals = self.theme_for_window(ctx, window, system_dark).to_visuals();
        // The shell replaces both global and per-pane visuals on each draw.
        // A virtual text caret must be steady across successive captures.
        if self.display == WindowDisplay::Headless {
            visuals.text_cursor.blink = false;
        }
        visuals
    }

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
            TeamyGitRoute::ReposActivity => Cow::Borrowed("Repos Activity"),
            TeamyGitRoute::Workspace => Cow::Borrowed("Workspace"),
            TeamyGitRoute::Hotkeys => Cow::Borrowed("Hotkeys"),
            TeamyGitRoute::Themes => Cow::Borrowed("Themes"),
            TeamyGitRoute::Theme { theme_id, section } => {
                let store = ShellThemeStore::cached(&self.ctx);
                let base = store.get(theme_id).map_or_else(
                    || Cow::Borrowed(theme_id.as_str()),
                    |t| Cow::Owned(t.name.clone()),
                );
                if *section == ShellThemeSection::Overview {
                    base
                } else {
                    Cow::Owned(format!("{base} · {}", section.label()))
                }
            }
            TeamyGitRoute::Review {
                session_id,
                section,
            } => {
                let base = self
                    .review_label_for(session_id)
                    .map_or_else(|| Cow::Borrowed(session_id.as_str()), Cow::Owned);
                if *section == TeamyGitReviewSection::ChangeList {
                    base
                } else {
                    Cow::Owned(format!("{base} · {}", section.label()))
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
            TeamyGitRoute::ReposActivity => ShellIcon::from_vector(paint_repos_activity),
            TeamyGitRoute::Workspace => ShellIcon::from_vector(paint_workspace),
            TeamyGitRoute::Hotkeys => ShellIcon::Glyph("⌨"),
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
            TeamyGitRoute::Review {
                session_id,
                section: TeamyGitReviewSection::Reader,
            } => {
                if super::theme::compact_viewport(&self.ctx) {
                    return None;
                }
                let title = self
                    .review_label_for(session_id)
                    .unwrap_or_else(|| session_id.as_str().to_owned());
                Some(
                    ShellResourceHeader::new(
                        section_icon(TeamyGitReviewSection::Reader),
                        "",
                        format!("Reader · {title}"),
                    )
                    .with_parent("Reviews", TeamyGitRoute::Reviews),
                )
            }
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
                        "", // file_title renders the heading and copy choices together.
                        subtitle,
                    )
                    .with_parent(
                        review_title,
                        TeamyGitRoute::review_section(session_id.clone(), parent_section),
                    ),
                )
            }
            TeamyGitRoute::Theme { theme_id, .. } => {
                Some(theme_resource_header(&self.ctx, theme_id))
            }
            TeamyGitRoute::Home
            | TeamyGitRoute::CreateReview(_)
            | TeamyGitRoute::Reviews
            | TeamyGitRoute::ReposActivity
            | TeamyGitRoute::Hotkeys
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
        match route {
            TeamyGitRoute::Review {
                session_id,
                section: TeamyGitReviewSection::Reader,
            } => {
                let review = self
                    .active
                    .as_ref()
                    .filter(|r| r.state.session.session_id == *session_id)
                    .or_else(|| self.open_reviews.get(session_id));
                if let Some(path) = review.and_then(|r| r.state.view.selected_file.as_ref()) {
                    super::file_title::file_title(ui, review, path, &mut self.notice);
                } else {
                    ui.heading("Reader");
                }
                return;
            }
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
            TeamyGitRoute::ReviewFile { session_id, path } => {
                let review = self
                    .active
                    .as_ref()
                    .filter(|r| r.state.session.session_id == *session_id)
                    .or_else(|| self.open_reviews.get(session_id));
                super::file_title::file_title(ui, review, path, &mut self.notice);
                return;
            }
            TeamyGitRoute::Home
            | TeamyGitRoute::CreateReview(_)
            | TeamyGitRoute::Reviews
            | TeamyGitRoute::ReposActivity
            | TeamyGitRoute::Hotkeys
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
                | TeamyGitRoute::ReposActivity
                | TeamyGitRoute::Hotkeys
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
            TeamyGitRoute::Hotkeys => self.hotkeys.refresh(ui.ctx()),
            TeamyGitRoute::ReposActivity => self.repos_activity.start_refresh(ui.ctx()),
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
                "repos-activity",
                "Repos Activity",
                ShellIcon::from_vector(paint_repos_activity),
                TeamyGitRoute::ReposActivity,
                matches!(active, TeamyGitRoute::ReposActivity),
            ),
            ShellNavItem::new(
                "workspace",
                "Workspace",
                ShellIcon::from_vector(paint_workspace),
                TeamyGitRoute::Workspace,
                matches!(active, TeamyGitRoute::Workspace),
            ),
            ShellNavItem::new(
                "hotkeys",
                "Hotkeys",
                ShellIcon::Glyph("⌨"),
                TeamyGitRoute::Hotkeys,
                matches!(active, TeamyGitRoute::Hotkeys),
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
            | TeamyGitRoute::ReposActivity
            | TeamyGitRoute::Hotkeys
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
            | TeamyGitRoute::ReposActivity
            | TeamyGitRoute::Hotkeys
            | TeamyGitRoute::Workspace
            | TeamyGitRoute::Themes
            | TeamyGitRoute::Theme { .. } => Margin::symmetric(18, 12),
        }
    }

    fn shortcuts_enabled(&self) -> bool {
        self.can_show_commands()
            && self.commands.is_none()
            && !self.hotkeys.shortcuts_suspended()
            && !self.hotkeys.has_pending_chord()
            && !super::keybinding::typing(&self.ctx)
            && self.hotkeys.shell_enabled
    }

    fn show_omnibar(&mut self, ui: &mut Ui, window: PortalWindowId, focused: bool) -> Rect {
        let accept = focused && self.shortcuts_enabled();
        PortalShell::show_default_omnibar(self, ui, window, accept)
    }

    fn handle_history_input(&mut self, ui: &Ui) {
        if let Some(active) = &mut self.active
            && active.sfm_definition.has_focused_preview(ui.ctx())
        {
            let (back, forward) = ui.input_mut(|input| {
                let back = input.consume_key(Modifiers::ALT, Key::ArrowLeft)
                    || input.pointer.button_pressed(PointerButton::Extra1);
                let forward = input.consume_key(Modifiers::ALT, Key::ArrowRight)
                    || input.pointer.button_pressed(PointerButton::Extra2);
                (back, forward)
            });
            if back {
                let _ = active.sfm_definition.navigate_focused(ui.ctx(), false);
                return;
            }
            if forward {
                let _ = active.sfm_definition.navigate_focused(ui.ctx(), true);
                return;
            }
        }
        PortalShell::handle_default_history_input(self, ui);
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
        if let Some(chord_status) = self.hotkeys.chord_status(Instant::now()) {
            let accent = ShellThemeResource::active(ui).palette.accent_color();
            ui.colored_label(accent, chord_status);
            ui.separator();
        }
        if let Some(error) = &self.hotkeys.error {
            ui.colored_label(ui.visuals().error_fg_color, "Hotkeys • reload failed")
                .on_hover_text(format!("Last valid shortcuts remain active. {error}"));
        }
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
                "{}/{} files reviewed  ·  {:.8}..{:.8}  ·  {}",
                progress.reviewed_count,
                progress.file_count,
                comparison.merge_base.as_str(),
                comparison.head.as_str(),
                active_theme.name
            ));
        } else {
            ui.label(format!(
                "{} reviews  ·  {} workspace folders  ·  {}",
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
            TeamyGitRoute::ReposActivity => {
                self.show_repos_activity_view(ui);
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
            TeamyGitRoute::Hotkeys => super::hotkeys_view::show(ui, &mut self.hotkeys),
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
                self.show_review_view(ui, pane, session_id, section);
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
        pane: PortalPaneId,
        session_id: SessionId,
        section: TeamyGitReviewSection,
    ) {
        let mut switch_section = None;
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
            TeamyGitReviewSection::Reader => {
                let target = if is_active {
                    self.active.as_mut()
                } else {
                    self.open_reviews.get_mut(&session_id)
                };
                let mut commands = false;
                let mut compare = false;
                let mut shell_open = None;
                if let Some(review) = target {
                    if is_active && self.tabs.active_pane() == pane {
                        review.explorer.probe = self
                            .inspect
                            .as_ref()
                            .map(|_| super::ExplorerProbe::new(&review.state));
                    }
                    shell_open =
                        review.show_reader(ui, &mut self.notice, &mut commands, &mut compare);
                }
                if let Some(open) = shell_open {
                    self.shell_opens.push(open);
                }
                if compare && ui.is_enabled() {
                    self.compare_action(CompareAction::Resume, None);
                } else if commands && ui.is_enabled() {
                    self.commands = Some(super::CommandPalette::new(String::new()));
                }
            }
            TeamyGitReviewSection::ChangeList | TeamyGitReviewSection::ChangeTree => {
                let layout = section.explorer_layout().unwrap_or(ExplorerLayout::List);
                self.show_changed_files_view(ui, &session_id, layout);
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
            && is_active_review
            && match self.tabs.active() {
                TeamyGitRoute::ReviewFile { path: current, .. } => current != path,
                TeamyGitRoute::Review {
                    section: TeamyGitReviewSection::Reader,
                    ..
                } => true,
                _ => false,
            };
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
        let mut commands = false;
        let mut compare = false;
        let mut step_file = None;
        Frame::NONE
            .inner_margin(Margin::symmetric(12, 6))
            .show(ui, |ui| {
                review.show_file_review_metadata(ui);
                ui.add_space(4.0);
                ui.horizontal_wrapped(|ui| {
                    step_file = review.show_file_header_actions(
                        ui,
                        &mut self.notice,
                        &mut commands,
                        &mut compare,
                    );
                });
            });
        ui.separator();
        review.show_file_reader(ui, &mut self.notice);

        // If an internal action (Go-to-Definition, Backtick stepper, Search picker, Link follow)
        // switched the loaded file inside the active pane, keep the shell tab route in sync.
        if is_active_pane
            && let Some(updated_path) = review.state.view.selected_file.clone()
            && &updated_path != path
        {
            self.shell_opens
                .push(ShellTabOpen::Current(TeamyGitRoute::review_file(
                    session_id.clone(),
                    updated_path,
                )));
        }

        if let Some(next_path) = step_file {
            self.shell_opens
                .push(ShellTabOpen::Current(TeamyGitRoute::review_file(
                    session_id.clone(),
                    next_path,
                )));
        }
        if compare && ui.is_enabled() {
            self.compare_action(CompareAction::Resume, None);
        } else if commands && ui.is_enabled() {
            self.commands = Some(super::CommandPalette::new(String::new()));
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
    use crate::paths::AppHome;
    use crate::window_ipc::WindowIpcServer;
    use cloud_terrastodon_ui_shell::portal_split_side::PortalSplitSide;
    use cloud_terrastodon_ui_shell::shell_theme_id::ShellThemeId;
    use cloud_terrastodon_ui_shell::sidebar_state::SidebarState;
    use eframe::egui::Event;
    use eframe::egui::FullOutput;
    use eframe::egui::Pos2;
    use eframe::egui::RawInput;
    use eframe::egui::Shape;
    use eframe::egui::Vec2;
    use tokio::runtime::Builder;
    use tokio::runtime::Runtime;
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
            (TeamyGitRoute::ReposActivity, "Repos Activity"),
            (TeamyGitRoute::Workspace, "WORKSPACE FOLDERS"),
            (TeamyGitRoute::Hotkeys, "Shortcut"),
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
            "+ Add filter",
            "Columns",
            "+",
            "−",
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

    /// Exercise widgets inside egui only. Inspect platform commands without
    /// forwarding them to an operating system window or clipboard.
    fn click_reader(ctx: &Context, app: &mut ReviewGuiApp, label: &str) -> FullOutput {
        let mut frame = |events| {
            let mut raw = RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(1280., 800.))),
                focused: true,
                events,
                ..RawInput::default()
            };
            app.route_zoom(ctx, &mut raw);
            let mut out = ctx.run_ui(raw, |ui| app.draw(ui));
            out.textures_delta.clear();
            out
        };
        let _ = frame(vec![]);
        let painted = frame(vec![]);
        let pos = painted
            .shapes
            .iter()
            .find_map(|shape| match &shape.shape {
                Shape::Text(text) if text.galley.text() == label => {
                    Some(text.visual_bounding_rect().center())
                }
                _ => None,
            })
            .unwrap_or_else(|| panic!("missing reader control {label}"));
        let button = |pressed| {
            vec![
                Event::PointerMoved(pos),
                Event::PointerButton {
                    pos,
                    button: PointerButton::Primary,
                    pressed,
                    modifiers: Modifiers::NONE,
                },
            ]
        };
        let _ = frame(button(true));
        frame(button(false))
    }

    fn check_copy_commands(ctx: &Context, app: &mut ReviewGuiApp, name: &str) {
        use eframe::egui::OutputCommand;
        let copied = |output: FullOutput| {
            output
                .platform_output
                .commands
                .into_iter()
                .filter_map(|cmd| {
                    if let OutputCommand::CopyText(text) = cmd {
                        Some(text)
                    } else {
                        None
                    }
                })
                .collect::<Vec<_>>()
        };
        assert_eq!(copied(click_reader(ctx, app, "Copy relative path")), [name]);
        // This fixture is a Git commit comparison, with no associated live folder.
        assert_eq!(
            copied(click_reader(ctx, app, "Copy full path")),
            Vec::<String>::new()
        );
    }

    fn check_zoom_reset(ctx: &Context, app: &mut ReviewGuiApp, home: &AppHome) {
        use teamy_git_review::content_zoom::ContentZoom;
        use teamy_git_review::content_zoom::DEFAULT_FONT_SIZE;
        let _ = click_reader(ctx, app, &format!("Reset to {DEFAULT_FONT_SIZE} pt"));
        let mut out = ctx.run_ui(RawInput::default(), |ui| app.draw(ui));
        out.textures_delta.clear();
        app.zoom.flush(&mut app.notice);
        assert_eq!(ContentZoom::load(home).unwrap(), ContentZoom::default());
    }

    fn check_wrapped_header(ctx: &Context, app: &mut ReviewGuiApp, name: &str) {
        for width in [1280., 1000., 760.] {
            let mut out = ctx.run_ui(
                RawInput {
                    screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(width, 800.))),
                    ..RawInput::default()
                },
                |ui| app.draw(ui),
            );
            out.textures_delta.clear();
            let title_y = text_y(&out, name).expect("file identity visible");
            let copy_y = text_y(&out, "Copy relative path").expect("logical path copy visible");
            let full_y = text_y(&out, "Copy full path").expect("folder path copy choice visible");
            let action_y = text_y(&out, "Review & next").expect("review action visible");
            assert!(
                out.shapes.iter().any(|shape| matches!(&shape.shape,
                    Shape::Text(text) if text.galley.text() == "Unified"
                        && shape.clip_rect.contains_rect(text.visual_bounding_rect())
                )),
                "width {width}: diff controls clipped on the first frame after resize"
            );
            assert!(
                copy_y < action_y && full_y < action_y,
                "copy choices must stay in the header"
            );
            assert!(
                action_y > title_y + 20.,
                "width {width}: file heading and action overlap"
            );
            assert!(texts(&out).iter().any(|t| t.contains("0/2 reviewed")));
        }
    }

    fn check_content_wheel(ctx: &Context, app: &mut ReviewGuiApp, app_home: &AppHome) {
        use eframe::egui::MouseWheelUnit;
        use eframe::egui::TouchPhase;
        use teamy_git_review::content_zoom::ContentZoom;
        use teamy_git_review::content_zoom::DEFAULT_FONT_SIZE;

        let input = |pos, modifiers| RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(1280., 800.))),
            focused: true,
            events: vec![
                Event::PointerMoved(pos),
                Event::MouseWheel {
                    unit: MouseWheelUnit::Line,
                    delta: vec2(0., 1.),
                    phase: TouchPhase::Move,
                    modifiers,
                },
            ],
            ..RawInput::default()
        };
        let center = Pos2::new(960., 530.);
        let ctrl = Modifiers::CTRL | Modifiers::COMMAND;
        for (pos, mods, expected) in [
            (center, Modifiers::NONE, 2),
            (Pos2::new(20., 20.), ctrl, 2),
            (center, ctrl, 1),
        ] {
            let mut raw = input(pos, mods);
            app.route_zoom(ctx, &mut raw);
            assert_eq!(raw.events.len(), expected, "wheel routing at {pos:?}");
            // Discard unrelated input instead of asking egui to scroll the fixture.
            if expected == 2 {
                raw.events.clear();
            }
            let mut frame = ctx.run_ui(raw, |ui| app.draw(ui));
            frame.textures_delta.clear();
        }
        app.zoom.flush(&mut app.notice);
        assert_eq!(
            ContentZoom::load(app_home).unwrap().font_size,
            DEFAULT_FONT_SIZE + 1
        );
    }

    #[test]
    fn long_file_header_actions_follow_title_and_review_shortcut_advances() {
        use crate::gui::test_review::source_changes;
        use teamy_git_review::content_zoom::ContentZoom;
        use teamy_git_review::content_zoom::DEFAULT_FONT_SIZE;
        let name = "TunelledCapabilityCacheRecoveryGameTestGeneratorWithExtraLongFileName.java";
        let (_dir, state) = source_changes(Some("old"), "new", &[name, "z.java"]);
        let store = state.store.clone();
        let session = state.session.session_id.clone();
        let app_home = store.app_home().clone();
        let launcher = SessionLauncherState::load(&store);
        let runtime = Builder::new_current_thread().enable_all().build().unwrap();
        let _guard = runtime.enter();
        let ctx = Context::default();
        theme::configure(&ctx);
        let (tx, ipc_rx) = mpsc::channel(8);
        let server = WindowIpcServer::start(
            store.app_home().clone(),
            tx,
            WindowIpcServer::egui_waker(ctx.clone()),
        )
        .unwrap();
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
        let a = RepoRelativePath::parse(name).unwrap();
        let b = RepoRelativePath::parse("z.java").unwrap();
        app.tabs_mut()
            .navigate_current(TeamyGitRoute::review_file(session.clone(), a.clone()));
        app.sync_active_tab_session();
        check_wrapped_header(&ctx, &mut app, name);
        check_copy_commands(&ctx, &mut app, name);
        let zoom_factor = ctx.zoom_factor();
        check_content_wheel(&ctx, &mut app, &app_home);
        let mut key_frame = ctx.run_ui(
            RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(1280., 800.))),
                focused: true,
                events: vec![Event::Key {
                    key: Key::Equals,
                    physical_key: None,
                    pressed: true,
                    repeat: false,
                    modifiers: Modifiers::CTRL | Modifiers::COMMAND,
                }],
                ..RawInput::default()
            },
            |ui| app.draw(ui),
        );
        key_frame.textures_delta.clear();
        app.zoom.flush(&mut app.notice);
        assert_eq!(
            ContentZoom::load(&app_home).unwrap().font_size,
            DEFAULT_FONT_SIZE + 2
        );
        assert_eq!(ctx.zoom_factor().to_bits(), zoom_factor.to_bits());
        let mut out = ctx.run_ui(
            RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(1280., 800.))),
                focused: true,
                events: vec![Event::Key {
                    key: Key::V,
                    physical_key: Some(Key::V),
                    pressed: true,
                    repeat: false,
                    modifiers: Modifiers::SHIFT,
                }],
                ..RawInput::default()
            },
            |ui| app.draw(ui),
        );
        out.textures_delta.clear();
        assert!(
            app.active
                .as_ref()
                .unwrap()
                .state
                .session
                .reviewed_files
                .contains(&a)
        );
        assert_eq!(app.tabs().active(), &TeamyGitRoute::review_file(session, b));
        assert_eq!(
            ContentZoom::load(&app_home).unwrap().font_size,
            DEFAULT_FONT_SIZE + 2
        );
        check_zoom_reset(&ctx, &mut app, &app_home);
        assert_eq!(ctx.zoom_factor().to_bits(), zoom_factor.to_bits());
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
        let server = WindowIpcServer::start(
            app_home.clone(),
            tx,
            WindowIpcServer::egui_waker(ctx.clone()),
        )
        .unwrap();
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
        app.repos_activity.explicit_roots = vec![app_home.0];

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
    fn live_file_navigation_and_explorer_requests_survive_the_next_shell_frame() {
        use crate::domain::FileFilter;
        use crate::window_ipc::IncomingWindowRequest;
        use crate::window_ipc::ReviewAction;
        use crate::window_ipc::WindowRpcRequest;
        use crate::window_ipc::WindowRpcResponse;
        use tokio::sync::oneshot;

        let (_dir, state) = markdown_fixture("# A review\n");
        let session = state.session.session_id.clone();
        let store = state.store.clone();
        let launcher = SessionLauncherState::load(&store);
        let runtime = Builder::new_current_thread().enable_all().build().unwrap();
        let _guard = runtime.enter();
        let ctx = Context::default();
        theme::configure(&ctx);
        let (tx, rx) = mpsc::channel(8);
        let server = WindowIpcServer::start(
            store.app_home().clone(),
            tx.clone(),
            WindowIpcServer::egui_waker(ctx.clone()),
        )
        .unwrap();
        let mut app =
            ReviewGuiApp::new(store, launcher, Some(state), None, server, rx, ctx.clone());
        app.display = WindowDisplay::Headless;
        let a = RepoRelativePath::parse("a.md").unwrap();
        let b = RepoRelativePath::parse("b.md").unwrap();
        app.tabs
            .navigate_current(TeamyGitRoute::review_file(session.clone(), a));
        app.sync_active_tab_session();
        let issue = |app: &mut ReviewGuiApp, action| {
            let (reply, mut received) = oneshot::channel();
            tx.try_send(IncomingWindowRequest {
                request: WindowRpcRequest::Review(action),
                reply,
                delivered: None,
            })
            .unwrap();
            for _ in 0..2 {
                let mut out = ctx.run_ui(
                    RawInput {
                        screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(1280., 800.))),
                        ..RawInput::default()
                    },
                    |ui| app.draw(ui),
                );
                out.textures_delta.clear();
            }
            received.try_recv().unwrap()
        };
        let revision = app.active.as_ref().unwrap().state.view.view_revision;
        let select = ReviewAction::SelectFile {
            path: b.clone(),
            expected_view_revision: revision,
        };
        assert!(matches!(
            issue(&mut app, select),
            WindowRpcResponse::Snapshot(_)
        ));
        let file = TeamyGitRoute::review_file(session.clone(), b.clone());
        assert_eq!(app.tabs.active(), &file);
        let view = &app.active.as_ref().unwrap().state.view;
        assert_eq!(view.selected_file.as_ref(), Some(&b));
        assert_eq!(view.view_revision, revision.next().unwrap());
        let rejected = ReviewAction::SetExplorerVisible {
            visible: false,
            expected_view_revision: revision,
        };
        assert!(!matches!(
            issue(&mut app, rejected),
            WindowRpcResponse::Snapshot(_)
        ));
        assert_eq!(app.tabs.active(), &file);
        assert!(matches!(
            issue(&mut app, ReviewAction::Filter(FileFilter::default())),
            WindowRpcResponse::Snapshot(_)
        ));
        assert_eq!(
            app.tabs.active(),
            &TeamyGitRoute::review_section(session, TeamyGitReviewSection::Reader)
        );
        assert_eq!(
            app.active
                .as_ref()
                .unwrap()
                .state
                .view
                .selected_file
                .as_ref(),
            Some(&b)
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
        let window = PortalWindowId::ROOT;
        let native = app.theme_for_window(&ctx, window, false).to_visuals();
        assert_eq!(
            app.visuals_for_window(&ctx, window, false)
                .text_cursor
                .blink,
            native.text_cursor.blink
        );
        app.display = WindowDisplay::Headless;
        assert!(
            !app.visuals_for_window(&ctx, window, false)
                .text_cursor
                .blink
        );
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

    fn press_key(
        ctx: &Context,
        app: &mut ReviewGuiApp,
        key: Key,
        modifiers: Modifiers,
    ) -> FullOutput {
        let screen = Rect::from_min_size(Pos2::ZERO, vec2(1280.0, 800.0));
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
            |ui| app.draw(ui),
        );
        output.textures_delta.clear();
        output
    }

    fn draw_app_frame_with(
        ctx: &Context,
        app: &mut ReviewGuiApp,
        size: Vec2,
        events: Vec<Event>,
    ) -> FullOutput {
        let screen = Rect::from_min_size(Pos2::ZERO, size);
        let mut output = ctx.run_ui(
            RawInput {
                screen_rect: Some(screen),
                focused: true,
                events,
                ..RawInput::default()
            },
            |ui| app.draw(ui),
        );
        output.textures_delta.clear();
        output
    }

    fn draw_app_frame(ctx: &Context, app: &mut ReviewGuiApp, events: Vec<Event>) -> FullOutput {
        draw_app_frame_with(ctx, app, vec2(1280.0, 800.0), events)
    }

    fn headless_app_for_state(
        state: super::super::ReviewWindowState,
    ) -> (Runtime, Context, ReviewGuiApp) {
        let store = state.store.clone();
        let launcher = SessionLauncherState::load(&store);
        let runtime = Builder::new_current_thread().enable_all().build().unwrap();
        let _guard = runtime.enter();
        let ctx = Context::default();
        theme::configure(&ctx);
        let (tx, ipc_rx) = mpsc::channel(8);
        let server = WindowIpcServer::start(
            store.app_home().clone(),
            tx,
            WindowIpcServer::egui_waker(ctx.clone()),
        )
        .unwrap();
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
        (runtime, ctx, app)
    }

    #[test]
    fn f10_toggles_navigation_bars_across_home_reader_and_review_file() {
        use teamy_git_review::hotkeys::ActionId;
        use teamy_git_review::hotkeys::HotkeyRegistry;
        use teamy_git_review::hotkeys::ShellAction;

        let registry = HotkeyRegistry::default();
        assert_eq!(
            registry.shortcut(ActionId::Shell(ShellAction::ToggleNavigationBars)),
            "F10"
        );
        assert!(registry.actions().iter().any(|info| {
            info.action == "shell.toggleNavigationBars" && !info.editable && info.keys == ["F10"]
        }));

        let (_dir, state) = markdown_fixture("# Hello Review\n");
        let session = state.session.session_id.clone();
        let (_runtime, ctx, mut app) = headless_app_for_state(state);
        let pane = app.tabs().active_pane();
        let file_a = RepoRelativePath::parse("a.md").unwrap();

        for (route, expected_omnibar) in [
            (
                TeamyGitRoute::review_section(session.clone(), TeamyGitReviewSection::Reader),
                "teamy-git review show",
            ),
            (
                TeamyGitRoute::review_file(session, file_a),
                "teamy-git review show",
            ),
            (TeamyGitRoute::Home, "teamy-git home"),
        ] {
            app.tabs_mut().navigate_current(route);
            app.sync_active_tab_session();
            let shown = draw_app_frame(&ctx, &mut app, vec![]);
            assert!(!app.tabs().navigation_bars_hidden(pane));
            assert!(
                texts(&shown).iter().any(|t| t.contains(expected_omnibar)),
                "Omnibar missing before F10: {:?}",
                texts(&shown)
            );

            // Shift+F10 must not toggle navigation bars.
            let _ = press_key(&ctx, &mut app, Key::F10, Modifiers::SHIFT);
            assert!(!app.tabs().navigation_bars_hidden(pane));

            // F10 hides omnibar and breadcrumbs.
            let hidden = press_key(&ctx, &mut app, Key::F10, Modifiers::NONE);
            assert!(app.tabs().navigation_bars_hidden(pane));
            assert!(
                !texts(&hidden).iter().any(|t| t.contains(expected_omnibar)),
                "Omnibar still visible after F10 hide"
            );

            // F10 again restores them.
            let restored = press_key(&ctx, &mut app, Key::F10, Modifiers::NONE);
            assert!(!app.tabs().navigation_bars_hidden(pane));
            assert!(
                texts(&restored)
                    .iter()
                    .any(|t| t.contains(expected_omnibar)),
                "Omnibar missing after F10 restore"
            );
        }
    }

    fn click_at(
        ctx: &Context,
        app: &mut ReviewGuiApp,
        pos: Pos2,
        button: PointerButton,
        modifiers: Modifiers,
    ) {
        for pressed in [true, false] {
            let _ = draw_app_frame(
                ctx,
                app,
                vec![
                    Event::ModifiersChanged(modifiers),
                    Event::PointerMoved(pos),
                    Event::PointerButton {
                        pos,
                        button,
                        pressed,
                        modifiers,
                    },
                ],
            );
        }
        if !modifiers.is_none() {
            let _ = draw_app_frame(ctx, app, vec![Event::ModifiersChanged(Modifiers::NONE)]);
        }
    }

    fn find_text_center(frame: &FullOutput, label: &str, min_x: f32) -> Pos2 {
        frame
            .shapes
            .iter()
            .find_map(|shape| match &shape.shape {
                Shape::Text(text)
                    if text.galley.text() == label
                        && text.visual_bounding_rect().left() > min_x =>
                {
                    Some(text.visual_bounding_rect().center())
                }
                _ => None,
            })
            .unwrap_or_else(|| panic!("missing text {label:?} at x > {min_x}"))
    }

    #[test]
    fn reader_omits_duplicate_inner_tabs_and_inner_history_buttons() {
        let (_dir, mut state) = markdown_fixture("# Hello Review\n");
        let a = RepoRelativePath::parse("a.md").unwrap();
        let b = RepoRelativePath::parse("b.md").unwrap();
        // Open both files in StoredView.open_tabs so an old inner tab bar would have shown both.
        state.select_file(b, None).unwrap();
        state.select_file(a, None).unwrap();
        assert_eq!(state.view.open_tabs.len(), 2);

        let session = state.session.session_id.clone();
        let (_runtime, ctx, mut app) = headless_app_for_state(state);

        // Navigate ChangeTree -> Reader so visit breadcrumbs have two consecutive review visits.
        let change_tree =
            TeamyGitRoute::review_section(session.clone(), TeamyGitReviewSection::ChangeTree);
        let reader_route = TeamyGitRoute::review_section(session, TeamyGitReviewSection::Reader);
        app.tabs_mut().navigate_current(change_tree);
        app.tabs_mut().navigate_current(reader_route);
        app.sync_active_tab_session();

        let wide = vec2(1920.0, 900.0);
        let _ = draw_app_frame_with(&ctx, &mut app, wide, vec![]);
        let frame = draw_app_frame_with(&ctx, &mut app, wide, vec![]);
        let rendered = texts(&frame);

        // Visit breadcrumbs must distinguish Change tree vs Reader instead of duplicating identical text.
        assert!(
            rendered.iter().any(|t| t.contains("· Change tree")),
            "Missing Change tree visit breadcrumb label: {rendered:?}"
        );
        assert!(
            rendered.iter().any(|t| t.contains("· Reader")),
            "Missing Reader visit breadcrumb label: {rendered:?}"
        );

        // Browse pinned files remains accessible directly in the Reader toolbar.
        assert!(
            rendered.iter().any(|t| t == "Browse"),
            "Missing Browse button in Reader toolbar: {rendered:?}"
        );

        // No duplicate inner horizontal file tab close buttons ("×") or inner "←"/"→" history buttons
        // may render inside the Reader diff area (x > 220 is past the left vertical PortalShell tabs rail).
        let inner_close_buttons: Vec<_> = frame
            .shapes
            .iter()
            .filter_map(|shape| match &shape.shape {
                Shape::Text(text)
                    if text.galley.text() == "×" && text.visual_bounding_rect().left() > 220.0 =>
                {
                    Some(text.visual_bounding_rect())
                }
                _ => None,
            })
            .collect();
        assert!(
            inner_close_buttons.is_empty(),
            "Found unexpected inner horizontal tab close buttons in Reader: {inner_close_buttons:?}"
        );
        let inner_history_arrows: Vec<_> = frame
            .shapes
            .iter()
            .filter_map(|shape| match &shape.shape {
                Shape::Text(text)
                    if matches!(text.galley.text(), "←" | "→")
                        && text.visual_bounding_rect().top() > 80.0 =>
                {
                    Some((text.galley.text().to_owned(), text.visual_bounding_rect()))
                }
                _ => None,
            })
            .collect();
        assert!(
            inner_history_arrows.is_empty(),
            "Found unexpected duplicate inner Back/Forward buttons in Reader: {inner_history_arrows:?}"
        );
    }

    #[test]
    fn reader_changed_files_opens_portal_shell_vertical_tabs_and_handles_shell_shortcuts() {
        let (_dir, state) = markdown_fixture("# Hello Review\n");
        let b = RepoRelativePath::parse("b.md").unwrap();
        let session = state.session.session_id.clone();
        let (_runtime, ctx, mut app) = headless_app_for_state(state);

        let change_tree =
            TeamyGitRoute::review_section(session.clone(), TeamyGitReviewSection::ChangeTree);
        let reader_route =
            TeamyGitRoute::review_section(session.clone(), TeamyGitReviewSection::Reader);
        app.tabs_mut().navigate_current(change_tree.clone());
        app.tabs_mut().navigate_current(reader_route.clone());
        app.sync_active_tab_session();

        let _ = draw_app_frame(&ctx, &mut app, vec![]);
        let frame = draw_app_frame(&ctx, &mut app, vec![]);

        // Ctrl+click b.md in Changed files list opens a PortalShell vertical tab for ReviewFile.
        let b_pos = find_text_center(&frame, "b.md", 220.0);
        let tabs_before = app.tabs().len();
        let ctrl = Modifiers::CTRL | Modifiers::COMMAND;
        click_at(&ctx, &mut app, b_pos, PointerButton::Primary, ctrl);
        let expected_file_route = TeamyGitRoute::review_file(session, b);
        assert_eq!(app.tabs().len(), tabs_before + 1);
        assert_eq!(app.tabs().active(), &reader_route);
        assert!(
            app.tabs()
                .iter()
                .any(|(_, tab, _)| tab.target() == &expected_file_route)
        );

        // Middle-click in Folder tree layout also opens a PortalShell vertical tab.
        let tree_rev = app.active.as_ref().unwrap().state.view.view_revision;
        app.active
            .as_mut()
            .unwrap()
            .state
            .configure_explorer(ExplorerAction::Layout(ExplorerLayout::Tree), tree_rev)
            .unwrap();
        let _ = draw_app_frame(&ctx, &mut app, vec![]);
        let tree_frame = draw_app_frame(&ctx, &mut app, vec![]);
        let b_tree_pos = find_text_center(&tree_frame, "b.md", 220.0);
        let tabs_before_middle = app.tabs().len();
        click_at(
            &ctx,
            &mut app,
            b_tree_pos,
            PointerButton::Middle,
            Modifiers::NONE,
        );
        assert_eq!(app.tabs().len(), tabs_before_middle + 1);

        // Shell tab & history shortcuts drive PortalShell's vertical tabs & history in Review.
        let _ = press_key(&ctx, &mut app, Key::Tab, ctrl);
        assert_eq!(app.tabs().active(), &expected_file_route);
        let _ = press_key(&ctx, &mut app, Key::Tab, ctrl | Modifiers::SHIFT);
        assert_eq!(app.tabs().active(), &reader_route);
        let _ = press_key(&ctx, &mut app, Key::Tab, ctrl);
        assert_eq!(app.tabs().active(), &expected_file_route);
        let tabs_before_close = app.tabs().len();
        let _ = press_key(&ctx, &mut app, Key::W, ctrl);
        assert_eq!(app.tabs().len(), tabs_before_close - 1);

        // Return to Reader tab: plain click switches file in-place; Alt+Left/Right navigate history.
        let reader_index = app
            .tabs()
            .iter()
            .find_map(|(i, tab, _)| (tab.target() == &reader_route).then_some(i))
            .expect("Reader tab still open");
        app.tabs_mut().select(reader_index);
        app.sync_active_tab_session();
        let _ = draw_app_frame(&ctx, &mut app, vec![]);
        let tabs_before_plain = app.tabs().len();
        let plain_frame = draw_app_frame(&ctx, &mut app, vec![]);
        let a_pos = find_text_center(&plain_frame, "a.md", 220.0);
        click_at(
            &ctx,
            &mut app,
            a_pos,
            PointerButton::Primary,
            Modifiers::NONE,
        );
        assert_eq!(app.tabs().len(), tabs_before_plain);
        assert_eq!(
            app.active
                .as_ref()
                .unwrap()
                .state
                .view
                .selected_file
                .as_ref()
                .map(RepoRelativePath::as_str),
            Some("a.md")
        );
        let _ = press_key(&ctx, &mut app, Key::ArrowLeft, Modifiers::ALT);
        assert_eq!(app.tabs().active(), &change_tree);
        let _ = press_key(&ctx, &mut app, Key::ArrowRight, Modifiers::ALT);
        assert_eq!(app.tabs().active(), &reader_route);
    }
}
