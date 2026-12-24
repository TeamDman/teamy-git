use super::BrowseAction;
use super::CheckAction;
use super::ChoiceRequest;
use super::CloseAction;
use super::CompareAction;
use super::DefinitionAction;
use super::ExportAction;
use super::LauncherOptions;
use super::LinkAction;
use super::MethodAction;
use super::PreviewAction;
use super::ReviewAction;
use super::RevisionPickerRequest;
use super::SearchAction;
use super::ShellRailsUpdate;
use crate::domain::ChoiceAction;
use crate::domain::SessionId;
use crate::domain::ViewId;
use crate::operations::ExplorerPage;
use facet::Facet;
use std::time::Duration;

#[derive(Clone, Debug, Facet, PartialEq, Eq)]
#[facet(rename_all = "kebab-case")]
#[repr(u8)]
pub enum WindowRpcRequest {
    Show,
    ExplorerRows(ExplorerPage),
    Commands {
        query: Option<String>,
    },
    Reload,
    Definition(DefinitionAction),
    Checks(CheckAction),
    Methods(MethodAction),
    Compare(CompareAction),
    Search(SearchAction),
    Links(LinkAction),
    Export(ExportAction),
    Preview(PreviewAction),
    Browse(BrowseAction),
    Close(CloseAction),
    Capture,
    CaptureWithoutTooltips,
    Submit,
    CancelBatch,
    CancelClass,
    Resize {
        width: u16,
        height: u16,
    },
    Rails(ShellRailsUpdate),
    Attach {
        session_id: SessionId,
        view_id: Option<ViewId>,
    },
    Launcher(LauncherOptions),
    Revisions(RevisionPickerRequest),
    Choices(ChoiceRequest),
    LauncherBatch(LauncherOptions),
    LauncherJarBatch(LauncherOptions),
    Review(ReviewAction),
}

impl WindowRpcRequest {
    /// A direct command takes the place of a palette selection.
    #[must_use]
    pub const fn keeps_palette_open(&self) -> bool {
        matches!(
            self,
            Self::Show
                | Self::ExplorerRows(_)
                | Self::Capture
                | Self::CaptureWithoutTooltips
                | Self::Resize { .. }
                | Self::Rails(_)
                | Self::Commands { .. }
        )
    }

    pub(super) const fn timeout(&self) -> Duration {
        match self {
            // Reading a large folder pair or fetching a PR can outlast a normal RPC.
            Self::Submit
            | Self::Choices(ChoiceRequest {
                action: ChoiceAction::Open | ChoiceAction::Choose,
                ..
            }) => Duration::from_secs(300),
            Self::Definition(DefinitionAction::Rank)
            | Self::Checks(_)
            | Self::Compare(_)
            | Self::Browse(_)
            | Self::Preview(_)
            | Self::Links(_)
            | Self::Export(_)
            | Self::Search(_) => Duration::from_secs(55),
            _ => Duration::from_secs(30),
        }
    }
}
