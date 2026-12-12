use axum::http::HeaderMap;

const MIN_SECRET_LEN: usize = 8;
const MAX_SECRET_LEN: usize = 4096;
const MAX_PATTERNS: usize = 32;

#[derive(Default)]
pub(super) struct Secrets(Vec<Vec<u8>>);

impl Secrets {
    /// Extracts only the primary authenticating caller credential, ignoring arbitrary cookies.
    pub fn caller(headers: &HeaderMap) -> Self {
        let mut secrets = Self::default();
        if let Some(value) = headers.get("authorization") {
            let raw = value.as_bytes();
            // Provider error bodies sometimes echo just the token, without its scheme.
            let token = raw
                .splitn(2, |b| *b == b' ')
                .last()
                .unwrap_or(raw)
                .trim_ascii();
            secrets.add(token);
        } else if let Some(value) = headers
            .get("x-api-key")
            .or_else(|| headers.get("x-goog-api-key"))
        {
            secrets.add(value.as_bytes().trim_ascii());
        } else if let Some(token) = bochi_ai_access::cookie_value(headers, "__Host-bochi-session") {
            secrets.add(token.as_bytes());
        }
        secrets
    }

    pub fn add(&mut self, secret: &[u8]) {
        if secret.len() < MIN_SECRET_LEN
            || secret.len() > MAX_SECRET_LEN
            || self.0.len() + 2 > MAX_PATTERNS
            || self.0.iter().any(|v| v == secret)
        {
            return;
        }
        self.0.push(secret.to_vec());
        if let Ok(raw) = std::str::from_utf8(secret) {
            let quoted = serde_json::to_string(raw).expect("strings serialize");
            let escaped = &quoted.as_bytes()[1..quoted.len() - 1];
            if escaped != secret && !self.0.iter().any(|v| v == escaped) {
                self.0.push(escaped.to_vec());
            }
        }
    }

    pub(super) fn patterns(&self) -> &[Vec<u8>] {
        &self.0
    }

    pub(super) fn mask_tail(&self, body: &mut [u8]) {
        let tail = self
            .0
            .iter()
            .map(|s| trailing_prefix(body, s))
            .max()
            .unwrap_or(0);
        let start = body.len() - tail;
        body[start..].fill(b'*');
    }
}

// A cut inside a token must hide its prefix even when the remaining bytes never arrive.
fn trailing_prefix(body: &[u8], secret: &[u8]) -> usize {
    if secret.is_empty() {
        return 0;
    }
    let window = &body[body.len().saturating_sub(secret.len())..];
    if !window.contains(&secret[0]) {
        return 0;
    }
    let mut prefix = vec![0; secret.len()];
    let advance = |mut matched: usize, b: u8, prefix: &[usize]| {
        while matched > 0 && secret[matched] != b {
            matched = prefix[matched - 1];
        }
        matched + usize::from(secret[matched] == b)
    };
    for i in 1..secret.len() {
        prefix[i] = advance(prefix[i - 1], secret[i], &prefix);
    }
    window
        .iter()
        .fold(0, |matched, &b| advance(matched, b, &prefix))
}
