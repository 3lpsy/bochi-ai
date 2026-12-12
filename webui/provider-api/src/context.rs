use std::rc::Rc;

use bochi_ai_apiclient::ApiClient;
use dioxus::prelude::*;

use crate::transport::WebTransport;

/// Typed API client bound to the page's own origin and browser telemetry.
pub type WebApiClient = ApiClient<WebTransport>;

/// Provides the shared [`WebApiClient`] through Dioxus context.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ApiContext {
    client: Signal<Rc<WebApiClient>>,
}

impl ApiContext {
    pub(crate) fn new() -> Self {
        let client = ApiClient::new(WebTransport::same_origin());
        Self {
            client: Signal::new(Rc::new(client)),
        }
    }

    /// Returns the shared API client without subscribing the caller to signal updates.
    #[must_use]
    pub fn client(&self) -> Rc<WebApiClient> {
        self.client.peek().clone()
    }
}

/// Reads the shared client from [`crate::ApiProvider`] when inside a Dioxus scope, falling back
/// to a same-origin client for detached async tasks.
#[must_use]
pub fn current_client() -> Rc<WebApiClient> {
    dioxus::prelude::try_consume_context::<ApiContext>()
        .map(|ctx| ctx.client())
        .unwrap_or_else(|| Rc::new(ApiClient::new(WebTransport::same_origin())))
}
