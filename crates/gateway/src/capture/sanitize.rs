use super::{
    buffer::Stream,
    inspect::Inspect,
    secrets::Secrets,
    spool::{BLOCK, Spool},
};
use aho_corasick::{AhoCorasick, MatchKind};
use std::{
    io::{self, Cursor, Read, Write},
    path::Path,
};

pub(super) enum Checked {
    Safe(Stream),
    Sensitive,
}

struct Output<'a> {
    directory: &'a Path,
    memory: Vec<u8>,
    disk: Option<Spool>,
}
impl Output<'_> {
    fn append(&mut self, b: &[u8]) -> io::Result<()> {
        if self.disk.is_none() && self.memory.len() + b.len() <= BLOCK {
            self.memory.extend_from_slice(b);
            return Ok(());
        }
        if self.disk.is_none() {
            let mut spool = Spool::new(self.directory)?;
            spool.append(&self.memory)?;
            self.memory.clear();
            self.disk = Some(spool);
        }
        self.disk.as_mut().unwrap().append(b)
    }
    fn reader(self) -> io::Result<Stream> {
        if let Some(disk) = self.disk {
            return Ok(Box::new(disk.reader()?));
        }
        Ok(Box::new(Cursor::new(self.memory)))
    }
}

struct CheckedWriter<'a> {
    output: Output<'a>,
    inspect: Inspect<'a>,
    pending: Vec<u8>,
    keep: usize,
    sensitive: bool,
}
impl CheckedWriter<'_> {
    fn emit(&mut self, b: &[u8]) -> io::Result<()> {
        if b.is_empty() || self.sensitive {
            return Ok(());
        }
        if self.inspect.found(b) {
            self.sensitive = true;
            return Ok(());
        }
        for part in b.chunks(BLOCK) {
            self.pending.extend_from_slice(part);
            if self.pending.len() >= BLOCK + self.keep {
                let emit = self.pending.len() - self.keep;
                self.output.append(&self.pending[..emit])?;
                self.pending.copy_within(emit.., 0);
                self.pending.truncate(self.keep);
            }
        }
        Ok(())
    }
}
impl Write for CheckedWriter<'_> {
    fn write(&mut self, b: &[u8]) -> io::Result<usize> {
        self.emit(b)?;
        Ok(b.len())
    }
    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

/// Streams `source` through a LeftmostLongest matcher using a bounded lookahead window.
fn stream_replace_longest(
    matcher: &AhoCorasick,
    mut source: Stream,
    writer: &mut CheckedWriter<'_>,
    masks: &[Vec<u8>],
) -> io::Result<()> {
    let max_len = matcher.max_pattern_len();
    let mut buf = Vec::with_capacity(BLOCK + max_len);
    let mut chunk = vec![0u8; BLOCK];
    loop {
        let n = source.read(&mut chunk)?;
        let eof = n == 0;
        buf.extend_from_slice(&chunk[..n]);
        let len = buf.len();
        let mut pos = 0;
        for m in matcher.find_iter(&buf) {
            if !eof && m.start() + max_len > len {
                break;
            }
            writer.emit(&buf[pos..m.start()])?;
            writer.emit(&masks[m.pattern().as_usize()])?;
            pos = m.end();
            if writer.sensitive {
                return Ok(());
            }
        }
        if eof {
            writer.emit(&buf[pos..])?;
            return Ok(());
        }
        let flush_to = len.saturating_sub(max_len);
        if pos < flush_to {
            writer.emit(&buf[pos..flush_to])?;
            pos = flush_to;
            if writer.sensitive {
                return Ok(());
            }
        }
        buf.copy_within(pos.., 0);
        buf.truncate(len - pos);
    }
}

pub(super) fn check(
    source: Stream,
    secrets: &Secrets,
    partial: bool,
    directory: &Path,
) -> io::Result<Checked> {
    if secrets.patterns().is_empty() {
        return Ok(Checked::Safe(source));
    }
    let matcher = AhoCorasick::builder()
        .match_kind(MatchKind::LeftmostLongest)
        .build(secrets.patterns())
        .map_err(io::Error::other)?;
    let masks: Vec<_> = secrets
        .patterns()
        .iter()
        .map(|p| vec![b'*'; p.len()])
        .collect();
    let mut writer = CheckedWriter {
        output: Output {
            directory,
            memory: Vec::new(),
            disk: None,
        },
        inspect: Inspect::new(&matcher, secrets.patterns()),
        pending: Vec::new(),
        keep: if partial {
            matcher.max_pattern_len()
        } else {
            0
        },
        sensitive: false,
    };
    stream_replace_longest(&matcher, source, &mut writer, &masks)?;
    if writer.sensitive || writer.inspect.finish() {
        return Ok(Checked::Sensitive);
    }
    if partial {
        secrets.mask_tail(&mut writer.pending);
    }
    writer.output.append(&writer.pending)?;
    Ok(Checked::Safe(writer.output.reader()?))
}
