use super::mobile_review::MobileReview;
use crate::cli::output::CliOutput;
use arbitrary::Arbitrary;
use eyre::Context;
use eyre::ensure;
use facet::Facet;
use figue as args;
use hyper::server::conn::http1;
use hyper::service::service_fn;
use hyper_util::rt::TokioIo;
use hyper_util::rt::TokioTimer;
use std::convert::Infallible;
use std::net::Ipv4Addr;
use std::sync::Arc;
use std::time::Duration;
use teamy_cancellation::CancellationScope;
use tokio::net::TcpListener;
use tokio::sync::Semaphore;
use tokio::task::spawn_blocking;
use tokio::time::timeout;

#[derive(Arbitrary, Debug, Facet, PartialEq)]
#[facet(rename_all = "kebab-case")]
pub struct ServeArgs {
    /// The only saved folder review this process may serve.
    #[facet(args::named)]
    pub session: String,
    /// File containing a random 64-hex-character bearer credential.
    #[facet(args::named)]
    pub token_file: String,
    /// TCP port on IPv4 loopback. Use a private HTTPS reverse proxy remotely.
    #[facet(args::named, default = 7355)]
    pub port: u16,
    /// Optional display label for the shared review.
    #[facet(args::named)]
    pub title: Option<String>,
}

impl ServeArgs {
    pub(crate) async fn invoke(self, cancellation: &CancellationScope) -> eyre::Result<CliOutput> {
        ensure!(self.port != 0, "port must be between 1 and 65535");
        let port = self.port;
        let app = Arc::new(
            spawn_blocking(move || MobileReview::load(self))
                .await
                .wrap_err("could not prepare the saved review")??,
        );
        let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, port))
            .await
            .wrap_err("could not bind the loopback review port")?;
        let slots = Arc::new(Semaphore::new(16));

        loop {
            let (socket, _) = tokio::select! {
                () = cancellation.cancelled() => break,
                incoming = listener.accept() => incoming.wrap_err("loopback accept failed")?,
            };
            let Ok(permit) = Arc::clone(&slots).try_acquire_owned() else {
                drop(socket);
                continue;
            };
            let state = Arc::clone(&app);
            let _task = tokio::spawn(async move {
                let service = service_fn(move |request| {
                    let response = state.respond(&request);
                    async { Ok::<_, Infallible>(response) }
                });
                let mut http = http1::Builder::new();
                http.timer(TokioTimer::new())
                    .header_read_timeout(Duration::from_secs(4))
                    .max_headers(32)
                    .max_buf_size(8192)
                    .keep_alive(false);
                match timeout(
                    Duration::from_secs(8),
                    http.serve_connection(TokioIo::new(socket), service),
                )
                .await
                {
                    Ok(Ok(())) => {}
                    Ok(Err(error)) => {
                        tracing::debug!(%error, "Loopback mobile review connection ended with HTTP error");
                    }
                    Err(_elapsed) => {
                        tracing::debug!("Loopback mobile review connection timed out after 8s");
                    }
                }
                drop(permit);
            });
        }

        Ok(CliOutput::none())
    }
}
