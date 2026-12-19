use super::WindowRpcRequest;
use super::WindowRpcResponse;
use tokio::sync::oneshot;

#[derive(Debug)]

pub struct IncomingWindowRequest {
    pub request: WindowRpcRequest,
    pub reply: oneshot::Sender<WindowRpcResponse>,
}
