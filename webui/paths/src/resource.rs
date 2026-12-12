use std::{fmt, str::FromStr};

/// A console resource with list, create, detail and edit pages under `/<slug>`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Resource {
    Keys,
    Teams,
    Users,
    Budgets,
    Models,
    Providers,
    Subscriptions,
    Pools,
    Policies,
    Requests,
    Quotas,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UnknownResource;
impl fmt::Display for UnknownResource {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("unknown resource")
    }
}

impl Resource {
    pub const ALL: [Resource; 11] = [
        Self::Keys,
        Self::Teams,
        Self::Users,
        Self::Budgets,
        Self::Models,
        Self::Providers,
        Self::Subscriptions,
        Self::Pools,
        Self::Policies,
        Self::Requests,
        Self::Quotas,
    ];

    pub const fn slug(self) -> &'static str {
        match self {
            Self::Keys => "keys",
            Self::Teams => "teams",
            Self::Users => "users",
            Self::Budgets => "budgets",
            Self::Models => "models",
            Self::Providers => "providers",
            Self::Subscriptions => "subscriptions",
            Self::Pools => "pools",
            Self::Policies => "policies",
            Self::Requests => "requests",
            Self::Quotas => "quotas",
        }
    }

    /// The one name used in the nav, titles, buttons and toasts.
    pub const fn plural(self) -> &'static str {
        match self {
            Self::Keys => "Virtual keys",
            Self::Teams => "Teams",
            Self::Users => "Users",
            Self::Budgets => "Budgets",
            Self::Models => "Models",
            Self::Providers => "Providers",
            Self::Subscriptions => "Subscriptions",
            Self::Pools => "Pools",
            Self::Policies => "Policies",
            Self::Requests => "Request logs",
            Self::Quotas => "Quotas",
        }
    }

    pub const fn singular(self) -> &'static str {
        match self {
            Self::Keys => "virtual key",
            Self::Teams => "team",
            Self::Users => "user",
            Self::Budgets => "budget",
            Self::Models => "model",
            Self::Providers => "provider",
            Self::Subscriptions => "subscription",
            Self::Pools => "pool",
            Self::Policies => "policy",
            Self::Requests => "request",
            Self::Quotas => "quota",
        }
    }

    /// Read-only resources have no create or edit page.
    pub const fn is_editable(self) -> bool {
        !matches!(self, Self::Requests | Self::Quotas)
    }

    pub fn list(self) -> String {
        format!("/{}", self.slug())
    }
    pub fn create(self) -> String {
        format!("/{}/new", self.slug())
    }
    pub fn create_from(self, preset: &str) -> String {
        format!("{}/{}", self.create(), segment(preset))
    }
    pub fn detail(self, id: &str) -> String {
        format!("/{}/{}", self.slug(), segment(id))
    }
    pub fn edit(self, id: &str) -> String {
        format!("{}/edit", self.detail(id))
    }
}

impl fmt::Display for Resource {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.slug())
    }
}

impl FromStr for Resource {
    type Err = UnknownResource;
    fn from_str(slug: &str) -> Result<Self, Self::Err> {
        Self::ALL
            .into_iter()
            .find(|resource| resource.slug() == slug)
            .ok_or(UnknownResource)
    }
}

fn segment(id: &str) -> String {
    url::form_urlencoded::byte_serialize(id.as_bytes())
        .collect::<String>()
        .replace('+', "%20")
}

#[cfg(test)]
mod tests {
    use super::Resource;

    #[test]
    fn slugs_round_trip_and_ids_stay_one_segment() {
        for resource in Resource::ALL {
            assert_eq!(resource.slug().parse::<Resource>(), Ok(resource));
        }
        assert!("settings".parse::<Resource>().is_err());
        assert_eq!(Resource::Keys.detail("vk-1"), "/keys/vk-1");
        assert_eq!(Resource::Teams.edit("a/b c"), "/teams/a%2Fb%20c/edit");
        assert_eq!(Resource::Pools.create(), "/pools/new");
    }
}
