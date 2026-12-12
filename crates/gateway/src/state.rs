use super::limits::Limits;
use bochi_ai_access::Access;
use bochi_ai_record_store::RecordStore;
use bochi_ai_subscriptions::Destination;
use bochi_ai_wire_models::ModelDeploymentConfigData;
use std::{sync::Arc, time::Duration};
#[derive(Clone)]
pub struct Gateway {
    pub(crate) capture_work: Arc<crate::capture::Work>,
    pub(crate) store: RecordStore,
    pub(crate) access: Access,
    pub(crate) client: reqwest::Client,
    pub(crate) ws_tls: Arc<rustls::ClientConfig>,
    pub(crate) limits: Arc<Limits>,
    pub(crate) operator_provider: Option<String>,
}
#[derive(thiserror::Error, Debug)]
#[error("invalid upstream TLS configuration")]
pub struct TransportError;
impl Gateway {
    pub async fn drain_requests(&self) {
        self.capture_work.drain().await;
    }

    pub fn store(&self) -> &RecordStore {
        &self.store
    }
    pub fn access(&self) -> &Access {
        &self.access
    }

    pub fn new(
        store: RecordStore,
        access: Access,
        ca: Option<&[u8]>,
        operator_provider: Option<String>,
    ) -> Result<Self, TransportError> {
        let mut roots =
            rustls::RootCertStore::from_iter(webpki_roots::TLS_SERVER_ROOTS.iter().cloned());
        let mut build = reqwest::Client::builder()
            .no_proxy()
            .redirect(reqwest::redirect::Policy::none())
            .connect_timeout(Duration::from_secs(15));
        if let Some(pem) = ca {
            let certs = rustls_pemfile::certs(&mut std::io::Cursor::new(pem))
                .collect::<Result<Vec<_>, _>>()
                .map_err(|_| TransportError)?;
            if certs.is_empty() {
                return Err(TransportError);
            }
            for cert in certs {
                build = build.add_root_certificate(
                    reqwest::Certificate::from_der(cert.as_ref()).map_err(|_| TransportError)?,
                );
                roots.add(cert).map_err(|_| TransportError)?;
            }
        }
        let ws_tls = rustls::ClientConfig::builder_with_provider(Arc::new(
            rustls::crypto::ring::default_provider(),
        ))
        .with_safe_default_protocol_versions()
        .map_err(|_| TransportError)?
        .with_root_certificates(roots)
        .with_no_client_auth();
        Ok(Self {
            capture_work: Arc::default(),
            store,
            access,
            client: build.build().map_err(|_| TransportError)?,
            ws_tls: Arc::new(ws_tls),
            limits: Arc::default(),
            operator_provider,
        })
    }
    pub fn provider_client(&self) -> reqwest::Client {
        self.client.clone()
    }
    pub(crate) async fn ensure_destination_access(
        &self,
        destination: &Destination,
        model: &ModelDeploymentConfigData,
        team: &str,
    ) -> Result<(), super::Failure> {
        let provider = destination.provider_id();
        if self.operator_provider.as_deref() == Some(provider) {
            return Err(bochi_ai_access::AccessError::Forbidden.into());
        }
        let actual = format!("provider:{provider}");
        if actual != model.target
            && let Some(owner) = self.store.get("target_owner", &model.target).await?
            && owner.data.as_str() != Some(team)
        {
            return Err(bochi_ai_access::AccessError::Forbidden.into());
        }
        let owner = self.store.get("target_owner", &actual).await?;
        let authorized = match owner {
            Some(record) => record.data.as_str() == Some(team),
            None => model.resource_team.is_none(),
        };
        if !authorized || model.resource_team.as_deref().is_some_and(|id| id != team) {
            return Err(bochi_ai_access::AccessError::Forbidden.into());
        }
        Ok(())
    }
}

impl axum::extract::FromRef<Gateway> for Access {
    fn from_ref(gateway: &Gateway) -> Self {
        gateway.access.clone()
    }
}

#[cfg(test)]
mod tests;
