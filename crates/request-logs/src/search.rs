use crate::{
    chunks,
    codec::{self, CHUNK, Lane},
    long_event::LongEvent,
};
use bochi_ai_orm::request_capture::{Column as C, Entity};
use bochi_ai_record_store::{RecordStore, StoreError};
use bochi_ai_wire_request_captures::CaptureBodySide;
use chrono::Utc;
use regex::bytes::Regex;
use sea_orm::{ColumnTrait, EntityTrait, QueryFilter};

const EVENT_BYTES: usize = CHUNK;

pub(super) struct Pattern {
    regex: Regex,
    overlap: usize,
}
impl Pattern {
    pub fn new(text: &str) -> Result<Self, StoreError> {
        Ok(Self {
            regex: regex::bytes::RegexBuilder::new(&regex::escape(text))
                .case_insensitive(true)
                .build()
                .map_err(|_| StoreError::Invalid)?,
            overlap: text.chars().count() * 4,
        })
    }
    pub fn matches(&self, text: &str) -> bool {
        self.regex.is_match(text.as_bytes())
    }
}

struct Scan {
    regex: Regex,
    overlap: usize,
    raw_tail: Vec<u8>,
    text_tail: Vec<u8>,
    line: Vec<u8>,
    role: String,
    long_line: Option<LongEvent>,
}
impl Scan {
    fn new(pattern: &Pattern) -> Self {
        Self {
            regex: pattern.regex.clone(),
            overlap: pattern.overlap,
            raw_tail: vec![],
            text_tail: vec![],
            line: vec![],
            role: String::new(),
            long_line: None,
        }
    }
    fn event(&mut self) -> bool {
        if let Ok(line) = std::str::from_utf8(&self.line) {
            for fragment in bochi_ai_capture_text::event_text(line) {
                if self.role != fragment.role {
                    self.text_tail.clear();
                    self.role = fragment.role;
                }
                if scan_text(
                    &self.regex,
                    self.overlap,
                    &mut self.text_tail,
                    fragment.text.as_bytes(),
                ) {
                    return true;
                }
            }
        }
        false
    }
    fn feed(&mut self, bytes: &[u8]) -> bool {
        if scan_text(&self.regex, self.overlap, &mut self.raw_tail, bytes) {
            return true;
        }
        for piece in bytes.split_inclusive(|&b| b == b'\n') {
            if self.long_line.is_none() && self.line.len() + piece.len() > EVENT_BYTES {
                self.long_line = Some(LongEvent::default());
                let prefix = std::mem::take(&mut self.line);
                if self.large_piece(&prefix) {
                    return true;
                }
            }
            if self.long_line.is_some() {
                if self.large_piece(piece) {
                    return true;
                }
            } else {
                self.line.extend_from_slice(piece);
            }
            if piece.ends_with(b"\n") {
                if self.long_line.is_none() && self.event() {
                    return true;
                }
                self.line.clear();
                self.long_line = None;
            }
        }
        false
    }
    fn large_piece(&mut self, bytes: &[u8]) -> bool {
        let Some(parser) = self.long_line.as_mut() else {
            return false;
        };
        parser.feed(bytes, |piece, is_role| {
            if is_role {
                if self.role.as_bytes() != piece {
                    self.text_tail.clear();
                    self.role = String::from_utf8_lossy(piece).into_owned();
                }
                false
            } else {
                if self.role.is_empty() {
                    self.role = "assistant".into();
                }
                scan_text(&self.regex, self.overlap, &mut self.text_tail, piece)
            }
        })
    }
}

fn scan_text(re: &Regex, overlap: usize, tail: &mut Vec<u8>, bytes: &[u8]) -> bool {
    if re.is_match(bytes) {
        return true;
    }
    let prefix = bytes.len().min(overlap);
    tail.extend_from_slice(&bytes[..prefix]);
    if re.is_match(tail) {
        return true;
    }
    if bytes.len() >= overlap {
        tail.clear();
        tail.extend_from_slice(&bytes[bytes.len() - overlap..]);
    } else if tail.len() > overlap {
        tail.drain(..tail.len() - overlap);
    }
    false
}

pub(super) async fn matches(
    store: &RecordStore,
    id: i64,
    pattern: &Pattern,
    budget: u64,
) -> Result<(bool, u64), StoreError> {
    if budget == 0 {
        return Ok((false, 0));
    }
    let worker = Lane::Admin.enter().await?;
    let Some(row) = Entity::find_by_id(id)
        .filter(C::PruneAt.gt(Utc::now().timestamp_millis()))
        .one(store.db())
        .await?
    else {
        return Ok((false, 0));
    };
    let mut scanned = 0u64;
    for (side, text) in [
        (CaptureBodySide::Request, row.request_text),
        (CaptureBodySide::Response, row.response_text),
    ] {
        if !text {
            continue;
        }
        let mut scan = Scan::new(pattern);
        let mut exhausted = false;
        for part in 0..chunks::length(&row, side)?.div_ceil(CHUNK as u64) as i64 {
            if scanned >= budget {
                exhausted = true;
                break;
            }
            let (payload, expected) = match chunks::fetch_raw(store.db(), &row, side, part).await {
                Ok(raw) => raw,
                Err(StoreError::Crypto)
                    if Entity::find_by_id(row.id)
                        .filter(C::Generation.eq(&row.generation))
                        .one(store.db())
                        .await?
                        .is_none() =>
                {
                    return Ok((false, scanned));
                }
                Err(err) => return Err(err),
            };
            let bytes =
                chunks::open_raw(store, &worker, &row, side, part, payload, expected).await?;
            let remaining = (budget - scanned).min(bytes.len() as u64) as usize;
            scanned += remaining as u64;
            let slice = if remaining < bytes.len() {
                exhausted = true;
                bytes[..remaining].to_vec()
            } else {
                bytes
            };
            let (found, state) = codec::blocking(&worker, move || {
                let found = scan.feed(&slice);
                Ok((found, scan))
            })
            .await?;
            if found {
                return Ok((true, scanned));
            }
            scan = state;
            if exhausted {
                break;
            }
        }
        if !exhausted
            && scan.long_line.is_none()
            && !scan.line.is_empty()
            && codec::blocking(&worker, move || Ok(scan.event())).await?
        {
            return Ok((true, scanned));
        }
        if exhausted {
            return Ok((false, scanned));
        }
    }
    Ok((false, scanned))
}
