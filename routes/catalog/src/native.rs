pub const NATIVE: &[(&str, &str, &str)] = &[
    ("POST", "/v1/messages", "createMessage"),
    ("POST", "/v1/messages/count_tokens", "countMessageTokens"),
    (
        "POST",
        "/v1beta/models/{model}:generateContent",
        "generateContent",
    ),
    (
        "POST",
        "/v1beta/models/{model}:streamGenerateContent",
        "streamGenerateContent",
    ),
    ("POST", "/v1beta/models/{model}:countTokens", "countTokens"),
    (
        "POST",
        "/v1beta/models/{model}:embedContent",
        "embedContent",
    ),
    (
        "POST",
        "/v1beta/models/{model}:batchEmbedContents",
        "batchEmbedContents",
    ),
    ("POST", "/v1beta/models/{model}:predict", "predict"),
    ("GET", "/v1beta/files", "listGeminiFiles"),
    ("GET", "/v1beta/files/{file}", "getGeminiFile"),
    ("DELETE", "/v1beta/files/{file}", "deleteGeminiFile"),
    ("POST", "/upload/v1beta/files", "uploadGeminiFile"),
];
