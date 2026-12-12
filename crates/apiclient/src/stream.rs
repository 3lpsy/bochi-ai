use serde::de::DeserializeOwned;

use crate::ApiClientError;

#[cfg(not(target_arch = "wasm32"))]
use std::pin::Pin;

#[cfg(not(target_arch = "wasm32"))]
use futures_util::{Stream, StreamExt};

/// A streaming HTTP response returned by [`crate::Transport::send_stream`].
pub struct ApiStream {
    status: u16,
    headers: Vec<(String, String)>,
    source: StreamSource,
}

enum StreamSource {
    Buffered(Option<Vec<u8>>),
    #[cfg(target_arch = "wasm32")]
    Web {
        reader: web_sys::ReadableStreamDefaultReader,
        done: bool,
    },
    #[cfg(not(target_arch = "wasm32"))]
    Native(Pin<Box<dyn Stream<Item = Result<Vec<u8>, ApiClientError>>>>),
}

impl ApiStream {
    /// Creates a stream from an already-buffered response body.
    #[must_use]
    pub fn buffered(status: u16, headers: Vec<(String, String)>, body: Vec<u8>) -> Self {
        let initial = (!body.is_empty()).then_some(body);
        Self {
            status,
            headers,
            source: StreamSource::Buffered(initial),
        }
    }

    #[cfg(target_arch = "wasm32")]
    pub(crate) fn from_web_reader(
        status: u16,
        headers: Vec<(String, String)>,
        reader: web_sys::ReadableStreamDefaultReader,
    ) -> Self {
        Self {
            status,
            headers,
            source: StreamSource::Web {
                reader,
                done: false,
            },
        }
    }

    #[cfg(not(target_arch = "wasm32"))]
    pub(crate) fn from_native_stream(
        status: u16,
        headers: Vec<(String, String)>,
        stream: impl Stream<Item = Result<Vec<u8>, ApiClientError>> + 'static,
    ) -> Self {
        Self {
            status,
            headers,
            source: StreamSource::Native(Box::pin(stream)),
        }
    }

    #[must_use]
    pub const fn status(&self) -> u16 {
        self.status
    }

    /// Looks up a response header case-insensitively.
    #[must_use]
    pub fn header(&self, name: &str) -> Option<&str> {
        self.headers
            .iter()
            .find(|(key, _)| key.eq_ignore_ascii_case(name))
            .map(|(_, value)| value.as_str())
    }

    /// Reads the next chunk of response bytes, or `Ok(None)` at EOF.
    pub async fn next_chunk(&mut self) -> Result<Option<Vec<u8>>, ApiClientError> {
        match &mut self.source {
            StreamSource::Buffered(slot) => Ok(slot.take()),
            #[cfg(target_arch = "wasm32")]
            StreamSource::Web { reader, done } => read_web_chunk(reader, done).await,
            #[cfg(not(target_arch = "wasm32"))]
            StreamSource::Native(stream) => match stream.next().await {
                Some(Ok(bytes)) => Ok(Some(bytes)),
                Some(Err(err)) => Err(err),
                None => Ok(None),
            },
        }
    }

    /// Drains the stream into a UTF-8 string.
    pub async fn text(mut self) -> Result<String, ApiClientError> {
        let mut bytes = Vec::new();
        while let Some(chunk) = self.next_chunk().await? {
            bytes.extend_from_slice(&chunk);
        }
        String::from_utf8(bytes).map_err(|_| ApiClientError::Invalid)
    }

    /// Drains the stream and decodes its body as JSON.
    pub async fn json<T: DeserializeOwned>(self) -> Result<T, ApiClientError> {
        let body = self.text().await?;
        serde_json::from_str(&body).map_err(|_| ApiClientError::Invalid)
    }
}

#[cfg(target_arch = "wasm32")]
impl Drop for StreamSource {
    fn drop(&mut self) {
        if let Self::Web { reader, done } = self
            && !*done
        {
            // Cancelling on drop stops the underlying fetch stream when a caller cancels a task.
            let _ = reader.cancel();
        }
    }
}

#[cfg(target_arch = "wasm32")]
async fn read_web_chunk(
    reader: &web_sys::ReadableStreamDefaultReader,
    done: &mut bool,
) -> Result<Option<Vec<u8>>, ApiClientError> {
    use wasm_bindgen::{JsCast, JsValue};
    use wasm_bindgen_futures::JsFuture;

    if *done {
        return Ok(None);
    }
    let result = JsFuture::from(reader.read())
        .await
        .map_err(|_| ApiClientError::Network)?;
    let finished = js_sys::Reflect::get(&result, &JsValue::from_str("done"))
        .ok()
        .and_then(|v| v.as_bool())
        .unwrap_or(true);
    if finished {
        *done = true;
        return Ok(None);
    }
    let value = js_sys::Reflect::get(&result, &JsValue::from_str("value"))
        .map_err(|_| ApiClientError::Invalid)?;
    let array: js_sys::Uint8Array = value.dyn_into().map_err(|_| ApiClientError::Invalid)?;
    Ok(Some(array.to_vec()))
}
