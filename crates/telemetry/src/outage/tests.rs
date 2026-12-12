use std::io::{self, Write};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use opentelemetry_sdk::error::OTelSdkError;

use super::Outage;

#[derive(Clone, Default)]
struct Lines(Arc<Mutex<Vec<u8>>>);

impl Write for Lines {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        self.0.lock().unwrap().extend_from_slice(bytes);
        Ok(bytes.len())
    }
    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

#[test]
fn an_outage_is_a_few_lines_that_say_where_why_and_how_much() {
    let lines = Lines::default();
    let writer = lines.clone();
    let subscriber = tracing_subscriber::fmt()
        .without_time()
        .with_ansi(false)
        .with_writer(move || writer.clone())
        .finish();
    let _guard = tracing::subscriber::set_default(subscriber);
    let mut outage = Outage::default();
    // Nothing was lost, so there is nothing to recover from.
    outage.exported("collector.example");
    let refused = OTelSdkError::InternalFailure("the collector answered 503".to_owned());
    for _ in 0..9 {
        outage.failed("collector.example", &refused, 32);
    }
    outage.failed(
        "collector.example",
        &OTelSdkError::Timeout(Duration::from_secs(2)),
        4,
    );
    assert_eq!(outage.failed_batches(), 10);
    outage.exported("collector.example");
    outage.exported("collector.example");
    let text = String::from_utf8(lines.0.lock().unwrap().clone()).unwrap();
    let said: Vec<&str> = text.lines().collect();
    // Batches 1, 2, 4 and 8 of ten are said, then the recovery, once.
    assert_eq!(said.len(), 5, "{text}");
    for (line, batches) in said[..4].iter().zip([1, 2, 4, 8]) {
        assert!(line.contains("WARN") && line.contains("Telemetry export failed"));
        assert!(
            line.contains(&format!("failed_batches={batches}")),
            "{line}"
        );
    }
    assert!(
        said[0].contains("endpoint_host=\"collector.example\"")
            || said[0].contains("endpoint_host=collector.example")
    );
    assert!(said[0].contains("the collector answered 503") && said[0].contains("dropped_spans=32"));
    assert!(said[4].contains("INFO") && said[4].contains("Telemetry export recovered"));
    assert!(said[4].contains("failed_batches=10") && said[4].contains("dropped_spans=292"));
    assert_eq!(outage.failed_batches(), 0);
}
