use super::InlineTerminal;
use super::picker::Action;
use super::picker::Picker;
use super::render;
use super::state::Activity;
use super::state::Screen;
use crate::cli::output::CliOutput;
use crossterm::event;
use crossterm::event::Event;
use crossterm::event::KeyCode;
use crossterm::event::KeyEventKind;
use crossterm::event::KeyModifiers;
use eyre::Context;
use eyre::eyre;
use std::io::Stdout;
use std::time::Duration;
use teamy_cancellation::CancellationScope;
use teamy_git_github::stars::RefreshMode;
use teamy_git_github::stars::RefreshReceipt;
use teamy_git_github::stars::StarEvent;
use teamy_git_github::stars::StarList;
use teamy_git_github::stars::StarQuery;
use teamy_git_github::stars::StarStore;
use tokio::sync::mpsc;
use tokio::sync::mpsc::UnboundedReceiver;
use tokio::task::spawn_blocking;
use tokio::time::MissedTickBehavior;
use tokio::time::interval;
use tokio::time::sleep;

// These private messages belong only to the terminal/worker handshake.
enum Outcome {
    Exit(Action),
    Finished(eyre::Result<Box<Update>>),
}

struct Update {
    receipt: RefreshReceipt,
    snapshot: Option<StarList>,
}

impl Outcome {
    fn after_stop(action: Action, updated: eyre::Result<Box<Update>>, browse: bool) -> Self {
        // A cancel arriving just after atomic publication cannot undo it.
        // A standalone refresh must still report the commit to its caller.
        if !browse && updated.as_ref().is_ok_and(|u| u.receipt.status.committed()) {
            Self::Finished(updated)
        } else {
            Self::Exit(action)
        }
    }
}

pub(super) struct Session<'a> {
    pub ui: &'a mut InlineTerminal<Stdout>,
    pub screen: Screen,
    pub store: StarStore,
    pub query: StarQuery,
    pub mode: RefreshMode,
    pub max_pages: Option<u32>,
}

impl Session<'_> {
    pub async fn run(&mut self, cancel: &CancellationScope) -> eyre::Result<CliOutput> {
        let mut update = !self.screen.offline;
        loop {
            if update {
                self.screen.begin();
                let outcome = self.refresh(cancel).await?;
                cancel.bail_if_cancelled()?;
                match outcome {
                    Outcome::Exit(action) => return self.exit(action),
                    Outcome::Finished(result) if self.screen.picker.is_none() => {
                        return result.map(|r| {
                            CliOutput::star_refresh_after(r.receipt, self.screen.prior_requests)
                        });
                    }
                    Outcome::Finished(result) => self.finish(result),
                }
            }
            self.draw(0)?;
            loop {
                cancel.bail_if_cancelled()?;
                // Once search is settled the terminal thread can sleep in
                // the OS input wait. Keystrokes wake it immediately. The
                // timeout bounds cancellation latency for --stop-after.
                if !self.screen.picker.as_ref().is_some_and(Picker::pending)
                    && !event::poll(Duration::from_millis(150))?
                {
                    continue;
                }
                let (key, dirty) = self.input()?;
                if dirty {
                    self.draw(0)?;
                }
                match key {
                    Action::Refresh if !self.screen.offline => {
                        update = true;
                        break;
                    }
                    Action::Accept | Action::Close => return self.exit(key),
                    _ => {}
                }
                if self.screen.picker.as_ref().is_some_and(|p| p.matching) {
                    tokio::select! {
                        () = cancel.cancelled() => cancel.bail_if_cancelled()?,
                        () = sleep(Duration::from_millis(16)) => {}
                    }
                }
            }
        }
    }

    fn exit(&self, action: Action) -> eyre::Result<CliOutput> {
        if action == Action::Accept
            && let Some(row) = self.screen.picker.as_ref().and_then(|p| p.current())
        {
            return Ok(CliOutput::selected_star(row.clone()));
        }
        if self.screen.picker.is_none() {
            return Err(eyre!("Stars refresh cancelled"));
        }
        Ok(CliOutput::none())
    }

    fn finish(&mut self, result: eyre::Result<Box<Update>>) {
        match result {
            Ok(update) => {
                if let Some(list) = update.snapshot {
                    self.screen.ready(&update.receipt);
                    self.screen.load(list);
                } else {
                    self.screen.failed(
                        update
                            .receipt
                            .error
                            .as_deref()
                            .unwrap_or("Could not refresh stars"),
                    );
                }
            }
            Err(error) => self.screen.failed(&error.to_string()),
        }
    }

    // The worker has a linked cancellation scope and never owns terminal
    // handles. Keep HTTP, catalog validation and disk writes off the input
    // thread. On exit, cancel the worker and await its publication outcome.
    async fn refresh(&mut self, cancel: &CancellationScope) -> eyre::Result<Outcome> {
        self.draw(0)?;
        let (tx, mut rx) = mpsc::unbounded_channel();
        let store = self.store.clone().with_events(move |event| {
            let _ = tx.send(event);
        });
        let query = self.query.clone();
        let mode = self.mode;
        let max = self.max_pages;
        let (stop, work) = cancel.with_async_child_scope(move |scope| async move {
            let receipt = store.refresh_interactive(&query, max, mode, &scope).await?;
            let snapshot = if mode == RefreshMode::Update && receipt.status.committed() {
                scope.bail_if_cancelled()?;
                Some(
                    spawn_blocking(move || store.list(&query))
                        .await
                        .wrap_err("Could not join the stars reader")??,
                )
            } else {
                None
            };
            Ok::<_, eyre::Report>(Box::new(Update { receipt, snapshot }))
        });
        let mut task = tokio::spawn(work);
        let mut clock = interval(Duration::from_millis(32));
        clock.set_missed_tick_behavior(MissedTickBehavior::Skip);
        let mut tick = 0_usize;
        loop {
            tokio::select! {
                biased;
                result = &mut task => {
                    self.events(&mut rx);
                    return Ok(Outcome::Finished(result.wrap_err("The stars refresh worker failed")?));
                }
                _ = clock.tick() => {
                    tick = tick.wrapping_add(1);
                    let event = self.step(&mut rx,tick);
                    if !matches!(event, Ok(Action::None | Action::Refresh)) {
                        stop.request_cancel("Closing the stars viewport");
                        let updated = task.await.wrap_err("The stars refresh worker failed during shutdown")?;
                        return event.map(|key| Outcome::after_stop(key, updated, self.screen.picker.is_some()));
                    }
                }
            }
        }
    }

    fn step(&mut self, rx: &mut UnboundedReceiver<StarEvent>, tick: usize) -> eyre::Result<Action> {
        let changed = self.events(rx);
        let (key, dirty) = self.input()?;
        let cadence = if matches!(self.screen.state, Activity::Waiting(..)) {
            30
        } else {
            4
        };
        if dirty || changed || tick.is_multiple_of(cadence) {
            self.draw(tick / 4)?;
        }
        Ok(key)
    }

    fn events(&mut self, rx: &mut UnboundedReceiver<StarEvent>) -> bool {
        let mut changed = false;
        while let Ok(event) = rx.try_recv() {
            self.screen.update(event);
            changed = true;
        }
        changed
    }

    fn draw(&mut self, tick: usize) -> eyre::Result<()> {
        let screen = &self.screen;
        self.ui
            .terminal_mut()
            .ok_or_else(|| eyre!("Inline terminal closed"))?
            .draw(|frame| render::draw(frame, screen, tick))?;
        Ok(())
    }

    fn input(&mut self) -> eyre::Result<(Action, bool)> {
        let height = self
            .ui
            .terminal_mut()
            .ok_or_else(|| eyre!("Inline terminal closed"))?
            .get_frame()
            .area()
            .height;
        let step = u32::from(render::page_size(height).max(1));
        let mut dirty = false;
        let mut action = Action::None;
        for _ in 0..64 {
            if !event::poll(Duration::ZERO)? {
                break;
            }
            match event::read()? {
                Event::Key(key) => {
                    if let Some(picker) = &mut self.screen.picker {
                        let before = (picker.selected, picker.query.len());
                        action = picker.key(key, step);
                        dirty |= before != (picker.selected, picker.query.len());
                    } else if key.kind != KeyEventKind::Release
                        && (key.code == KeyCode::Esc
                            || (matches!(key.code, KeyCode::Char('c' | 'C'))
                                && key.modifiers.contains(KeyModifiers::CONTROL)))
                    {
                        action = Action::Close;
                    }
                }
                Event::Paste(text) => {
                    if let Some(picker) = &mut self.screen.picker {
                        let old = picker.query.len();
                        picker.insert(&text);
                        dirty |= picker.query.len() != old;
                    }
                }
                Event::Resize(_, _) => dirty = true,
                _ => {}
            }
            if action != Action::None {
                break;
            }
        }
        if let Some(picker) = &mut self.screen.picker {
            dirty |= picker.tick();
            action = picker.resolve(action);
        }
        Ok((action, dirty))
    }
}

#[cfg(test)]
mod tests {
    use super::Action;
    use super::CliOutput;
    use super::Outcome;
    use super::RefreshReceipt;
    use super::Update;
    use teamy_cancellation::CancellationToken;

    fn committed() -> Box<Update> {
        let receipt: RefreshReceipt = facet_json::from_str(
            r#"{
            "host":"api.github.com","user":"test-account","status":"complete",
            "started_at":"2026-12-04T00:00:00Z","finished_at":"2026-12-04T00:00:05Z",
            "since":null,"pages":48,"requests":48,"required_requests":48,
            "resumed_pages":48,"resume_until":null,"rechecked_pages":48,"duplicates":0,
            "observed":4761,"stored":4761,"removed":1,"newest_starred_at":"2026-12-03T00:00:00Z",
            "last_complete_at":"2026-12-04T00:00:05Z","http_status":200,
            "rate_limit":60,"rate_remaining":12,"rate_reset_unix":null,
            "retry_after_seconds":null,"error":null
        }"#,
        )
        .unwrap();
        Box::new(Update {
            receipt,
            snapshot: None,
        })
    }

    #[test]
    fn a_late_cancel_preserves_the_real_commit_and_total_but_keeps_browser_output_clean() {
        let Outcome::Finished(Ok(update)) =
            Outcome::after_stop(Action::Close, Ok(committed()), false)
        else {
            panic!("A published refresh must still be reported");
        };
        let mut text = Vec::new();
        CancellationToken::new()
            .with_scope(|scope| {
                CliOutput::star_refresh_after(update.receipt.clone(), 48)
                    .emit_to(&mut text, None, true, &scope)
            })
            .unwrap();
        let text = String::from_utf8(text).unwrap();
        assert!(
            text.contains("96 requests")
                && text.contains("48 before waiting")
                && text.contains("4761 stored"),
            "{text}"
        );
        let mut json = Vec::new();
        CancellationToken::new()
            .with_scope(|scope| {
                CliOutput::star_refresh_after(update.receipt.clone(), 48)
                    .emit_to(&mut json, None, false, &scope)
            })
            .unwrap();
        let wire: RefreshReceipt = facet_json::from_slice(&json).unwrap();
        assert_eq!(wire, update.receipt);
        assert_eq!(wire.requests, 48);
        assert!(matches!(
            Outcome::after_stop(Action::Accept, Ok(committed()), true),
            Outcome::Exit(Action::Accept)
        ));
    }
}
