use bochi_ai_webui_client::FieldErrors;
use bochi_ai_webui_paths::id_problem;
use bochi_ai_wire_directory::native::{UserData, UserEditData, UserStoreData};
use bochi_ai_wire_session::ConsoleRole;

/// What the operator typed on the user form, before it becomes a request.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub(crate) struct UserDraft {
    pub id: String,
    pub name: String,
    pub email: String,
    pub role: String,
}

impl Default for UserDraft {
    fn default() -> Self {
        Self {
            id: String::new(),
            name: String::new(),
            email: String::new(),
            role: "member".into(),
        }
    }
}

impl UserDraft {
    pub(crate) fn from_user(id: &str, user: &UserData) -> Self {
        Self {
            id: id.to_owned(),
            name: user.name.clone().unwrap_or_default(),
            email: user.email.clone().unwrap_or_default(),
            role: role_code(&user.role).into(),
        }
    }

    /// Checks every field and reports each problem on its wire field name.
    pub(crate) fn check(&self, creating: bool) -> Result<(String, UserEditData), FieldErrors> {
        let mut errors = FieldErrors::default();
        let id = self.id.trim();
        if creating && let Some(problem) = id_problem(id) {
            errors.insert("id", problem);
        }
        let name = self.name.trim();
        if name.len() > 256 || name.chars().any(char::is_control) {
            errors.insert("name", "Use up to 256 characters on one line.");
        }
        let email = self.email.trim();
        if !email.is_empty() && !is_email(email) {
            errors.insert("email", "Enter an address such as ada@example.com.");
        }
        let role = match self.role.as_str() {
            "member" => ConsoleRole::Member,
            "team_admin" => ConsoleRole::TeamAdmin,
            "gateway_admin" => ConsoleRole::GatewayAdmin,
            _ => {
                errors.insert("role", "Choose a role.");
                ConsoleRole::Member
            }
        };
        if !errors.is_empty() {
            return Err(errors);
        }
        let text = |value: &str| Some(Some(value.to_owned()).filter(|v| !v.is_empty()));
        Ok((
            id.to_owned(),
            UserEditData {
                role: Some(role),
                name: text(name),
                email: text(email),
                ..Default::default()
            },
        ))
    }
}

pub(crate) fn create(id: String, data: UserEditData) -> UserStoreData {
    UserStoreData { id, data }
}

pub(crate) const fn role_code(role: &ConsoleRole) -> &'static str {
    match role {
        ConsoleRole::Member => "member",
        ConsoleRole::TeamAdmin => "team_admin",
        ConsoleRole::GatewayAdmin => "gateway_admin",
    }
}

// The gateway's rule: one `@`, a dotted domain, no spaces.
fn is_email(value: &str) -> bool {
    value.len() <= 254
        && !value.chars().any(|c| c.is_control() || c.is_whitespace())
        && value.split_once('@').is_some_and(|(local, domain)| {
            !local.is_empty()
                && !domain.contains('@')
                && domain.contains('.')
                && !domain.starts_with('.')
                && !domain.ends_with('.')
        })
}

#[cfg(test)]
mod tests {
    use super::UserDraft;

    #[test]
    fn drafts_check_the_id_email_and_role() {
        let draft = UserDraft {
            id: "new".into(),
            email: "ada".into(),
            role: "owner".into(),
            ..Default::default()
        };
        let errors = draft.check(true).err().unwrap();
        for field in ["id", "email", "role"] {
            assert!(errors.get(field).is_some(), "{field}");
        }
        let draft = UserDraft {
            id: "ada".into(),
            email: "ada@example.com".into(),
            ..Default::default()
        };
        let (id, edit) = draft.check(true).ok().unwrap();
        assert_eq!(id, "ada");
        assert_eq!(edit.email, Some(Some("ada@example.com".into())));
        assert_eq!(edit.name, Some(None));
    }
}
