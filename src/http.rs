use std::time::Duration;

use sdk::{
    codex::transport::host::{
        ConnectedHost, HostConnectRequest, HostError, HostFuture, HostHttpResponse, HostTransport,
        send_http,
    },
    http::{self as layer, BoxFuture, Layer, Next},
};

pub struct Headers(pub nanocode_http::types::HeaderMap);

impl Layer for Headers {
    fn send<'a>(
        &'a self,
        mut request: layer::Request,
        next: Next<'a>,
    ) -> BoxFuture<'a, Result<layer::Response, layer::Error>> {
        for (name, value) in &self.0 {
            request.headers.insert(name, value.clone());
        }
        next.send(request)
    }
}

pub struct Transport<L> {
    layer: L,
    client: nanocode_http::Client,
}

impl<L: Layer> Transport<L> {
    pub fn new(layer: L) -> Self {
        Self {
            layer,
            client: nanocode_http::Client::new(),
        }
    }
}

struct Layered<'a, L> {
    layer: &'a L,
    client: &'a nanocode_http::Client,
}

impl<L: Layer> layer::Sender for Layered<'_, L> {
    fn send(
        &self,
        request: layer::Request,
    ) -> BoxFuture<'_, Result<layer::Response, layer::Error>> {
        Box::pin(async move {
            let sender = nanocode_http::ClientSender::new(self.client);
            self.layer.send(request, Next::new(&sender)).await
        })
    }
}

impl<L: Layer> HostTransport for Transport<L> {
    fn connect<'a>(
        &'a self,
        _request: HostConnectRequest<'a>,
    ) -> HostFuture<'a, Result<ConnectedHost, HostError>> {
        Box::pin(async {
            Err(HostError::new(
                "this host sends web search requests over HTTPS only",
            ))
        })
    }

    fn http<'a>(
        &'a self,
        request: HostConnectRequest<'a>,
        body: &'a str,
    ) -> HostFuture<'a, Result<HostHttpResponse, HostError>> {
        Box::pin(async move {
            let sender = Layered {
                layer: &self.layer,
                client: &self.client,
            };
            send_http(&sender, request, body).await
        })
    }

    fn sleep<'a>(&'a self, _session_id: &'a str, duration: Duration) -> HostFuture<'a, ()> {
        Box::pin(tokio::time::sleep(duration))
    }
}
