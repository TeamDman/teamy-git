use super::clean;
use super::picker::Picker;
use teamy_git_github::stars::QuotaWait;
use teamy_git_github::stars::RefreshReceipt;
use teamy_git_github::stars::StarEvent;
use teamy_git_github::stars::StarList;
use teamy_git_github::stars::StarProgress;
use teamy_git_github::stars::StarTime;

#[derive(Debug)]
pub(super) enum Activity {
    Loading,
    Waiting(QuotaWait),
    Ready(String),
    Failed(String),
}

pub(super) struct Screen {
    pub user: String,
    pub picker: Option<Picker>,
    pub progress: StarProgress,
    pub state: Activity,
    pub saved: Option<usize>,
    pub provisional: bool,
    pub filter: Option<StarTime>,
    pub offline: bool,
    pub prior_requests: u32,
}

impl Screen {
    pub fn new(user: String, browse: bool, offline: bool, filter: Option<StarTime>) -> Self {
        Self {
            user,
            picker: browse.then(Picker::new),
            progress: StarProgress::default(),
            state: Activity::Loading,
            saved: None,
            provisional: false,
            filter,
            offline,
            prior_requests: 0,
        }
    }

    pub fn load(&mut self, list: StarList) {
        self.saved = Some(list.refresh.stored);
        self.provisional = false;
        if let Some(picker) = &mut self.picker {
            picker.replace(list.records);
        }
        if self.offline {
            self.state = Activity::Ready(format!("Offline   Saved {}", list.refresh.finished_at));
        }
    }

    pub fn begin(&mut self) {
        self.progress = StarProgress::default();
        self.prior_requests = 0;
        self.state = Activity::Loading;
    }

    pub fn update(&mut self, event: StarEvent) {
        match event {
            StarEvent::Progress(mut p) => {
                p.requests += self.prior_requests;
                self.progress = p;
                self.state = Activity::Loading;
            }
            StarEvent::Preview(mut records) => {
                if self.saved.is_none()
                    && let Some(picker) = &mut self.picker
                {
                    if let Some(since) = self.filter {
                        records.retain(|r| r.starred_at >= since);
                    }
                    picker.replace(records);
                    self.provisional = true;
                }
            }
            StarEvent::Waiting(wait) => {
                self.prior_requests = wait.requests;
                self.state = Activity::Waiting(wait);
            }
        }
    }

    pub fn failed(&mut self, message: &str) {
        if self.provisional
            && let Some(picker) = &mut self.picker
        {
            picker.replace(Vec::new());
            self.provisional = false;
        }
        self.state = Activity::Failed(clean(message));
    }

    pub fn ready(&mut self, receipt: &RefreshReceipt) {
        let requests = self.prior_requests + receipt.requests;
        let label = if requests == 1 { "request" } else { "requests" };
        let change = match self.saved {
            Some(old) if receipt.since.is_some() => {
                let added = receipt.stored.saturating_sub(old);
                if added == 0 {
                    "No new stars".to_owned()
                } else {
                    format!("+{added} new")
                }
            }
            _ => format!("{} verified", receipt.stored),
        };
        let quota = receipt
            .rate_remaining
            .map_or_else(String::new, |n| format!("   {n} remaining"));
        self.state = Activity::Ready(format!("{change}   {requests} {label}{quota}"));
    }

    pub fn active(&self) -> bool {
        matches!(self.state, Activity::Loading | Activity::Waiting(..))
    }
}
