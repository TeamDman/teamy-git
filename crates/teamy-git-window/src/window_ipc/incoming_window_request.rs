use super::WindowRpcRequest;
use super::WindowRpcResponse;
use tokio::sync::oneshot;

#[derive(Debug)]

pub struct IncomingWindowRequest {
    pub request: WindowRpcRequest,
    /// The native app must not tear down IPC before the close reply is written.
    pub delivered: Option<oneshot::Receiver<()>>,
    pub reply: oneshot::Sender<WindowRpcResponse>,
}
