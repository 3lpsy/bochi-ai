use crate::{NATIVE, OPENAI};

fn is_matching_segment(pattern: &str, text: &str) -> bool {
    if !pattern.contains('{') {
        return pattern == text;
    }
    let Some((_, suffix)) = pattern.split_once('}') else {
        return false;
    };
    text.strip_prefix(pattern.split_once('{').unwrap().0)
        .and_then(|v| v.strip_suffix(suffix))
        .is_some_and(|v| {
            !v.is_empty()
                && v.bytes()
                    .all(|c| c.is_ascii_alphanumeric() || matches!(c, b'_' | b'-' | b'.' | b':'))
                && v != "."
                && v != ".."
        })
}
fn matching(method: &str, path: &str) -> Option<(&'static str, &'static str)> {
    OPENAI
        .iter()
        .chain(NATIVE)
        .find(|(m, p, _)| {
            if *m != method {
                return false;
            }
            let mut segments = path.split('/');
            p.split('?').next().unwrap().split('/').all(|pattern| {
                segments
                    .next()
                    .is_some_and(|v| is_matching_segment(pattern, v))
            }) && segments.next().is_none()
        })
        .map(|(_, template, name)| (*template, *name))
}
pub fn operation(method: &str, path: &str) -> Option<&'static str> {
    matching(method, path).map(|(_, name)| name)
}
pub fn route_template(method: &str, path: &str) -> Option<&'static str> {
    matching(method, path).map(|(template, _)| template)
}
pub fn is_inference(path: &str) -> bool {
    matches!(
        path,
        "/v1/chat/completions"
            | "/v1/completions"
            | "/v1/embeddings"
            | "/v1/responses"
            | "/v1/responses/compact"
            | "/v1/responses/input_tokens"
            | "/v1/moderations"
            | "/v1/audio/speech"
            | "/v1/audio/transcriptions"
            | "/v1/audio/translations"
            | "/v1/images/edits"
            | "/v1/images/generations"
            | "/v1/images/variations"
            | "/v1/messages"
            | "/v1/messages/count_tokens"
    ) || path.starts_with("/v1beta/models/")
}
