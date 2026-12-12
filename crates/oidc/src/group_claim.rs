use crate::Error;
use serde_json::{Map, Value};
use std::collections::BTreeSet;

const MAX_GROUPS: usize = 512;
const MAX_GRANTS: usize = 512;
const PROJECT_ROLES: &str = "urn:zitadel:iam:org:project:";

pub struct GroupClaim<'a> {
    name: &'a str,
    organization: Option<&'a str>,
}

fn is_id(value: &str) -> bool {
    (1..=128).contains(&value.len())
        && value
            .bytes()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, b'-' | b'_' | b'.'))
}

fn is_group(value: &str) -> bool {
    !value.trim().is_empty() && value.len() <= 256 && !value.chars().any(char::is_control)
}

impl<'a> GroupClaim<'a> {
    pub fn new(name: &'a str, organization: Option<&'a str>) -> Result<Self, Error> {
        if !is_group(name) {
            return Err(Error);
        }
        if let Some(id) = organization {
            let suffix = name.strip_prefix(PROJECT_ROLES).ok_or(Error)?;
            if !is_id(id)
                || !(suffix == "roles" || suffix.strip_suffix(":roles").is_some_and(is_id))
            {
                return Err(Error);
            }
        }
        Ok(Self { name, organization })
    }

    pub(crate) fn groups(&self, userinfo: &Value) -> Result<Vec<String>, Error> {
        let Some(claim) = userinfo.get(self.name) else {
            return Ok(Vec::new());
        };
        if let Some(organization) = self.organization {
            return project_roles(claim, organization);
        }
        let groups = claim
            .as_array()
            .filter(|list| list.len() <= MAX_GROUPS)
            .ok_or(Error)?;
        groups
            .iter()
            .map(|entry| {
                entry
                    .as_str()
                    .filter(|group| group.len() <= 256)
                    .map(str::to_owned)
                    .ok_or(Error)
            })
            .collect()
    }
}

#[derive(Default)]
struct ProjectGrants<'a> {
    roles: BTreeSet<&'a str>,
    role_count: usize,
    grant_count: usize,
}

impl<'a> ProjectGrants<'a> {
    fn read(&mut self, roles: &'a Map<String, Value>, trusted: &str) -> Result<(), Error> {
        self.role_count += roles.len();
        if self.role_count > MAX_GROUPS {
            return Err(Error);
        }
        for (role, organizations) in roles {
            if !is_group(role) {
                return Err(Error);
            }
            let organizations = organizations.as_object().ok_or(Error)?;
            self.grant_count += organizations.len();
            if self.grant_count > MAX_GRANTS {
                return Err(Error);
            }
            for (id, domain) in organizations {
                if !is_id(id)
                    || !domain.as_str().is_some_and(|domain| {
                        (1..=253).contains(&domain.len())
                            && !domain.chars().any(|c| c.is_control() || c.is_whitespace())
                    })
                {
                    return Err(Error);
                }
                if id == trusted {
                    self.roles.insert(role);
                }
            }
        }
        Ok(())
    }
}

fn project_roles(claim: &Value, trusted: &str) -> Result<Vec<String>, Error> {
    let mut grants = ProjectGrants::default();
    match claim {
        Value::Object(roles) => grants.read(roles, trusted)?,
        Value::Array(objects) if objects.len() <= MAX_GROUPS => {
            for roles in objects {
                grants.read(roles.as_object().ok_or(Error)?, trusted)?;
            }
        }
        _ => return Err(Error),
    }
    Ok(grants.roles.into_iter().map(str::to_owned).collect())
}
