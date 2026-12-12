use std::fmt;

/// Where a model sends requests: one provider, or a subscription pool that picks an account.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Target {
    Provider(String),
    Pool(String),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub(crate) enum TargetKind {
    Provider,
    Pool,
}

impl TargetKind {
    pub(crate) const fn code(self) -> &'static str {
        match self {
            Self::Provider => "provider",
            Self::Pool => "pool",
        }
    }
    pub(crate) fn from_code(code: &str) -> Self {
        if code == "pool" {
            Self::Pool
        } else {
            Self::Provider
        }
    }
}

impl Target {
    /// Reads the stored `provider:<id>` or `pool:<id>`; anything else is not a target.
    pub(crate) fn parse(stored: &str) -> Option<Self> {
        let (kind, id) = stored.split_once(':')?;
        if id.is_empty() {
            return None;
        }
        match kind {
            "provider" => Some(Self::Provider(id.to_owned())),
            "pool" => Some(Self::Pool(id.to_owned())),
            _ => None,
        }
    }
    pub(crate) fn new(kind: TargetKind, id: &str) -> Option<Self> {
        (!id.is_empty()).then(|| match kind {
            TargetKind::Provider => Self::Provider(id.to_owned()),
            TargetKind::Pool => Self::Pool(id.to_owned()),
        })
    }
    pub(crate) fn kind(&self) -> TargetKind {
        match self {
            Self::Provider(_) => TargetKind::Provider,
            Self::Pool(_) => TargetKind::Pool,
        }
    }
    pub(crate) fn id(&self) -> &str {
        match self {
            Self::Provider(id) | Self::Pool(id) => id,
        }
    }
    /// A pool routes to subscription accounts, whose plan already pays for the tokens.
    pub(crate) fn is_covered(&self) -> bool {
        matches!(self, Self::Pool(_))
    }
}

impl fmt::Display for Target {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}:{}", self.kind().code(), self.id())
    }
}

#[cfg(test)]
mod tests {
    use super::{Target, TargetKind};

    #[test]
    fn stored_targets_round_trip_and_junk_is_refused() {
        let pool = Target::parse("pool:claude-max").unwrap();
        assert_eq!(pool, Target::Pool("claude-max".into()));
        assert!(pool.is_covered());
        assert_eq!(pool.to_string(), "pool:claude-max");
        assert_eq!(
            Target::new(TargetKind::Provider, "llama").map(|t| t.to_string()),
            Some("provider:llama".into())
        );
        for junk in ["", "pool:", "team:x", "llama"] {
            assert_eq!(Target::parse(junk), None, "{junk}");
        }
    }
}
