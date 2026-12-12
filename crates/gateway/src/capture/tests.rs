use super::{
    Buffer, Work,
    buffer::MAX_CAPTURE_BYTES,
    sanitize::{self, Checked},
    secrets::Secrets,
};
use axum::http::HeaderMap;
use std::io::{Cursor, Read};

fn check(secrets: &Secrets, body: &[u8], interrupted: bool) -> Option<Vec<u8>> {
    let dir = tempfile::tempdir().unwrap();
    match sanitize::check(
        Box::new(Cursor::new(body.to_vec())),
        secrets,
        interrupted,
        dir.path(),
    )
    .unwrap()
    {
        Checked::Sensitive => None,
        Checked::Safe(mut r) => {
            let mut bytes = vec![];
            r.read_to_end(&mut bytes).unwrap();
            Some(bytes)
        }
    }
}

#[test]
fn redacts_exact_credentials_and_cuts_and_withholds_reconstructible_fragments() {
    let mut headers = HeaderMap::new();
    headers.insert("authorization", "Bearer caller-key".parse().unwrap());
    // Arbitrary cookies and unused secondary headers must not be ingested as secrets.
    headers.insert("cookie", "a=e; session=session-cookie".parse().unwrap());
    headers.insert("x-api-key", "unused-secondary-key".parse().unwrap());
    let mut secrets = Secrets::caller(&headers);
    secrets.add(b"provider-key");
    assert_eq!(
        check(
            &secrets,
            b"caller-key, session-cookie, unused-secondary-key, provider-key",
            false
        )
        .unwrap(),
        b"**********, session-cookie, unused-secondary-key, ************"
    );
    assert_eq!(
        check(&secrets, b"truncated: provider-k", true).unwrap(),
        b"truncated: **********"
    );
    for body in [
        r#"{"error":{"message":"provid\u0065r-key"}}"#,
        r#"data: {"choices":[{"delta":{"content":"provi"}}]}

data: {"choices":[{"delta":{"content":"der-key"}}]}

"#,
        r#"data: {"choices":[{"delta":{"reasoning_content":"provi"}}]}
data: {"choices":[{"delta":{"reasoning_content":"der-key"}}]}"#,
        r#"data: {"choices":[{"delta":{"reasoning":"provi"}}]}
data: {"choices":[{"delta":{"reasoning":"der-key"}}]}"#,
        r#"data: {"choices":[{"index":0,"delta":{"content":"provi"}}]}
data: {"choices":[{"index":1,"delta":{"content":"other lane"}}]}
data: {"choices":[{"index":0,"delta":{"content":"der-key"}}]}"#,
        r#"{"type":"response.output_text.delta","delta":"pro\u0076id"}
{"type":"response.output_text.delta","delta":"er-key"}"#,
    ] {
        assert!(check(&secrets, body.as_bytes(), false).is_none(), "{body}");
    }
}

#[test]
fn leftmost_longest_and_trailing_backslash_preserve_redaction_and_json_state() {
    let mut secrets = Secrets::default();
    secrets.add(b"short");
    assert!(secrets.patterns().is_empty());

    secrets.add(b"provider-key");
    secrets.add(b"provider-key-extended");
    secrets.add(br"secret-trail\");
    assert_eq!(
        check(&secrets, b"provider-key-extended", false).unwrap(),
        b"*********************"
    );
    // Trailing backslash must match JSON-escaped `secret-trail\\`, keeping string state intact.
    let body = br#"{"a":"secret-trail\\","b":"provid\u0065r-key"}"#;
    assert!(check(&secrets, body, false).is_none());

    // Malformed \u" and SSE comment lines with stray quotes must not break inspection.
    let malformed = br#"{"a":"\u","b":"provid\u0065r-key"}"#;
    assert!(check(&secrets, malformed, false).is_none());
    let sse_comment = b": keepalive \"unclosed quote\ndata: {\"delta\":\"provid\\u0065r-key\"}\n\n";
    assert!(check(&secrets, sse_comment, false).is_none());

    // Console session cookie is redacted only when no bearer/API key header is present.
    let mut cookie_headers = HeaderMap::new();
    cookie_headers.insert(
        "cookie",
        "__Host-bochi-session=console-session-token; theme=dark"
            .parse()
            .unwrap(),
    );
    let cookie_secrets = Secrets::caller(&cookie_headers);
    assert_eq!(
        check(&cookie_secrets, b"console-session-token dark", false).unwrap(),
        b"********************* dark"
    );
}

#[tokio::test]
async fn encrypted_spill_preserves_bodies_and_enforces_size_cap_and_omit_truncation() {
    let dir = tempfile::tempdir().unwrap();
    let mut a = Buffer::new(dir.path());
    let mut b = Buffer::new(dir.path());
    let block = vec![b'A'; 128 * 1024];
    let other = vec![b'B'; 128 * 1024];
    for _ in 0..16 {
        tokio::join!(a.append(&block), b.append(&other));
    }
    let (a_res, b_res) = tokio::join!(a.reader(), b.reader());
    // Read once the writers are idle: without O_TMPFILE a spill file is named until unlinked.
    assert!(dir.path().read_dir().unwrap().next().is_none());
    for (reader, expected) in [(a_res, b'A'), (b_res, b'B')] {
        let mut reader = reader.unwrap();
        let mut out = [0; 8192];
        let mut total = 0;
        loop {
            let n = reader.read(&mut out).unwrap();
            if n == 0 {
                break;
            }
            assert!(out[..n].iter().all(|&b| b == expected));
            total += n;
        }
        assert_eq!(total, 16 * 128 * 1024);
    }

    // Exceeding MAX_CAPTURE_BYTES truncates cleanly at the cap.
    let mut capped = Buffer::new(dir.path());
    let mib = vec![b'C'; 1024 * 1024];
    for _ in 0..34 {
        capped.append(&mib).await;
    }
    assert!(capped.truncated);
    let mut total = 0;
    let mut reader = capped.reader().await.unwrap();
    let mut out = [0; 16384];
    loop {
        let n = reader.read(&mut out).unwrap();
        if n == 0 {
            break;
        }
        total += n;
    }
    assert_eq!(total, MAX_CAPTURE_BYTES);

    // Omitting marks the buffer truncated, and missing spool dir reports an error.
    let mut omitted = Buffer::new(dir.path());
    omitted.omit("Credential management operation");
    assert!(omitted.truncated);

    let mut failed = Buffer::new(&dir.path().join("missing"));
    failed.append(&block).await;
    assert!(failed.reader().await.is_err());
}

#[test]
fn work_try_slot_drops_capture_when_saturated_without_blocking() {
    let work = Work::default();
    let held: Vec<_> = (0..64).map(|_| work.try_slot().unwrap()).collect();
    assert!(work.try_slot().is_none());
    drop(held);
    assert!(work.try_slot().is_some());
}
