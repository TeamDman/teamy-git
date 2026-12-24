use super::BrowseAction;
use super::CheckAction;
use super::ChoiceRequest;
use super::CloseAction;
use super::CompareAction;
use super::CurrentUserSecurity;
use super::DefinitionAction;
use super::EditorAction;
use super::ExportAction;
use super::FindAction;
use super::LauncherOptions;
use super::LinkAction;
use super::LiveWindowSnapshot;
use super::MethodAction;
use super::PreviewAction;
use super::ReviewAction;
use super::RevisionPickerRequest;
use super::SearchAction;
use super::ShellRailsUpdate;
use super::WINDOW_IPC_PROTOCOL_VERSION;
use super::WindowCaptureReport;
use super::WindowIpcCodec as Codec;
use super::WindowIpcError as Error;
use super::WindowListReport;
use super::WindowRendezvous;
use super::WindowRpcEnvelope;
use super::WindowRpcErrorKind as Kind;
use super::WindowRpcRequest as Request;
use super::WindowRpcResponse as Response;
use crate::domain::ClassSelection;
use crate::domain::DiffUpdate;
use crate::domain::ExplorerAction;
use crate::domain::ExplorerFocus;
use crate::domain::FileFilter;
use crate::domain::LayoutUpdate;
use crate::domain::RenderMode;
use crate::domain::RepoRelativePath;
use crate::domain::ReviewStatus;
use crate::domain::Revision;
use crate::domain::SessionId;
use crate::domain::SourceTarget;
use crate::domain::StateProvenance;
use crate::domain::TabAction;
use crate::domain::ViewId;
use crate::domain::WindowId;
use crate::operations::ExplorerPage;
use crate::operations::ExplorerRowsReport;
use crate::paths::AppHome;
use sha2::Digest;
use sha2::Sha256;
use std::fs::OpenOptions;
use std::fs::{self};
use std::io::Write;
use std::io::{self};
use std::path::Path;
use std::path::PathBuf;
use std::time::Duration;
#[cfg(windows)]
use tokio::net::windows::named_pipe::NamedPipeClient;
use tokio::time::timeout;

#[derive(Clone, Debug)]
pub struct WindowIpcClient {
    app_home: AppHome,
}
impl WindowIpcClient {
    #[must_use]
    pub fn new(app_home: AppHome) -> Self {
        Self { app_home }
    }
    #[must_use]
    pub fn windows_dir(&self) -> PathBuf {
        self.app_home.join("runtime/windows")
    }
    /// # Errors
    /// Returns directory enumeration errors. Unresponsive windows are omitted.
    pub async fn list_windows(&self) -> Result<WindowListReport, Error> {
        let dir = self.windows_dir();
        let mut windows = Vec::new();
        let entries = match fs::read_dir(&dir) {
            Ok(entries) => entries,
            Err(e) if e.kind() == io::ErrorKind::NotFound => {
                return Ok(WindowListReport { windows });
            }
            Err(e) => return Err(Error::io(&dir, e)),
        };
        for entry in entries {
            let path = entry.map_err(|e| Error::io(&dir, e))?.path();
            if path.extension().is_none_or(|ext| ext != "json") {
                continue;
            }
            let Some(id) = path
                .file_stem()
                .and_then(|s| s.to_str())
                .and_then(|s| WindowId::parse(s).ok())
            else {
                continue;
            };
            match timeout(Duration::from_secs(2), self.show_window(&id)).await {
                Ok(Ok(snapshot)) => windows.push(snapshot.into()),
                Ok(Err(Error::WindowNotFoundOrStale { .. })) => {
                    tracing::debug!(window_id = %id, "stale window registration");
                }
                Ok(Err(error)) => {
                    tracing::warn!(window_id = %id, %error, "could not inspect registered window");
                }
                Err(error) => {
                    tracing::warn!(window_id = %id, %error, "registered window did not answer");
                }
            }
        }
        let mut report = WindowListReport { windows };
        report.windows.sort_by(|a, b| a.window_id.cmp(&b.window_id));
        Ok(report)
    }
    /// # Errors
    /// Fails if the target is stale, communication fails or the window rejects the request.
    pub async fn show_window(&self, window_id: &WindowId) -> Result<LiveWindowSnapshot, Error> {
        self.snapshot(window_id, Request::Show).await
    }
    /// Open the palette with a query, or pass None to dismiss it.
    /// # Errors
    /// Returns input validation, window state and communication errors.
    pub async fn commands(
        &self,
        window_id: &WindowId,
        query: Option<String>,
    ) -> Result<LiveWindowSnapshot, Error> {
        self.snapshot(window_id, Request::Commands { query }).await
    }
    /// # Errors
    /// Fails if the window cannot reload its current state.
    pub async fn reload(&self, window_id: &WindowId) -> Result<LiveWindowSnapshot, Error> {
        self.snapshot(window_id, Request::Reload).await
    }
    /// # Errors
    /// Fails if the window is unavailable, the size is invalid, or the OS refuses it.
    pub async fn resize(
        &self,
        window_id: &WindowId,
        width: u16,
        height: u16,
    ) -> Result<LiveWindowSnapshot, Error> {
        self.snapshot(window_id, Request::Resize { width, height })
            .await
    }
    /// # Errors
    /// Fails if the window is unavailable or refuses the rail update.
    pub async fn set_rails(
        &self,
        window_id: &WindowId,
        update: ShellRailsUpdate,
    ) -> Result<LiveWindowSnapshot, Error> {
        self.snapshot(window_id, Request::Rails(update)).await
    }
    /// # Errors
    /// Requires the launcher form and reports validation or loading errors.
    pub async fn submit(&self, window_id: &WindowId) -> Result<LiveWindowSnapshot, Error> {
        self.snapshot(window_id, Request::Submit).await
    }
    /// # Errors
    /// Requires a folder batch or JAR comparison that has not begun saving reviews.
    pub async fn cancel_batch(&self, window_id: &WindowId) -> Result<LiveWindowSnapshot, Error> {
        self.snapshot(window_id, Request::CancelBatch).await
    }
    /// # Errors
    /// Returns session loading, unsaved draft or live window errors.
    pub async fn attach(
        &self,
        window_id: &WindowId,
        session_id: SessionId,
        view_id: Option<ViewId>,
    ) -> Result<LiveWindowSnapshot, Error> {
        self.snapshot(
            window_id,
            Request::Attach {
                session_id,
                view_id,
            },
        )
        .await
    }
    /// # Errors
    /// Returns unsaved draft or live window errors.
    pub async fn launcher(&self, window_id: &WindowId) -> Result<LiveWindowSnapshot, Error> {
        self.configure_launcher(window_id, LauncherOptions::default())
            .await
    }
    /// # Errors
    /// Returns invalid selections, folder and IPC errors.
    pub async fn choices(
        &self,
        window_id: &WindowId,
        request: ChoiceRequest,
    ) -> Result<LiveWindowSnapshot, Error> {
        self.snapshot(window_id, Request::Choices(request)).await
    }

    /// # Errors
    /// Returns invalid choices, history and IPC errors.
    pub async fn revisions(
        &self,
        window_id: &WindowId,
        request: RevisionPickerRequest,
    ) -> Result<LiveWindowSnapshot, Error> {
        self.snapshot(window_id, Request::Revisions(request)).await
    }
    /// # Errors
    /// Returns picker, unsaved editor or IPC errors.
    pub async fn configure_launcher(
        &self,
        window_id: &WindowId,
        options: LauncherOptions,
    ) -> Result<LiveWindowSnapshot, Error> {
        // Old launchers could silently ignore an unknown selection field
        // and compare the entire parent folders. Make the request distinct.
        let request = if options.all_jars {
            Request::LauncherJarBatch(options)
        } else if options.all_sources || !options.batch.is_empty() {
            Request::LauncherBatch(options)
        } else {
            Request::Launcher(options)
        };
        self.snapshot(window_id, request).await
    }
    /// # Errors
    /// Fails if the target is stale, communication fails or the window rejects the request.
    pub async fn step(
        &self,
        window_id: &WindowId,
        forward: bool,
        expected_view_revision: Revision,
    ) -> Result<LiveWindowSnapshot, Error> {
        self.snapshot(
            window_id,
            Request::Review(ReviewAction::Step {
                forward,
                expected_view_revision,
            }),
        )
        .await
    }
    /// # Errors
    /// Fails if the target is stale, communication fails or the window rejects the request.
    pub async fn select_file(
        &self,
        window_id: &WindowId,
        path: RepoRelativePath,
        expected_view_revision: Revision,
    ) -> Result<LiveWindowSnapshot, Error> {
        self.snapshot(
            window_id,
            Request::Review(ReviewAction::SelectFile {
                path,
                expected_view_revision,
            }),
        )
        .await
    }
    /// # Errors
    /// Fails if the target is stale, communication fails or the window rejects the request.
    pub async fn set_layout(
        &self,
        window_id: &WindowId,
        update: LayoutUpdate,
        expected_view_revision: Revision,
    ) -> Result<LiveWindowSnapshot, Error> {
        self.snapshot(
            window_id,
            Request::Review(ReviewAction::SetLayout {
                update,
                expected_view_revision,
            }),
        )
        .await
    }
    /// # Errors
    /// Fails on a stale view, a rejected change or a transport failure.
    pub async fn set_diff(
        &self,
        window_id: &WindowId,
        update: DiffUpdate,
        expected_view_revision: Revision,
    ) -> Result<LiveWindowSnapshot, Error> {
        self.snapshot(
            window_id,
            Request::Review(ReviewAction::SetDiff {
                update,
                expected_view_revision,
            }),
        )
        .await
    }
    /// # Errors
    /// Fails if the window or requested context is unavailable.
    pub async fn expand_diff(
        &self,
        window_id: &WindowId,
        head_line: usize,
    ) -> Result<LiveWindowSnapshot, Error> {
        self.snapshot(
            window_id,
            Request::Review(ReviewAction::ExpandDiff { head_line }),
        )
        .await
    }
    /// # Errors
    /// Fails if the target is stale, communication fails or the window rejects the request.
    pub async fn configure_explorer(
        &self,
        window_id: &WindowId,
        action: ExplorerAction,
        expected_view_revision: Revision,
    ) -> Result<LiveWindowSnapshot, Error> {
        if let ExplorerAction::Visibility(visible) = action {
            return self
                .set_explorer_visible(window_id, visible, expected_view_revision)
                .await;
        }
        self.snapshot(
            window_id,
            Request::Review(ReviewAction::Explorer {
                action,
                expected_view_revision,
            }),
        )
        .await
    }
    /// # Errors
    /// Fails if the target is stale, communication fails or the window rejects the request.
    pub async fn set_explorer_visible(
        &self,
        window_id: &WindowId,
        visible: bool,
        expected_view_revision: Revision,
    ) -> Result<LiveWindowSnapshot, Error> {
        self.snapshot(
            window_id,
            Request::Review(ReviewAction::SetExplorerVisible {
                visible,
                expected_view_revision,
            }),
        )
        .await
    }
    /// # Errors
    /// Fails if the target is stale, communication fails or the window rejects the request.
    pub async fn close(
        &self,
        window_id: &WindowId,
        action: CloseAction,
    ) -> Result<LiveWindowSnapshot, Error> {
        self.snapshot(window_id, Request::Close(action)).await
    }
    /// # Errors
    /// Fails if the target is stale, communication fails or the window rejects the request.
    pub async fn editor(
        &self,
        window_id: &WindowId,
        action: EditorAction,
    ) -> Result<LiveWindowSnapshot, Error> {
        self.snapshot(window_id, Request::Review(ReviewAction::Editor(action)))
            .await
    }
    /// # Errors
    /// Fails if the target is stale, communication fails or the window rejects the request.
    pub async fn mark(
        &self,
        window_id: &WindowId,
        paths: Vec<RepoRelativePath>,
        status: ReviewStatus,
        expected_session_revision: Revision,
    ) -> Result<LiveWindowSnapshot, Error> {
        self.snapshot(
            window_id,
            Request::Review(ReviewAction::Mark {
                paths,
                status,
                expected_session_revision,
            }),
        )
        .await
    }
    /// # Errors
    /// Fails if the target is stale, communication fails or the window rejects the request.
    pub async fn compare(
        &self,
        window_id: &WindowId,
        action: CompareAction,
    ) -> Result<LiveWindowSnapshot, Error> {
        self.snapshot(window_id, Request::Compare(action)).await
    }
    /// # Errors
    /// Fails if the target is stale, communication fails or the window rejects the request.
    pub async fn browse(
        &self,
        window_id: &WindowId,
        action: BrowseAction,
    ) -> Result<LiveWindowSnapshot, Error> {
        self.snapshot(window_id, Request::Browse(action)).await
    }
    /// # Errors
    /// Fails on a stale window, a transport failure or a rejected preview request.
    pub async fn preview(
        &self,
        window_id: &WindowId,
        action: PreviewAction,
    ) -> Result<LiveWindowSnapshot, Error> {
        self.snapshot(window_id, Request::Preview(action)).await
    }
    /// # Errors
    /// Fails on a stale window, a transport failure or a rejected link request.
    pub async fn links(
        &self,
        window_id: &WindowId,
        action: LinkAction,
    ) -> Result<LiveWindowSnapshot, Error> {
        self.snapshot(window_id, Request::Links(action)).await
    }

    /// # Errors
    /// Fails on a stale window, a transport failure or rejected export.
    pub async fn export(
        &self,
        window_id: &WindowId,
        action: ExportAction,
    ) -> Result<LiveWindowSnapshot, Error> {
        self.snapshot(window_id, Request::Export(action)).await
    }

    /// # Errors
    /// Fails on a stale window, a transport failure or rejected search.
    pub async fn search(
        &self,
        window_id: &WindowId,
        action: SearchAction,
    ) -> Result<LiveWindowSnapshot, Error> {
        self.snapshot(window_id, Request::Search(action)).await
    }
    /// # Errors
    /// Fails if the target is stale, communication fails or the check request is invalid.
    pub async fn checks(
        &self,
        window_id: &WindowId,
        action: CheckAction,
    ) -> Result<LiveWindowSnapshot, Error> {
        self.snapshot(window_id, Request::Checks(action)).await
    }
    /// # Errors
    /// Fails if the target is stale, communication fails or the window rejects the request.
    pub async fn definition(
        &self,
        window_id: &WindowId,
        action: DefinitionAction,
    ) -> Result<LiveWindowSnapshot, Error> {
        self.snapshot(window_id, Request::Definition(action)).await
    }
    /// # Errors
    /// Fails if the target is stale, communication fails or the window rejects the request.
    pub async fn navigate(
        &self,
        window_id: &WindowId,
        forward: bool,
        expected_view_revision: Revision,
    ) -> Result<LiveWindowSnapshot, Error> {
        self.snapshot(
            window_id,
            Request::Review(ReviewAction::Navigate {
                forward,
                expected_view_revision,
            }),
        )
        .await
    }
    /// # Errors
    /// Fails if the target is stale, communication fails or the window rejects the request.
    pub async fn find(
        &self,
        window_id: &WindowId,
        action: FindAction,
    ) -> Result<LiveWindowSnapshot, Error> {
        self.snapshot(window_id, Request::Review(ReviewAction::Find(action)))
            .await
    }
    /// # Errors
    /// Fails if the target is stale, communication fails or the jump is invalid.
    pub async fn jump(
        &self,
        window_id: &WindowId,
        target: SourceTarget,
    ) -> Result<LiveWindowSnapshot, Error> {
        self.snapshot(window_id, Request::Review(ReviewAction::Jump(target)))
            .await
    }
    /// Jump in source, or reveal the source beside a rendered document.
    /// # Errors
    /// Fails on a stale view, an invalid location or a transport failure.
    pub async fn reveal_source(
        &self,
        window_id: &WindowId,
        target: SourceTarget,
        expected_view_revision: Revision,
    ) -> Result<LiveWindowSnapshot, Error> {
        self.snapshot(
            window_id,
            Request::Review(ReviewAction::RevealSource {
                target,
                expected_view_revision,
            }),
        )
        .await
    }
    /// # Errors
    /// Returns a transport error or a rejected method selection.
    pub async fn methods(
        &self,
        window_id: &WindowId,
        action: MethodAction,
    ) -> Result<LiveWindowSnapshot, Error> {
        self.snapshot(window_id, Request::Methods(action)).await
    }

    /// # Errors
    /// Fails if the target is stale, communication fails or the window rejects the request.
    pub async fn cancel_class(&self, window_id: &WindowId) -> Result<LiveWindowSnapshot, Error> {
        self.snapshot(window_id, Request::CancelClass).await
    }
    /// # Errors
    /// Returns a validation, provider or window error.
    pub async fn select_class(
        &self,
        window_id: &WindowId,
        selection: ClassSelection,
        expected_view_revision: Revision,
    ) -> Result<LiveWindowSnapshot, Error> {
        self.snapshot(
            window_id,
            Request::Review(ReviewAction::Class {
                selection,
                expected_view_revision,
            }),
        )
        .await
    }
    /// # Errors
    /// Fails if the target is stale, communication fails or the window rejects the request.
    pub async fn set_filter(
        &self,
        window_id: &WindowId,
        filter: FileFilter,
    ) -> Result<LiveWindowSnapshot, Error> {
        self.snapshot(window_id, Request::Review(ReviewAction::Filter(filter)))
            .await
    }
    /// # Errors
    /// Fails if the target is stale, communication fails or the window rejects the request.
    pub async fn set_drafts_visible(
        &self,
        window_id: &WindowId,
        visible: bool,
        expected_view_revision: Revision,
    ) -> Result<LiveWindowSnapshot, Error> {
        self.snapshot(
            window_id,
            Request::Review(ReviewAction::SetDraftsVisible {
                visible,
                expected_view_revision,
            }),
        )
        .await
    }
    /// # Errors
    /// Fails if the target is stale, communication fails or the window rejects the request.
    pub async fn set_render_mode(
        &self,
        window_id: &WindowId,
        render_mode: RenderMode,
        expected_view_revision: Revision,
    ) -> Result<LiveWindowSnapshot, Error> {
        self.snapshot(
            window_id,
            Request::Review(ReviewAction::SetRenderMode {
                render_mode,
                expected_view_revision,
            }),
        )
        .await
    }
    /// # Errors
    /// Returns errors on unavailable tabs, revision conflicts or IPC failures.
    pub async fn tab(
        &self,
        id: &WindowId,
        action: TabAction,
        expected_view_revision: Revision,
    ) -> Result<LiveWindowSnapshot, Error> {
        self.snapshot(
            id,
            Request::Review(ReviewAction::Tab {
                action,
                expected_view_revision,
            }),
        )
        .await
    }
    /// Move keyboard focus without selecting a new file until opened.
    /// # Errors
    /// Rejects unavailable windows, stale view revisions and invalid rows.
    pub async fn focus_explorer(
        &self,
        id: &WindowId,
        focus: ExplorerFocus,
        expected_view_revision: Revision,
    ) -> Result<LiveWindowSnapshot, Error> {
        self.snapshot(
            id,
            Request::Review(ReviewAction::FocusExplorer {
                focus,
                expected_view_revision,
            }),
        )
        .await
    }

    /// Inspect the live, possibly filtered Explorer without opening a file.
    /// # Errors
    /// Returns invalid pages, missing reviews, transport and identity errors.
    pub async fn explorer_rows(
        &self,
        id: &WindowId,
        page: ExplorerPage,
    ) -> Result<ExplorerRowsReport, Error> {
        page.validate().map_err(|error| Error::InvalidInput {
            detail: error.to_string(),
        })?;
        match self.call(id, Request::ExplorerRows(page)).await? {
            Response::ExplorerRows { report, .. }
                if report.range == page.range
                    && report.offset == page.offset
                    && report.rows.len() <= page.limit =>
            {
                Ok(*report)
            }
            _ => Err(Error::transport("expected the requested Explorer page")),
        }
    }

    async fn snapshot(&self, id: &WindowId, request: Request) -> Result<LiveWindowSnapshot, Error> {
        match self.call(id, request).await? {
            Response::Snapshot(s) => Ok(s),
            _ => Err(Error::transport("expected snapshot")),
        }
    }
    /// # Errors
    /// Refuses existing outputs, invalid PNG data, IPC failures and file errors.
    pub async fn capture_window(
        &self,
        window_id: &WindowId,
        output_path: &Path,
    ) -> Result<WindowCaptureReport, Error> {
        self.capture(window_id, output_path, Request::Capture).await
    }

    /// Save the current frame excluding tooltip layers.
    /// # Errors
    /// Refuses existing outputs, invalid PNG data, IPC failures and file errors.
    pub async fn capture_window_without_tooltips(
        &self,
        window_id: &WindowId,
        output_path: &Path,
    ) -> Result<WindowCaptureReport, Error> {
        self.capture(window_id, output_path, Request::CaptureWithoutTooltips)
            .await
    }

    async fn capture(
        &self,
        window_id: &WindowId,
        output_path: &Path,
        request: Request,
    ) -> Result<WindowCaptureReport, Error> {
        let io_error = |e| Error::io(output_path, e);
        let exists = || Error::OutputAlreadyExists {
            path: output_path.display().to_string(),
        };
        if output_path.try_exists().map_err(io_error)? {
            return Err(exists());
        }
        let Response::Capture(payload) = self.call(window_id, request).await? else {
            return Err(Error::transport("expected capture"));
        };
        let bytes = payload.png_bytes;
        if !bytes.starts_with(b"\x89PNG\r\n\x1a\n") {
            return Err(Error::CaptureUnavailable {
                detail: "invalid PNG signature".into(),
            });
        }
        if let Some(parent) = output_path
            .parent()
            .filter(|parent| !parent.as_os_str().is_empty())
        {
            fs::create_dir_all(parent).map_err(|e| Error::io(parent, e))?;
        }
        let mut file = OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(output_path)
            .map_err(|e| {
                if e.kind() == io::ErrorKind::AlreadyExists {
                    exists()
                } else {
                    io_error(e)
                }
            })?;
        if let Err(e) = file.write_all(&bytes).and_then(|()| file.sync_all()) {
            drop(file);
            let _ = fs::remove_file(output_path);
            return Err(io_error(e));
        }
        let s = payload.snapshot;
        Ok(WindowCaptureReport {
            display: s.display,
            window_id: s.window_id,
            state: s.state,
            provenance: s.provenance,
            width_px: s.viewport_width_px,
            height_px: s.viewport_height_px,
            pixels_per_point: s.pixels_per_point,
            output_path: output_path.display().to_string(),
            sha256: format!("{:x}", Sha256::digest(&bytes)),
            byte_len: bytes.len(),
        })
    }

    #[cfg(windows)]
    async fn connect(name: &str) -> io::Result<NamedPipeClient> {
        use tokio::net::windows::named_pipe::ClientOptions;
        use tokio::time::Instant;
        use tokio::time::sleep;
        use windows::Win32::Foundation::ERROR_PIPE_BUSY;
        let start = Instant::now();
        loop {
            match ClientOptions::new().open(name) {
                Err(e)
                    if e.raw_os_error() == i32::try_from(ERROR_PIPE_BUSY.0).ok()
                        && start.elapsed() < Duration::from_secs(1) =>
                {
                    sleep(Duration::from_millis(20)).await;
                }
                result => return result,
            }
        }
    }
    fn marker(&self, id: &WindowId) -> Result<WindowRendezvous, Error> {
        WindowId::parse(id.as_str()).map_err(|e| Error::InvalidInput {
            detail: e.to_string(),
        })?;
        let dir = self.windows_dir();
        let path = dir.join(format!("{id}.json"));
        let stale = || Error::WindowNotFoundOrStale {
            window_id: id.to_string(),
        };
        let bytes = fs::read(&path).map_err(|e| {
            if e.kind() == io::ErrorKind::NotFound {
                stale()
            } else {
                Error::io(&path, e)
            }
        })?;
        let marker: WindowRendezvous = facet_json::from_slice(&bytes).map_err(|_err| stale())?;
        if marker.window_id != *id {
            return Err(Error::WindowMismatch {
                expected: id.to_string(),
                found: marker.window_id.to_string(),
            });
        }
        if CurrentUserSecurity::is_pid_dead(marker.pid) {
            let _ = fs::remove_file(path);
            return Err(stale());
        }
        if marker.protocol_version != WINDOW_IPC_PROTOCOL_VERSION {
            return Err(Error::ProtocolMismatch {
                expected: WINDOW_IPC_PROTOCOL_VERSION,
                found: marker.protocol_version,
            });
        }
        if marker.pipe_name != WindowRendezvous::endpoint(&dir, id)? {
            return Err(stale());
        }
        Ok(marker)
    }
    async fn call(&self, id: &WindowId, request: Request) -> Result<Response, Error> {
        let marker = self.marker(id)?;
        let stale = || Error::WindowNotFoundOrStale {
            window_id: id.to_string(),
        };
        #[cfg(windows)]
        let connection = Self::connect(&marker.pipe_name).await;
        #[cfg(unix)]
        let connection = tokio::net::UnixStream::connect(&marker.pipe_name).await;
        let mut stream = connection.map_err(|error| {
            tracing::debug!(window_id = %id, %error, "failed to connect to live window endpoint");
            stale()
        })?;
        let envelope = WindowRpcEnvelope {
            protocol_version: WINDOW_IPC_PROTOCOL_VERSION,
            window_id: id.clone(),
            auth_token: marker.auth_token,
            request,
        };
        let response = timeout(envelope.request.timeout(), async {
            Codec::write_frame(&mut stream, &envelope).await?;
            Codec::read_response(&mut stream).await
        })
        .await
        .map_err(Error::transport)??;
        let (returned_id, pid, provenance) = match &response {
            Response::Capture(payload) => {
                let s = &payload.snapshot;
                (&s.window_id, s.pid, &s.provenance)
            }
            Response::Snapshot(s) => (&s.window_id, s.pid, &s.provenance),
            Response::ExplorerRows {
                window_id,
                pid,
                report,
            } => (window_id, *pid, &report.provenance),
            Response::Error {
                kind,
                message,
                expected_revision,
                actual_revision,
            } => {
                return Err(match kind {
                    Kind::Unauthorized => Error::Unauthorized {
                        window_id: id.to_string(),
                    },
                    Kind::ProtocolMismatch => Error::ProtocolMismatch {
                        expected: WINDOW_IPC_PROTOCOL_VERSION,
                        found: marker.protocol_version,
                    },
                    Kind::WindowMismatch => Error::WindowMismatch {
                        expected: id.to_string(),
                        found: message.clone(),
                    },
                    Kind::RevisionConflict => {
                        let revision = |v: Option<u64>| {
                            v.and_then(|v| Revision::new(v).ok())
                                .ok_or_else(|| Error::transport("missing conflict revision"))
                        };
                        Error::RevisionConflict {
                            detail: message.clone(),
                            expected: revision(*expected_revision)?,
                            actual: revision(*actual_revision)?,
                        }
                    }
                    Kind::NoReviewAttached => Error::NoReviewAttached {
                        window_id: id.to_string(),
                    },
                    Kind::NotFound | Kind::InvalidInput => Error::InvalidInput {
                        detail: message.clone(),
                    },
                    Kind::CaptureUnavailable => Error::CaptureUnavailable {
                        detail: message.clone(),
                    },
                    Kind::Internal => Error::transport(message),
                });
            }
        };
        if returned_id != id {
            return Err(Error::WindowMismatch {
                expected: id.to_string(),
                found: returned_id.to_string(),
            });
        }
        if provenance
            != &(StateProvenance::Live {
                window_id: id.to_string(),
            })
            || pid != marker.pid
        {
            return Err(Error::transport("inconsistent live window identity"));
        }
        Ok(response)
    }
}
