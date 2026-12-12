# Capture text

The request reader and content search use this crate to decode role-labelled text from chat messages, Responses, Anthropic and Gemini documents, SSE data lines and WebSocket events. It runs on native Rust and WebAssembly.

`messages` reads a document or stream. `event_text` decodes a single event for streaming consumers. Binary attachments and unrecognized content remain available in the raw capture.
