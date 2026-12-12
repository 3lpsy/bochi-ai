use crate::{
    chunks::{self, Stage},
    codec::{self, CHUNK, Worker},
};
use base64::{Engine, engine::general_purpose::STANDARD};
use bochi_ai_orm::request_capture as row;
use bochi_ai_record_store::{RecordStore, StoreError};
use bochi_ai_wire_request_captures::{CaptureBodySide, RequestCaptureBodyData};
use sea_orm::ConnectionTrait;
use std::io::Read;

pub struct CaptureContent {
    pub request: Box<dyn Read + Send>,
    pub response: Box<dyn Read + Send>,
    pub request_truncated: bool,
    pub response_truncated: bool,
    pub request_note: Option<String>,
    pub response_note: Option<String>,
}

#[derive(Default)]
struct Utf8Text {
    carry: Vec<u8>,
    binary: bool,
}
impl Utf8Text {
    fn update(&mut self, bytes: &[u8]) {
        if self.binary {
            return;
        }
        if bytes
            .iter()
            .any(|b| b.is_ascii_control() && !matches!(b, b'\t' | b'\r' | b'\n'))
        {
            self.binary = true;
            return;
        }
        let mut body = bytes;
        if !self.carry.is_empty() {
            let n = bytes.len().min(4 - self.carry.len());
            self.carry.extend_from_slice(&bytes[..n]);
            let valid =
                std::str::from_utf8(&self.carry).map_or_else(|err| err.valid_up_to(), str::len);
            if valid == 0 {
                self.binary = self.carry.len() == 4;
                return;
            }
            let consumed = valid - (self.carry.len() - n);
            body = &bytes[consumed..];
            self.carry.clear();
        }
        if let Err(err) = std::str::from_utf8(body) {
            self.binary = err.error_len().is_some();
            if !self.binary {
                self.carry.extend_from_slice(&body[err.valid_up_to()..]);
            }
        }
    }
}

pub(super) async fn write(
    store: &RecordStore,
    worker: &Worker,
    stage: &mut Stage,
    side: CaptureBodySide,
    mut input: Box<dyn Read + Send>,
) -> Result<(i64, bool), StoreError> {
    let mut total = 0i64;
    let mut utf8 = Utf8Text::default();
    for part in 0..i64::MAX {
        let key = stage.key.clone();
        let keys = store.clone();
        let (reader, state, size, blob) = codec::blocking(worker, move || {
            let mut raw = Vec::with_capacity(CHUNK);
            (&mut input)
                .take(CHUNK as u64)
                .read_to_end(&mut raw)
                .map_err(|_| StoreError::Database)?;
            let size = raw.len();
            utf8.update(&raw);
            let blob = if size == 0 {
                vec![]
            } else {
                key.seal(&keys, side, part, raw)?
            };
            Ok((input, utf8, size, blob))
        })
        .await?;
        utf8 = state;
        input = reader;
        if size != 0 {
            stage.insert(store, side, part, blob).await?;
            total = total.checked_add(size as i64).ok_or(StoreError::Invalid)?;
        }
        if size < CHUNK {
            return Ok((total, !utf8.binary && utf8.carry.is_empty()));
        }
    }
    Err(StoreError::Invalid)
}

pub(super) struct RawPage {
    side: CaptureBodySide,
    offset: u64,
    total: u64,
    text: bool,
    truncated: bool,
    note: Option<String>,
    first: Option<(i64, Vec<u8>, usize)>,
    second: Option<(i64, Vec<u8>, usize)>,
}

/// Fetch raw encrypted chunk payloads under a short read snapshot before decrypting off-transaction.
pub(super) async fn fetch_page(
    db: &impl ConnectionTrait,
    row: &row::Model,
    side: CaptureBodySide,
    offset: u64,
) -> Result<RawPage, StoreError> {
    let (text, truncated, note) = match side {
        CaptureBodySide::Request => (row.request_text, row.request_truncated, &row.request_note),
        CaptureBodySide::Response => (
            row.response_text,
            row.response_truncated,
            &row.response_note,
        ),
    };
    let total = chunks::length(row, side)?;
    if offset > total {
        return Err(StoreError::Invalid);
    }
    let mut first = None;
    let mut second = None;
    if offset < total {
        let part = (offset / CHUNK as u64) as i64;
        let start = (offset % CHUNK as u64) as usize;
        let (payload, expected) = chunks::fetch_raw(db, row, side, part).await?;
        let first_len = expected.saturating_sub(start);
        first = Some((part, payload, expected));
        let need = (CHUNK - first_len).min((total - offset - first_len as u64) as usize);
        if need > 0 {
            let (payload, expected) = chunks::fetch_raw(db, row, side, part + 1).await?;
            second = Some((part + 1, payload, expected));
        }
    }
    Ok(RawPage {
        side,
        offset,
        total,
        text,
        truncated,
        note: note.clone(),
        first,
        second,
    })
}

pub(super) async fn decode_page(
    store: &RecordStore,
    worker: &Worker,
    row: &row::Model,
    raw: RawPage,
) -> Result<RequestCaptureBodyData, StoreError> {
    let mut bytes = Vec::new();
    if let Some((part, payload, expected)) = raw.first {
        let start = (raw.offset % CHUNK as u64) as usize;
        let first = chunks::open_raw(store, worker, row, raw.side, part, payload, expected).await?;
        bytes.extend_from_slice(&first[start..]);
        if let Some((part, payload, expected)) = raw.second {
            let need =
                (CHUNK - bytes.len()).min((raw.total - raw.offset - bytes.len() as u64) as usize);
            let more =
                chunks::open_raw(store, worker, row, raw.side, part, payload, expected).await?;
            bytes.extend_from_slice(&more[..need]);
        }
    }
    if raw.text
        && let Err(err) = std::str::from_utf8(&bytes)
    {
        if err.error_len().is_some() || err.valid_up_to() == 0 {
            return Err(StoreError::Invalid);
        }
        bytes.truncate(err.valid_up_to());
    }
    let end = raw.offset + bytes.len() as u64;
    let data = if raw.text {
        String::from_utf8(bytes).map_err(|_| StoreError::Crypto)?
    } else {
        STANDARD.encode(bytes)
    };
    Ok(RequestCaptureBodyData {
        data,
        base64: !raw.text,
        total_bytes: raw.total,
        offset: raw.offset,
        next_offset: (end < raw.total).then_some(end),
        truncated: raw.truncated,
        note: raw.note,
    })
}
