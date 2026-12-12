// Named lanes and tool calls can interleave. Remember viable token prefixes while unrelated events pass.
pub(super) struct Fragments<'a> {
    patterns: Vec<Pattern<'a>>,
    limit: usize,
    first: Vec<u8>,
    last: Vec<u8>,
    length: usize,
}
struct Pattern<'a> {
    secret: &'a [u8],
    prefixes: Vec<bool>,
    fallback: Vec<usize>,
}
impl<'a> Fragments<'a> {
    pub fn new(secrets: &'a [Vec<u8>]) -> Self {
        let patterns = secrets
            .iter()
            .map(|s| {
                let mut fallback = vec![0; s.len()];
                for i in 1..s.len() {
                    let mut j = fallback[i - 1];
                    while j > 0 && s[i] != s[j] {
                        j = fallback[j - 1];
                    }
                    fallback[i] = j + usize::from(s[i] == s[j]);
                }
                Pattern {
                    secret: s,
                    prefixes: vec![false; s.len()],
                    fallback,
                }
            })
            .collect();
        Self {
            patterns,
            limit: secrets.iter().map(Vec::len).max().unwrap_or(0),
            first: vec![],
            last: vec![],
            length: 0,
        }
    }
    pub fn push(&mut self, bytes: &[u8]) {
        self.length = self.length.saturating_add(bytes.len());
        self.first
            .extend_from_slice(&bytes[..bytes.len().min(self.limit - self.first.len())]);
        if bytes.len() >= self.limit {
            self.last.clear();
            self.last
                .extend_from_slice(&bytes[bytes.len() - self.limit..]);
        } else {
            let drop = (self.last.len() + bytes.len()).saturating_sub(self.limit);
            self.last.copy_within(drop.., 0);
            self.last.truncate(self.last.len() - drop);
            self.last.extend_from_slice(bytes);
        }
    }
    pub fn end(&mut self) -> bool {
        if self.length == 0 {
            return false;
        }
        for p in &mut self.patterns {
            for i in (1..p.secret.len()).rev() {
                if !p.prefixes[i] {
                    continue;
                }
                let remaining = &p.secret[i..];
                if self.first.starts_with(remaining) {
                    return true;
                }
                if self.length < remaining.len() && remaining.starts_with(&self.first) {
                    p.prefixes[i + self.length] = true;
                }
            }
            let mut matched = 0;
            for &b in &self.last {
                while matched > 0 && b != p.secret[matched] {
                    matched = p.fallback[matched - 1];
                }
                matched += usize::from(b == p.secret[matched]);
                if matched == p.secret.len() {
                    return true;
                }
            }
            while matched > 0 {
                p.prefixes[matched] = true;
                matched = p.fallback[matched - 1];
            }
        }
        self.first.clear();
        self.last.clear();
        self.length = 0;
        false
    }
}
