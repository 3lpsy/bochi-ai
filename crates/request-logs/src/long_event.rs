// Oversized event strings can cross disk chunks. Decode only message fields and retain at most one small text block.
#[derive(Default, PartialEq)]
enum Token {
    #[default]
    Outside,
    Key,
    Role,
    Text,
    Other,
}

#[derive(Default)]
pub(super) struct LongEvent {
    token: Token,
    after_colon: bool,
    key: Vec<u8>,
    value: Vec<u8>,
    escape: Vec<u8>,
}

fn is_high_surrogate(a: u8, b: u8) -> bool {
    a.eq_ignore_ascii_case(&b'd') && matches!(b, b'8' | b'9' | b'a' | b'A' | b'b' | b'B')
}

impl LongEvent {
    fn decode_escape(&mut self, seq: &[u8]) {
        if self.token == Token::Other {
            return;
        }
        let mut literal = Vec::with_capacity(seq.len() + 2);
        literal.push(b'"');
        literal.extend_from_slice(seq);
        literal.push(b'"');
        if let Ok(decoded) = serde_json::from_slice::<String>(&literal) {
            self.append(decoded.as_bytes());
        } else if seq.len() == 12 {
            // High surrogate followed by a non-low-surrogate `\uXXXX`: decode the second unit alone.
            literal.clear();
            literal.push(b'"');
            literal.extend_from_slice(&seq[6..12]);
            literal.push(b'"');
            if let Ok(decoded) = serde_json::from_slice::<String>(&literal) {
                self.append(decoded.as_bytes());
            }
        }
    }

    pub fn feed(&mut self, bytes: &[u8], mut emit: impl FnMut(&[u8], bool) -> bool) -> bool {
        for &byte in bytes {
            if self.token == Token::Outside {
                match byte {
                    b':' => self.after_colon = true,
                    b'"' => {
                        self.token = if self.after_colon {
                            match self.key.as_slice() {
                                b"role" => Token::Role,
                                b"text" | b"content" | b"input" | b"output_text" | b"refusal"
                                | b"delta" | b"partial_json" | b"arguments" | b"thinking"
                                | b"reasoning_content" | b"reasoning" | b"transcript" => {
                                    Token::Text
                                }
                                _ => Token::Other,
                            }
                        } else {
                            self.key.clear();
                            Token::Key
                        };
                        self.value.clear();
                        self.after_colon = false;
                    }
                    b if !b.is_ascii_whitespace() => self.after_colon = false,
                    _ => {}
                }
                continue;
            }
            if !self.escape.is_empty() && self.consume_escape(byte) {
                if self.token == Token::Text && self.value.len() >= 8192 {
                    if emit(&self.value, false) {
                        return true;
                    }
                    self.value.clear();
                }
                continue;
            }
            if byte == b'\\' {
                self.escape.push(byte);
            } else if byte == b'"' {
                if matches!(self.token, Token::Text | Token::Role)
                    && emit(&self.value, self.token == Token::Role)
                {
                    return true;
                }
                self.value.clear();
                self.token = Token::Outside;
            } else {
                self.append(std::slice::from_ref(&byte));
            }
            if self.token == Token::Text && self.value.len() >= 8192 {
                if emit(&self.value, false) {
                    return true;
                }
                self.value.clear();
            }
        }
        if self.token == Token::Text && !self.value.is_empty() {
            if emit(&self.value, false) {
                return true;
            }
            self.value.clear();
        }
        false
    }

    /// Returns `true` if `byte` was consumed by the escape sequence, or `false` to re-process `byte`.
    fn consume_escape(&mut self, byte: u8) -> bool {
        let len = self.escape.len();
        if len == 6 {
            if byte != b'\\' {
                // Lone high surrogate: discard it and re-process `byte` normally.
                self.escape.clear();
                return false;
            }
            self.escape.push(byte);
            return true;
        }
        if len == 7 && byte != b'u' {
            // High surrogate followed by a non-`\u` escape: drop the lone surrogate and decode the new escape.
            let seq = [b'\\', byte];
            self.escape.clear();
            self.decode_escape(&seq);
            return true;
        }
        if matches!(len, 2..=5 | 8..=11) && !byte.is_ascii_hexdigit() {
            self.escape.clear();
            return false;
        }
        self.escape.push(byte);
        let complete = match self.escape.as_slice() {
            [_, ch] if *ch != b'u' => true,
            [_, b'u', a, b, _, _] => !is_high_surrogate(*a, *b),
            seq => seq.len() >= 12,
        };
        if complete {
            let seq = std::mem::take(&mut self.escape);
            self.decode_escape(&seq);
        }
        true
    }

    fn append(&mut self, bytes: &[u8]) {
        match self.token {
            Token::Key if self.key.len() < 64 => self.key.extend_from_slice(bytes),
            Token::Role if self.value.len() < 64 => self.value.extend_from_slice(bytes),
            Token::Text => self.value.extend_from_slice(bytes),
            _ => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::LongEvent;

    fn collect(input: &[u8]) -> Vec<String> {
        let mut parser = LongEvent::default();
        let mut out = Vec::new();
        parser.feed(input, |piece, is_role| {
            if !is_role {
                out.push(String::from_utf8_lossy(piece).into_owned());
            }
            false
        });
        out
    }

    #[test]
    fn lone_high_surrogate_does_not_swallow_following_quote_or_text() {
        let end_quote = br#"{"text":"hi\uD800","content":"after"}"#;
        assert_eq!(collect(end_quote), vec!["hi", "after"]);

        let plain_text = br#"{"text":"a\uD800hello"}"#;
        assert_eq!(collect(plain_text), vec!["ahello"]);

        let next_escape = br#"{"text":"a\uD800\nb"}"#;
        assert_eq!(collect(next_escape), vec!["a\nb"]);

        let non_low_unicode = br#"{"text":"a\uD800\u0062"}"#;
        assert_eq!(collect(non_low_unicode), vec!["ab"]);

        let valid_pair = br#"{"text":"ok\uD83D\uDE00!"}"#;
        assert_eq!(collect(valid_pair), vec!["ok😀!"]);
    }
}
