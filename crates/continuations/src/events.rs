use crate::{Capture, Error, MAX_BYTES};
use axum::body::Bytes;
use futures_util::{Stream, StreamExt};
use serde_json::Value;
use std::{collections::BTreeMap, io};

#[derive(Default)]
struct Output {
    items: BTreeMap<u64, Value>,
    bytes: usize,
}

pub fn relay<S>(capture: Capture, stream: S) -> impl Stream<Item = Result<Bytes, Error>> + Send
where
    S: Stream<Item = Result<Bytes, io::Error>> + Send,
{
    async_stream::try_stream! {
        futures_util::pin_mut!(stream);
        let mut frame=Vec::new();
        let mut line=Vec::new();
        let mut after_cr=false;
        let mut terminal=false;
        let mut output=Output::default();
        while let Some(chunk)=stream.next().await{
            for b in chunk.map_err(|_| Error::Interrupted)? {
                if after_cr && b==b'\n'{ after_cr=false;continue }
                after_cr=b==b'\r';
                if b==b'\r' || b==b'\n' {
                    if line.is_empty(){
                        if !frame.is_empty(){
                            let (event,complete)=rewrite(&capture,&frame,terminal,&mut output).await?;
                            terminal|=complete;
                            yield Bytes::from(event);
                            frame.clear();
                        }
                    }else{
                        frame.append(&mut line);
                        frame.push(b'\n');
                    }
                }else{
                    line.push(b);
                }
                if frame.len()+line.len()>MAX_BYTES {Err(Error::Limit)?}
            }
        }
        if !terminal || !frame.is_empty() || !line.is_empty(){Err(Error::Interrupted)?}
    }
}
async fn rewrite(
    capture: &Capture,
    frame: &[u8],
    terminal: bool,
    output: &mut Output,
) -> Result<(Vec<u8>, bool), Error> {
    let mut fields = Vec::new();
    let mut data = Vec::new();
    let mut position = 0;
    for line in frame.split_inclusive(|b| *b == b'\n') {
        let line = line.strip_suffix(b"\n").unwrap_or(line);
        if line == b"data" || line.starts_with(b"data:") {
            if data.is_empty() {
                position = fields.len();
            }
            let value = line.strip_prefix(b"data:").unwrap_or_default();
            data.push(value.strip_prefix(b" ").unwrap_or(value));
        } else {
            fields.extend_from_slice(line);
            fields.push(b'\n');
        }
    }
    let joined = data.join(&b'\n');
    if joined.is_empty() || joined == b"[DONE]" {
        let mut out = frame.to_vec();
        out.push(b'\n');
        return Ok((out, false));
    }
    let mut value: Value = serde_json::from_slice(&joined).map_err(|_| Error::Interrupted)?;
    let complete = matches!(
        value["type"].as_str(),
        Some("response.completed" | "response.incomplete")
    );
    let failed = value["type"] == "response.failed";
    if value["type"] == "response.output_item.done" {
        let index = value["output_index"]
            .as_u64()
            .filter(|n| *n < crate::MAX_ITEMS as u64)
            .ok_or(Error::Limit)?;
        let item = value
            .get("item")
            .filter(|v| v.is_object())
            .ok_or(Error::Invalid)?;
        output.bytes += serde_json::to_vec(item).map_err(|_| Error::Invalid)?.len();
        if output.bytes > MAX_BYTES || output.items.insert(index, item.clone()).is_some() {
            return Err(Error::Limit);
        }
    }
    if complete
        && !output.items.is_empty()
        && value["response"]["output"]
            .as_array()
            .is_none_or(Vec::is_empty)
    {
        if output
            .items
            .keys()
            .copied()
            .ne(0..output.items.len() as u64)
        {
            return Err(Error::Interrupted);
        }
        value["response"]["output"] =
            Value::Array(std::mem::take(&mut output.items).into_values().collect());
    }
    capture.rewrite(&mut value);
    if complete {
        if terminal {
            return Err(Error::Interrupted);
        }
        capture.save(&value["response"]).await?;
    } else if failed && terminal {
        return Err(Error::Interrupted);
    }
    let mut event = Vec::with_capacity(frame.len() + 64);
    event.extend_from_slice(&fields[..position]);
    event.extend_from_slice(b"data: ");
    serde_json::to_writer(&mut event, &value).map_err(|_| Error::Interrupted)?;
    event.push(b'\n');
    event.extend_from_slice(&fields[position..]);
    event.push(b'\n');
    Ok((event, complete || failed))
}
