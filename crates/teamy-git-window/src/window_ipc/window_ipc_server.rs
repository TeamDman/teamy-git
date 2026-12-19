use super::CurrentUserSecurity;
use super::IncomingWindowRequest;
use super::WINDOW_IPC_PROTOCOL_VERSION;
use super::WindowIpcCodec as Codec;
use super::WindowIpcError as Error;
use super::WindowIpcServerHandle;
use super::WindowRendezvous;
use super::WindowRpcEnvelope;
use super::WindowRpcErrorKind as Kind;
use super::WindowRpcRequest;
use super::WindowRpcResponse as Response;
use crate::domain::WindowId;
use crate::paths::AppHome;
use core::fmt::Write as _;
#[cfg(windows)]
use core::mem::replace;
#[cfg(feature = "eframe")]
use eframe::egui::Context;
use std::fs::OpenOptions;
use std::fs::{self};
use std::io::Write;
use std::io::{self};
use std::path::Path;
use std::process;
use std::sync::Arc;
use std::time::Duration;
use tokio::io::AsyncRead;
use tokio::io::AsyncWrite;
#[cfg(unix)]
use tokio::net::UnixListener as Listener;
#[cfg(windows)]
use tokio::net::windows::named_pipe::NamedPipeServer as Listener;
#[cfg(windows)]
use tokio::net::windows::named_pipe::PipeMode;
#[cfg(windows)]
use tokio::net::windows::named_pipe::ServerOptions;
use tokio::runtime::Handle;
use tokio::sync::Semaphore;
use tokio::sync::mpsc;
use tokio::sync::oneshot;
use tokio::task::JoinSet;
use tokio::time::timeout;

#[derive(Debug)]
pub struct WindowIpcServer;
impl WindowIpcServer {
    #[cfg(feature = "eframe")]
    /// Wake an idle egui event loop after queuing an authenticated request.
    #[must_use]
    pub fn egui_waker(context: Context) -> Arc<dyn Fn() + Send + Sync> {
        Arc::new(move || context.request_repaint())
    }

    /// Start inside a Tokio runtime with I/O enabled.
    /// # Errors
    /// Fails if the endpoint cannot be securely bound or published.
    pub fn start(
        app_home: AppHome,
        request_tx: mpsc::Sender<IncomingWindowRequest>,
        wake_ui: Arc<dyn Fn() + Send + Sync>,
    ) -> Result<WindowIpcServerHandle, Error> {
        let runtime = Handle::try_current().map_err(Error::transport)?;
        let dir = super::WindowIpcClient::new(app_home).windows_dir();

        fs::create_dir_all(&dir).map_err(|e| Error::io(&dir, e))?;
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            fs::set_permissions(&dir, fs::Permissions::from_mode(0o700))
                .map_err(|e| Error::io(&dir, e))?;
        }
        let window_id = WindowId::generate().map_err(Error::transport)?;
        let marker_path = dir.join(format!("{window_id}.json"));
        let pipe_name = WindowRendezvous::endpoint(&dir, &window_id)?;
        let mut bytes = [0; 32];
        getrandom::fill(&mut bytes).map_err(Error::transport)?;
        let mut auth_token = String::with_capacity(64);
        for b in bytes {
            write!(auth_token, "{b:02x}").map_err(Error::transport)?;
        }
        let marker = Arc::new(WindowRendezvous {
            protocol_version: WINDOW_IPC_PROTOCOL_VERSION,
            window_id: window_id.clone(),
            pid: process::id(),
            pipe_name: pipe_name.clone(),
            auth_token,
        });
        #[cfg(windows)]
        let listener = Self::bind(&pipe_name, true).map_err(Error::transport)?;
        #[cfg(unix)]
        let listener = Listener::bind(&pipe_name).map_err(Error::transport)?;
        if let Err(e) = Self::publish(&marker_path, &marker) {
            #[cfg(unix)]
            let _ = fs::remove_file(&pipe_name);
            return Err(Error::io(&marker_path, e));
        }
        let task = runtime.spawn(Self::serve(listener, marker, request_tx, wake_ui));
        Ok(WindowIpcServerHandle {
            window_id,
            pipe_name,
            marker_path,
            task,
        })
    }

    fn publish(path: &Path, marker: &WindowRendezvous) -> io::Result<()> {
        let temp = path.with_extension("tmp");
        let mut options = OpenOptions::new();
        #[cfg(windows)]
        {
            use std::os::windows::fs::OpenOptionsExt;
            use windows::Win32::Foundation::GENERIC_WRITE;
            use windows::Win32::Storage::FileSystem::WRITE_DAC;
            options
                .access_mode(GENERIC_WRITE.0 | WRITE_DAC.0)
                .share_mode(0)
        };
        #[cfg(unix)]
        {
            use std::os::unix::fs::OpenOptionsExt;
            options.mode(0o600);
        }
        let mut file = options.write(true).create_new(true).open(&temp)?;
        let result = (|| {
            CurrentUserSecurity::protect_file(&file)?;
            let bytes = facet_json::to_vec(marker)
                .map_err(|_err| io::Error::other("cannot encode marker"))?;
            file.write_all(&bytes)?;
            file.sync_all()?;
            drop(file);
            fs::rename(&temp, path)
        })();
        if result.is_err() {
            let _ = fs::remove_file(temp);
        }
        result
    }

    #[cfg(windows)]
    fn bind(name: &str, first: bool) -> io::Result<Listener> {
        let security = CurrentUserSecurity::new()?;
        let mut options = ServerOptions::new();
        options
            .first_pipe_instance(first)
            .reject_remote_clients(true)
            .pipe_mode(PipeMode::Byte);
        security.with_pipe_security_attributes(|attributes| {
            // SAFETY: attributes, descriptor and ACL are live for this synchronous creation call.
            unsafe { options.create_with_security_attributes_raw(name, attributes) }
        })
    }

    #[cfg(windows)]
    async fn accept(listener: &mut Listener, name: &str) -> io::Result<Listener> {
        listener.connect().await?;
        let next = Self::bind(name, false)?;
        Ok(replace(listener, next))
    }

    async fn serve(
        mut listener: Listener,
        marker: Arc<WindowRendezvous>,
        tx: mpsc::Sender<IncomingWindowRequest>,
        wake: Arc<dyn Fn() + Send + Sync>,
    ) {
        let permits = Arc::new(Semaphore::new(16));
        let mut tasks = JoinSet::new();
        while let Ok(permit) = Arc::clone(&permits).acquire_owned().await {
            while tasks.try_join_next().is_some() {}
            #[cfg(windows)]
            let accepted = Self::accept(&mut listener, &marker.pipe_name).await;
            #[cfg(unix)]
            let accepted = (&mut listener).accept().await.map(|(stream, _)| stream);
            let stream = match accepted {
                Ok(stream) => stream,
                Err(error) => {
                    tracing::warn!(window_id = %marker.window_id, %error, "window IPC accept failed");
                    if tx.is_closed() {
                        break;
                    }
                    #[cfg(windows)]
                    match Self::bind(&marker.pipe_name, false) {
                        Ok(next) => {
                            listener = next;
                            continue;
                        }
                        Err(rebind_error) => {
                            tracing::error!(window_id = %marker.window_id, %rebind_error, "window IPC rebind failed");
                            break;
                        }
                    }
                    #[cfg(unix)]
                    break;
                }
            };
            let marker = Arc::clone(&marker);
            let tx = tx.clone();
            let wake = Arc::clone(&wake);
            tasks.spawn(async move {
                let _permit = permit;
                if let Err(error) = Self::handle(stream, &marker, tx, wake).await {
                    tracing::debug!(window_id = %marker.window_id, %error, "window request failed");
                }
            });
        }
    }
    async fn handle(
        mut stream: impl AsyncRead + AsyncWrite + Unpin,
        marker: &WindowRendezvous,
        tx: mpsc::Sender<IncomingWindowRequest>,
        wake: Arc<dyn Fn() + Send + Sync>,
    ) -> Result<(), Error> {
        let envelope: WindowRpcEnvelope =
            timeout(Duration::from_secs(10), Codec::read_frame(&mut stream))
                .await
                .map_err(Error::transport)??;
        let rejection = if envelope.protocol_version != WINDOW_IPC_PROTOCOL_VERSION {
            Some((Kind::ProtocolMismatch, "protocol mismatch"))
        } else if envelope.window_id != marker.window_id {
            Some((Kind::WindowMismatch, "window mismatch"))
        } else if !Codec::constant_time_eq(
            envelope.auth_token.as_bytes(),
            marker.auth_token.as_bytes(),
        ) {
            Some((Kind::Unauthorized, "unauthorized"))
        } else {
            None
        };
        let (ack, delivered) = if matches!(envelope.request, WindowRpcRequest::Close(_)) {
            let (ack, delivered) = oneshot::channel();
            (Some(ack), Some(delivered))
        } else {
            (None, None)
        };
        let response = if let Some((kind, message)) = rejection {
            Response::Error {
                kind,
                message: message.into(),
                expected_revision: None,
                actual_revision: None,
            }
        } else {
            let (reply, rx) = oneshot::channel();
            timeout(envelope.request.timeout(), async {
                tx.send(IncomingWindowRequest {
                    request: envelope.request,
                    delivered,
                    reply,
                })
                .await
                .map_err(Error::transport)?;
                wake();
                rx.await.map_err(Error::transport)
            })
            .await
            .map_err(Error::transport)??
        };
        timeout(
            Duration::from_secs(30),
            Codec::write_response(&mut stream, &response),
        )
        .await
        .map_err(Error::transport)??;
        if let Some(ack) = ack {
            let _ = ack.send(());
            wake();
        }
        Ok(())
    }
}
