use crate::ProviderKind;
use serde::{Deserialize, Serialize};

/// A subscription tier. Accounts and pools join on it, so it is a closed set per provider kind.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SubscriptionPlan {
    Free,
    Plus,
    Pro,
    #[serde(rename = "max_5x")]
    Max5x,
    #[serde(rename = "max_20x")]
    Max20x,
    Team,
    Business,
    Enterprise,
    Edu,
    Ultra,
}

const CLAUDE: &[SubscriptionPlan] = &[
    SubscriptionPlan::Pro,
    SubscriptionPlan::Max5x,
    SubscriptionPlan::Max20x,
    SubscriptionPlan::Team,
    SubscriptionPlan::Enterprise,
];
const CODEX: &[SubscriptionPlan] = &[
    SubscriptionPlan::Free,
    SubscriptionPlan::Plus,
    SubscriptionPlan::Pro,
    SubscriptionPlan::Business,
    SubscriptionPlan::Team,
    SubscriptionPlan::Enterprise,
    SubscriptionPlan::Edu,
    SubscriptionPlan::Ultra,
];

// Google sells Antigravity on its consumer AI plans; Plus shares the free allowance.
const ANTIGRAVITY: &[SubscriptionPlan] = &[
    SubscriptionPlan::Free,
    SubscriptionPlan::Pro,
    SubscriptionPlan::Ultra,
];

impl SubscriptionPlan {
    pub const NAMES: &[&str] = &[
        "free",
        "plus",
        "pro",
        "max_5x",
        "max_20x",
        "team",
        "business",
        "enterprise",
        "edu",
        "ultra",
    ];
    pub const fn name(self) -> &'static str {
        match self {
            Self::Free => "free",
            Self::Plus => "plus",
            Self::Pro => "pro",
            Self::Max5x => "max_5x",
            Self::Max20x => "max_20x",
            Self::Team => "team",
            Self::Business => "business",
            Self::Enterprise => "enterprise",
            Self::Edu => "edu",
            Self::Ultra => "ultra",
        }
    }
    pub const fn label(self) -> &'static str {
        match self {
            Self::Free => "Free",
            Self::Plus => "Plus",
            Self::Pro => "Pro",
            Self::Max5x => "Max 5x",
            Self::Max20x => "Max 20x",
            Self::Team => "Team",
            Self::Business => "Business",
            Self::Enterprise => "Enterprise",
            Self::Edu => "Edu",
            Self::Ultra => "Ultra",
        }
    }
    /// The plans a provider kind sells, in the order a picker shows them.
    pub const fn offered_by(kind: ProviderKind) -> &'static [Self] {
        match kind {
            ProviderKind::Claude => CLAUDE,
            ProviderKind::Codex => CODEX,
            ProviderKind::Antigravity => ANTIGRAVITY,
            ProviderKind::Compatible => &[],
        }
    }
    pub fn is_offered_by(self, kind: ProviderKind) -> bool {
        Self::offered_by(kind).contains(&self)
    }
    pub fn from_name(name: &str) -> Option<Self> {
        Self::NAMES.iter().position(|n| *n == name).map(|i| ALL[i])
    }
}

const ALL: [SubscriptionPlan; 10] = [
    SubscriptionPlan::Free,
    SubscriptionPlan::Plus,
    SubscriptionPlan::Pro,
    SubscriptionPlan::Max5x,
    SubscriptionPlan::Max20x,
    SubscriptionPlan::Team,
    SubscriptionPlan::Business,
    SubscriptionPlan::Enterprise,
    SubscriptionPlan::Edu,
    SubscriptionPlan::Ultra,
];
