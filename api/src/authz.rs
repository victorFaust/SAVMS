//! Permission catalogue and scoped permission checks.

use serde::Serialize;
use utoipa::ToSchema;
use uuid::Uuid;

use crate::error::AppError;

/// Every permission the system knows about. Built-in role grants are seeded in
/// migrations/0001_foundation.sql; `tests::catalogue_matches_migration` keeps them in sync.
pub const PERMISSIONS: &[&str] = &[
    "tenant.settings.manage",
    "sites.read",
    "sites.manage",
    "departments.read",
    "departments.manage",
    "users.read",
    "users.invite",
    "users.deactivate",
    "roles.read",
    "audit.read",
];

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, ToSchema)]
#[serde(tag = "scope_type", content = "scope_id", rename_all = "snake_case")]
pub enum Scope {
    Tenant,
    Site(Uuid),
    Department(Uuid),
}

impl Scope {
    pub fn from_parts(scope_type: &str, scope_id: Option<Uuid>) -> Option<Scope> {
        match (scope_type, scope_id) {
            ("tenant", None) => Some(Scope::Tenant),
            ("site", Some(id)) => Some(Scope::Site(id)),
            ("department", Some(id)) => Some(Scope::Department(id)),
            _ => None,
        }
    }

    pub fn type_str(&self) -> &'static str {
        match self {
            Scope::Tenant => "tenant",
            Scope::Site(_) => "site",
            Scope::Department(_) => "department",
        }
    }

    pub fn id(&self) -> Option<Uuid> {
        match self {
            Scope::Tenant => None,
            Scope::Site(id) | Scope::Department(id) => Some(*id),
        }
    }
}

#[derive(Clone, Debug, Serialize, ToSchema)]
pub struct Grant {
    pub permission: String,
    #[serde(flatten)]
    pub scope: Scope,
}

#[derive(Clone, Debug, Default)]
pub struct Permissions {
    pub grants: Vec<Grant>,
}

impl Permissions {
    /// True if the user holds `permission` for `target`. A tenant-wide grant covers every scope.
    /// Department hierarchy and site→department inheritance arrive with Phase 1 manager scopes.
    pub fn can(&self, permission: &str, target: Scope) -> bool {
        self.grants
            .iter()
            .any(|g| g.permission == permission && (g.scope == Scope::Tenant || g.scope == target))
    }

    /// True if the user holds `permission` in any scope (used for listing endpoints).
    pub fn can_any(&self, permission: &str) -> bool {
        self.grants.iter().any(|g| g.permission == permission)
    }

    pub fn require(&self, permission: &str, target: Scope) -> Result<(), AppError> {
        if self.can(permission, target) {
            Ok(())
        } else {
            Err(AppError::Forbidden("forbidden"))
        }
    }

    pub fn require_any(&self, permission: &str) -> Result<(), AppError> {
        if self.can_any(permission) {
            Ok(())
        } else {
            Err(AppError::Forbidden("forbidden"))
        }
    }

    /// Sites the user may see for `permission`: `None` means all sites.
    pub fn site_filter(&self, permission: &str) -> Option<Vec<Uuid>> {
        if self.can(permission, Scope::Tenant) {
            return None;
        }
        Some(
            self.grants
                .iter()
                .filter(|g| g.permission == permission)
                .filter_map(|g| match g.scope {
                    Scope::Site(id) => Some(id),
                    _ => None,
                })
                .collect(),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn perms(grants: &[(&str, Scope)]) -> Permissions {
        Permissions {
            grants: grants
                .iter()
                .map(|(p, s)| Grant {
                    permission: p.to_string(),
                    scope: *s,
                })
                .collect(),
        }
    }

    #[test]
    fn tenant_grant_covers_sites() {
        let site = Uuid::now_v7();
        let p = perms(&[("sites.read", Scope::Tenant)]);
        assert!(p.can("sites.read", Scope::Site(site)));
        assert!(!p.can("sites.manage", Scope::Site(site)));
        assert_eq!(p.site_filter("sites.read"), None);
    }

    #[test]
    fn site_grant_is_limited_to_that_site() {
        let a = Uuid::now_v7();
        let b = Uuid::now_v7();
        let p = perms(&[("sites.read", Scope::Site(a))]);
        assert!(p.can("sites.read", Scope::Site(a)));
        assert!(!p.can("sites.read", Scope::Site(b)));
        assert!(!p.can("sites.read", Scope::Tenant));
        assert_eq!(p.site_filter("sites.read"), Some(vec![a]));
    }

    #[test]
    fn catalogue_matches_migration() {
        let sql = include_str!("../migrations/0001_foundation.sql");
        let grants_section = sql.split("built-in roles").nth(1).unwrap();
        for word in grants_section.split('\'') {
            if word.contains('.') && !word.contains(' ') && !word.starts_with("0") {
                assert!(
                    PERMISSIONS.contains(&word),
                    "migration grants unknown permission {word}"
                );
            }
        }
    }
}
