use super::error::Failure;
use axum::http::StatusCode;
use bochi_ai_wire_policy::TeamPolicyConfigData;
use std::{
    collections::HashMap,
    sync::{Arc, Mutex},
    time::Instant,
};

struct Window {
    start: Instant,
    requests: u32,
    tokens: u64,
    active: u32,
}
#[derive(Default)]
pub(crate) struct Limits(Mutex<HashMap<String, Window>>);
pub(crate) struct Permit {
    limits: Arc<Limits>,
    team: String,
}
impl Limits {
    /// Non-mutating check of concurrency and RPM before buffering a large request body.
    pub fn check_capacity(&self, team: &str, policy: &TeamPolicyConfigData) -> Result<(), Failure> {
        let map = self.0.lock().unwrap_or_else(|e| e.into_inner());
        let Some(w) = map.get(team) else {
            return Ok(());
        };
        let active_window = Instant::now().duration_since(w.start).as_secs() < 60;
        let requests = if active_window { w.requests } else { 0 };
        if policy.concurrency.is_some_and(|cap| w.active >= cap)
            || policy.rpm.is_some_and(|cap| requests >= cap)
        {
            return Err(Failure::Reject(
                StatusCode::TOO_MANY_REQUESTS,
                "team traffic limit reached",
            ));
        }
        Ok(())
    }

    /// Charges RPM and TPM without claiming a new concurrency slot (used inside an admitted WS).
    pub fn check_rate(
        &self,
        team: &str,
        policy: &TeamPolicyConfigData,
        tokens: u64,
    ) -> Result<(), Failure> {
        let mut map = self.0.lock().unwrap_or_else(|e| e.into_inner());
        let now = Instant::now();
        map.retain(|_, w| w.active > 0 || now.duration_since(w.start).as_secs() < 60);
        let w = map.entry(team.into()).or_insert(Window {
            start: now,
            requests: 0,
            tokens: 0,
            active: 0,
        });
        if now.duration_since(w.start).as_secs() >= 60 {
            w.start = now;
            w.requests = 0;
            w.tokens = 0;
        }
        if policy.rpm.is_some_and(|cap| w.requests >= cap)
            || policy
                .tpm
                .is_some_and(|cap| w.tokens.saturating_add(tokens) > u64::from(cap))
        {
            return Err(Failure::Reject(
                StatusCode::TOO_MANY_REQUESTS,
                "team traffic limit reached",
            ));
        }
        w.requests = w.requests.saturating_add(1);
        w.tokens = w.tokens.saturating_add(tokens);
        Ok(())
    }

    pub fn admit(
        self: &Arc<Self>,
        team: &str,
        policy: &TeamPolicyConfigData,
        tokens: u64,
    ) -> Result<Permit, Failure> {
        let mut map = self.0.lock().unwrap_or_else(|e| e.into_inner());
        let now = Instant::now();
        map.retain(|_, w| w.active > 0 || now.duration_since(w.start).as_secs() < 60);
        let w = map.entry(team.into()).or_insert(Window {
            start: now,
            requests: 0,
            tokens: 0,
            active: 0,
        });
        if now.duration_since(w.start).as_secs() >= 60 {
            w.start = now;
            w.requests = 0;
            w.tokens = 0
        }
        // A `None` limit is unlimited.
        if policy.concurrency.is_some_and(|cap| w.active >= cap)
            || policy.rpm.is_some_and(|cap| w.requests >= cap)
            || policy
                .tpm
                .is_some_and(|cap| w.tokens.saturating_add(tokens) > u64::from(cap))
        {
            return Err(Failure::Reject(
                StatusCode::TOO_MANY_REQUESTS,
                "team traffic limit reached",
            ));
        }
        w.active = w.active.saturating_add(1);
        w.requests = w.requests.saturating_add(1);
        w.tokens = w.tokens.saturating_add(tokens);
        Ok(Permit {
            limits: self.clone(),
            team: team.into(),
        })
    }
}
impl Drop for Permit {
    fn drop(&mut self) {
        if let Some(w) = self
            .limits
            .0
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .get_mut(&self.team)
        {
            w.active = w.active.saturating_sub(1)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::Limits;
    use bochi_ai_wire_policy::TeamPolicyConfigData;
    use std::sync::Arc;

    #[test]
    fn a_set_limit_refuses_and_an_unset_one_admits() {
        let limits = Arc::new(Limits::default());
        let capped = TeamPolicyConfigData {
            rpm: Some(2),
            tpm: None,
            concurrency: None,
            ..Default::default()
        };
        let _a = limits.admit("capped", &capped, 1_000_000).ok().unwrap();
        let _b = limits.admit("capped", &capped, 1_000_000).ok().unwrap();
        assert!(limits.admit("capped", &capped, 1).is_err());
        let open = TeamPolicyConfigData {
            rpm: None,
            tpm: None,
            concurrency: None,
            ..Default::default()
        };
        let held: Vec<_> = (0..50)
            .map(|_| {
                limits
                    .admit("open", &open, u64::from(u32::MAX))
                    .ok()
                    .unwrap()
            })
            .collect();
        assert_eq!(held.len(), 50);
    }

    #[test]
    fn concurrency_frees_when_a_permit_drops() {
        let limits = Arc::new(Limits::default());
        let policy = TeamPolicyConfigData {
            concurrency: Some(1),
            rpm: None,
            ..Default::default()
        };
        let first = limits.admit("team", &policy, 1).ok().unwrap();
        assert!(limits.admit("team", &policy, 1).is_err());
        assert!(limits.check_capacity("team", &policy).is_err());
        // check_rate still enforces RPM/TPM without tripping concurrency on an admitted socket.
        assert!(limits.check_rate("team", &policy, 1).is_ok());
        drop(first);
        assert!(limits.check_capacity("team", &policy).is_ok());
        assert!(limits.admit("team", &policy, 1).is_ok());
    }
}
