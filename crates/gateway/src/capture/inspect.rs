use super::fragments::Fragments;
use aho_corasick::AhoCorasick;

const FIELDS: [&[u8]; 14] = [
    b"delta",
    b"content",
    b"text",
    b"refusal",
    b"arguments",
    b"partial_json",
    b"thinking",
    b"reasoning_content",
    b"reasoning",
    b"transcript",
    b"audio",
    b"data",
    b"message",
    b"error",
];

#[derive(Default)]
struct Tail(Vec<u8>);
impl Tail {
    fn found(&mut self, matcher: &AhoCorasick, bytes: &[u8]) -> bool {
        self.0.extend_from_slice(bytes);
        if matcher.is_match(&self.0) {
            return true;
        }
        let retain = self.0.len().min(matcher.max_pattern_len() - 1);
        let start = self.0.len() - retain;
        self.0.copy_within(start.., 0);
        self.0.truncate(retain);
        false
    }
}

// Check decoded strings, provider deltas and the same reconstructed messages the console displays.
pub(super) struct Inspect<'a> {
    matcher: &'a AhoCorasick,
    string: bool,
    escaped: bool,
    unicode: Option<(u16, u8)>,
    high_surrogate: Option<u16>,
    at_line_start: bool,
    sse_comment: bool,
    decoded: Vec<u8>,
    name: Vec<u8>,
    last_name: Option<usize>,
    next_field: Option<usize>,
    field: Option<usize>,
    single: Tail,
    fragments: Fragments<'a>,
    fields: [Tail; FIELDS.len()],
    transcript: Tail,
    line: Vec<u8>,
    long_line: bool,
}
impl<'a> Inspect<'a> {
    pub fn new(matcher: &'a AhoCorasick, secrets: &'a [Vec<u8>]) -> Self {
        Self {
            matcher,
            string: false,
            escaped: false,
            unicode: None,
            high_surrogate: None,
            at_line_start: true,
            sse_comment: false,
            decoded: Vec::new(),
            name: Vec::new(),
            last_name: None,
            next_field: None,
            field: None,
            single: Tail::default(),
            fragments: Fragments::new(secrets),
            fields: Default::default(),
            transcript: Tail::default(),
            line: Vec::new(),
            long_line: false,
        }
    }

    pub fn found(&mut self, bytes: &[u8]) -> bool {
        for &b in bytes {
            if matches!(b, b'\r' | b'\n') {
                if self.end_line() {
                    return true;
                }
                self.at_line_start = true;
                if self.sse_comment {
                    self.sse_comment = false;
                    continue;
                }
            } else {
                if self.line.len() < 64 * 1024 && !self.long_line {
                    self.line.push(b);
                } else {
                    self.long_line = true;
                }
                if self.at_line_start {
                    self.at_line_start = false;
                    if b == b':' {
                        // SSE comments carry arbitrary text and must not desynchronize JSON state.
                        if self.string && (self.flush() || self.fragments.end()) {
                            return true;
                        }
                        self.reset_json_state();
                        self.sse_comment = true;
                        continue;
                    }
                }
                if self.sse_comment {
                    continue;
                }
            }
            if !self.string {
                match b {
                    b'"' => {
                        self.string = true;
                        self.field = self.next_field.take();
                        self.name.clear();
                        self.single.0.clear();
                    }
                    b':' => self.next_field = self.last_name.take(),
                    b' ' | b'\r' | b'\n' | b'\t' => {}
                    _ => {
                        self.next_field = None;
                        self.last_name = None;
                    }
                }
                continue;
            }
            if let Some((v, n)) = self.unicode.take() {
                if let Some(d) = char::from(b).to_digit(16) {
                    let v = (v << 4) | d as u16;
                    if n < 3 {
                        self.unicode = Some((v, n + 1));
                    } else if (0xd800..=0xdbff).contains(&v) {
                        self.high_surrogate = Some(v);
                    } else {
                        let scalar = match (self.high_surrogate.take(), v) {
                            (Some(high), 0xdc00..=0xdfff) => {
                                0x10000
                                    + ((u32::from(high) - 0xd800) << 10)
                                    + (u32::from(v) - 0xdc00)
                            }
                            _ => u32::from(v),
                        };
                        if let Some(c) = char::from_u32(scalar) {
                            for &part in c.encode_utf8(&mut [0; 4]).as_bytes() {
                                self.byte(part);
                            }
                        }
                    }
                    if self.decoded.len() >= 4096 && self.flush() {
                        return true;
                    }
                    continue;
                }
                // Malformed \u escapes must not swallow a following quote or backslash.
                self.high_surrogate = None;
                self.escaped = false;
            }
            if self.escaped {
                self.escaped = false;
                if b == b'u' {
                    self.unicode = Some((0, 0));
                } else {
                    self.byte(match b {
                        b'n' => b'\n',
                        b'r' => b'\r',
                        b't' => b'\t',
                        b'f' => 12,
                        b'b' => 8,
                        _ => b,
                    });
                }
            } else if b == b'\\' {
                self.escaped = true;
            } else if b == b'"' {
                if self.flush() || self.fragments.end() {
                    return true;
                }
                self.string = false;
                self.last_name = FIELDS.iter().position(|&f| f == self.name);
                self.high_surrogate = None;
            } else {
                self.byte(b);
            }
            if self.decoded.len() >= 4096 && self.flush() {
                return true;
            }
        }
        false
    }

    fn reset_json_state(&mut self) {
        self.string = false;
        self.escaped = false;
        self.unicode = None;
        self.high_surrogate = None;
        self.decoded.clear();
        self.name.clear();
        self.last_name = None;
        self.next_field = None;
        self.field = None;
        self.single.0.clear();
    }

    fn byte(&mut self, b: u8) {
        self.decoded.push(b);
        if self.name.len() < 32 {
            self.name.push(b);
        }
    }

    fn flush(&mut self) -> bool {
        if self.field.is_some() {
            self.fragments.push(&self.decoded);
        }
        let found = self.single.found(self.matcher, &self.decoded)
            || self
                .field
                .is_some_and(|f| self.fields[f].found(self.matcher, &self.decoded));
        self.decoded.clear();
        found
    }

    fn end_line(&mut self) -> bool {
        let found = !self.long_line
            && std::str::from_utf8(&self.line).ok().is_some_and(|line| {
                bochi_ai_capture_text::event_text(line)
                    .iter()
                    .any(|m| self.transcript.found(self.matcher, m.text.as_bytes()))
            });
        self.line.clear();
        self.long_line = false;
        found
    }

    pub fn finish(&mut self) -> bool {
        self.flush() || self.fragments.end() || self.end_line()
    }
}
