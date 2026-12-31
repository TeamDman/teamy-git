use super::clean;
use super::picker::Picker;
use super::state::Activity;
use super::state::Screen;
use ratatui::Frame;
use ratatui::layout::Rect;
use ratatui::style::Color;
use ratatui::style::Modifier;
use ratatui::style::Style;
use ratatui::text::Line;
use ratatui::text::Span;
use ratatui::widgets::Paragraph;
use teamy_git_github::stars::StarProgress;
use unicode_width::UnicodeWidthChar;
use unicode_width::UnicodeWidthStr;

fn accent() -> Style {
    Style::new().fg(Color::Cyan).add_modifier(Modifier::BOLD)
}

fn line(frame: &mut Frame<'_>, index: u16, value: impl Into<Line<'static>>) {
    let area = frame.area();
    if index < area.height {
        frame.render_widget(
            Paragraph::new(value.into()),
            Rect::new(area.x, area.y + index, area.width, 1),
        );
    }
}

fn progress(p: &StarProgress) -> String {
    if p.requests == 0 {
        return "Checking GitHub…".to_owned();
    }
    let pages = p.pages.map_or_else(|| "?".to_owned(), |n| n.to_string());
    let phase = if p.verifying {
        format!("Verifying {}/{pages}", p.verified)
    } else if p.incremental {
        format!("Recent   Page {}", p.page)
    } else {
        format!("Page {}/{pages}", p.page)
    };
    let total = p.total.map_or_else(
        || {
            p.upper_bound()
                .map_or_else(|| "?".to_owned(), |n| format!("≤{n}"))
        },
        |n| n.to_string(),
    );
    let requests = p.requests;
    let unit = if requests == 1 { "request" } else { "requests" };
    if p.incremental {
        format!("{phase}   {requests} {unit}   {} stars read", p.stars)
    } else {
        format!("{phase}   {requests} {unit}   {}/{total} stars", p.stars)
    }
}

fn header(view: &Screen, width: usize) -> Line<'static> {
    let mut spans = Vec::new();
    let compact = width < 65;
    if view.provisional {
        spans.push(Span::styled(
            "Unverified   ",
            Style::new().fg(Color::Yellow),
        ));
    } else if !compact {
        spans.push(Span::styled("GitHub stars   ", accent()));
    }
    let mut counts = String::new();
    if let Activity::Waiting(wait) = &view.state {
        let stars = view.progress.total.unwrap_or(view.progress.stars);
        if compact {
            counts = format!("   {}p   {stars} stars", wait.pages);
        } else {
            counts = format!("   {} pages   {stars} stars", wait.pages);
        }
    } else if let Some(total) = view.saved {
        counts = format!("   {total} saved");
    }
    let prefix_width: usize = spans.iter().map(Span::width).sum();
    let remaining = width.saturating_sub(prefix_width + counts.width() + 1);
    // Logins contain only ASCII. Keep quota and coverage visible even if
    // a long login would otherwise consume the whole status line.
    let user = if view.user.len() > remaining {
        format!("{}…", &view.user[..remaining.saturating_sub(1)])
    } else {
        view.user.clone()
    };
    spans.push(Span::styled(format!("@{user}"), accent()));
    spans.push(Span::raw(counts));
    if let Some(picker) = &view.picker {
        if view.filter.is_some() {
            spans.push(Span::raw("   Filtered"));
        }
        if view.saved.is_some() || view.provisional {
            let matches = if picker.matching && picker.count() == 0 {
                "   Searching…".to_owned()
            } else {
                format!("   {}/{} matches", picker.count(), picker.rows)
            };
            spans.push(Span::raw(matches));
        }
    }
    Line::from(spans)
}

fn loading(view: &Screen, tick: usize, width: usize) -> Line<'static> {
    let p = &view.progress;
    let spinner = ["⠋", "⠙", "⠹", "⠸", "⠼", "⠴", "⠦", "⠧", "⠇", "⠏"][tick % 10];
    let mut label = progress(p);
    if width < label.width() + 2 {
        label = label
            .replace("   ", " ")
            .replace(" requests", " req")
            .replace(" request", " req")
            .replace("Verifying", "Check");
    }
    let room = width.saturating_sub(label.width() + 4).min(20);
    let mut spans = vec![
        Span::styled(format!("{spinner} "), accent()),
        Span::raw(label),
    ];
    let counts = if p.verifying {
        p.pages.map(|n| (p.verified as usize, n as usize))
    } else {
        p.total
            .or_else(|| p.upper_bound())
            .map(|total| (p.stars, total))
    };
    if let Some((done, total)) = counts
        && total > 0
        && room >= 8
    {
        let filled = done.min(total).saturating_mul(room) / total;
        spans.push(Span::raw("  "));
        spans.push(Span::styled("━".repeat(filled), accent()));
        spans.push(Span::styled(
            "─".repeat(room - filled),
            Style::new().add_modifier(Modifier::DIM),
        ));
    }
    Line::from(spans)
}

fn status(view: &Screen, tick: usize, width: usize) -> Line<'static> {
    match &view.state {
        Activity::Ready(text) => Line::styled(text.clone(), Style::new().fg(Color::Green)),
        Activity::Failed(error) => Line::styled(error.clone(), Style::new().fg(Color::Yellow)),
        Activity::Loading => loading(view, tick, width),
        Activity::Waiting(wait) => {
            let left = wait.time_left().as_millis().div_ceil(1000);
            if width < 64 {
                return Line::styled(
                    format!(
                        "Quota reset in {}:{:02}   {} req",
                        left / 60,
                        left % 60,
                        wait.requests
                    ),
                    Style::new().fg(Color::Yellow),
                );
            }
            let action = if wait.resume_until.is_some() {
                "verification"
            } else {
                "retry"
            };
            let remaining = wait
                .remaining
                .map_or_else(String::new, |n| format!("   {n} remaining"));
            Line::styled(
                format!(
                    "GitHub quota   {action} in {}:{:02}   {} requests{remaining}",
                    left / 60,
                    left % 60,
                    wait.requests
                ),
                Style::new().fg(Color::Yellow),
            )
        }
    }
}

fn search(frame: &mut Frame<'_>, picker: &Picker) {
    let area = frame.area();
    let prefix = "Find  ";
    let available = usize::from(area.width).saturating_sub(prefix.len() + 1);
    let mut query = picker.query.as_str();
    let mut width = query.width();
    while width > available {
        let Some(first) = query.chars().next() else {
            break;
        };
        width = width.saturating_sub(first.width().unwrap_or(0));
        query = &query[first.len_utf8()..];
    }
    let text = if picker.query.is_empty() {
        Span::styled(
            "repository, topic, language or description",
            Style::new().add_modifier(Modifier::DIM),
        )
    } else {
        Span::raw(query.to_owned())
    };
    line(
        frame,
        2,
        Line::from(vec![Span::styled(prefix, accent()), text]),
    );
    if area.height > 3 && usize::from(area.width) > prefix.len() {
        let x = u16::try_from(prefix.len() + width)
            .unwrap_or_default()
            .min(area.width - 1);
        frame.set_cursor_position((area.x + x, area.y + 2));
    }
}

pub(super) fn page_size(height: u16) -> u16 {
    height.saturating_sub(if height >= 8 { 6 } else { 4 })
}

fn results(frame: &mut Frame<'_>, picker: &Picker, empty: &str) {
    let area = frame.area();
    let visible = page_size(area.height);
    if visible == 0 {
        return;
    }
    if picker.count() == 0 {
        line(
            frame,
            3,
            if picker.matching {
                "Searching…".to_owned()
            } else {
                empty.to_owned()
            },
        );
        return;
    }
    let size = u32::from(visible);
    let first = picker
        .selected
        .saturating_sub(size / 2)
        .min(picker.count().saturating_sub(size));
    for offset in 0..visible {
        let index = first + u32::from(offset);
        let Some(row) = picker.at(index) else { break };
        let selected = index == picker.selected;
        let mut spans = vec![Span::raw(if selected { "› " } else { "  " })];
        if area.width >= 67 {
            spans.push(Span::raw(format!("{:.10}  ", row.starred_at.to_string())));
        }
        spans.push(Span::styled(
            row.full_name.clone(),
            Style::new().add_modifier(Modifier::BOLD),
        ));
        if let Some(lang) = &row.language {
            spans.push(Span::raw(format!("  ·  {}", clean(lang))));
        }
        if area.width >= 84
            && let Some(text) = &row.description
        {
            spans.push(Span::raw(format!("  {}", clean(text))));
        }
        let mut result = Line::from(spans);
        if selected {
            result = result.style(Style::new().add_modifier(Modifier::REVERSED));
        }
        line(frame, 3 + offset, result);
    }
    if area.height >= 8
        && let Some(row) = picker.current()
    {
        line(
            frame,
            area.height - 3,
            Line::styled(row.url.clone(), accent()),
        );
        let detail = row
            .description
            .as_deref()
            .map_or_else(|| clean(&row.topics.join("  ")), clean);
        line(frame, area.height - 2, detail);
    }
}

pub(super) fn draw(frame: &mut Frame<'_>, view: &Screen, tick: usize) {
    let height = frame.area().height;
    if height == 0 {
        return;
    }
    let width = usize::from(frame.area().width);
    line(frame, 0, header(view, width));
    line(frame, 1, status(view, tick, width));
    if height < 3 {
        return;
    }
    if let Some(picker) = &view.picker {
        if height >= 4 {
            search(frame, picker);
        }
        let empty = if matches!(view.state, Activity::Waiting(_))
            && view.saved.is_none()
            && !view.provisional
        {
            "Waiting for GitHub quota to finish the refresh."
        } else if view.active() && view.saved.is_none() && !view.provisional {
            "Loading stars…"
        } else if matches!(view.state, Activity::Failed(_)) && view.saved.is_none() {
            "Unable to load stars. Press Ctrl+R to retry."
        } else {
            "No matches. Ctrl+U clears the search."
        };
        results(frame, picker, empty);
        let refresh = if view.offline {
            "Offline"
        } else if view.active() {
            "Updating…"
        } else {
            "Ctrl+R refresh"
        };
        let hint = if frame.area().width < 64 {
            format!("{refresh}  Enter URL  Esc close")
        } else {
            format!("{refresh}   ↑↓ move   Enter print URL   Ctrl+U clear   Esc close")
        };
        line(frame, height - 1, Line::styled(hint, accent()));
    } else {
        line(frame, height - 1, "Esc cancel   Ctrl+C stop");
    }
}
