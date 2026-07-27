use logline_core::{
    AuthLevel, CommandContract, Effect, Ghost, IdempotencyRequirement, PolicyVerdict, Status,
    TenantRequirement,
};
use std::collections::HashSet;

#[derive(Debug, Clone, Default)]
pub struct Capabilities {
    pub allowed_effects: HashSet<Effect>,
}

impl Capabilities {
    pub fn allow_all() -> Self {
        let mut allowed_effects = HashSet::new();
        for e in [
            Effect::Read,
            Effect::Write,
            Effect::Network,
            Effect::Filesystem,
            Effect::Process,
            Effect::Wasm,
        ] {
            allowed_effects.insert(e);
        }
        Self { allowed_effects }
    }

    pub fn conservative() -> Self {
        let mut allowed_effects = HashSet::new();
        allowed_effects.insert(Effect::Read);
        Self { allowed_effects }
    }

    /// Create capabilities from a ChipMode.
    pub fn from_mode(mode: &crate::chip::ChipMode) -> Self {
        let mut allowed_effects = HashSet::new();
        for effect in &mode.enabled_effects {
            let core_effect = match effect {
                crate::chip::Effect::Read => Effect::Read,
                crate::chip::Effect::Write => Effect::Write,
                crate::chip::Effect::Network => Effect::Network,
                crate::chip::Effect::Filesystem => Effect::Filesystem,
                crate::chip::Effect::Process => Effect::Process,
                crate::chip::Effect::Wasm => Effect::Wasm,
                // Ledger, Clock, Random don't map to core effects
                _ => continue,
            };
            allowed_effects.insert(core_effect);
        }
        Self { allowed_effects }
    }
}

fn auth_rank(a: &AuthLevel) -> u8 {
    match a {
        AuthLevel::Public => 0,
        AuthLevel::User => 1,
        AuthLevel::Admin => 2,
    }
}

pub fn evaluate_policy(
    contract: &CommandContract,
    meta: &logline_core::InvocationMeta,
    caps: &Capabilities,
) -> PolicyVerdict {
    let mut reasons = Vec::new();
    let mut ghost = Ghost {
        missing_fields: Vec::new(),
        missing_evidence: Vec::new(),
    };

    // auth
    if auth_rank(&meta.actor.auth) < auth_rank(&contract.auth) {
        reasons.push(format!("auth insufficient: need {:?}", contract.auth));
        return PolicyVerdict {
            status: Status::Deny,
            reasons,
            ghost: None,
            override_reason: meta.override_info.as_ref().map(|o| o.reason.clone()),
        };
    }

    // tenant
    if contract.tenant == TenantRequirement::Required
        && meta.tenant.as_deref().unwrap_or("").is_empty()
    {
        ghost.missing_fields.push("tenant".to_string());
        reasons.push("tenant required".to_string());
    }

    // idempotency
    if contract.idempotency == IdempotencyRequirement::Required
        && meta.idempotency_key.as_deref().unwrap_or("").is_empty()
    {
        ghost.missing_fields.push("idempotency_key".to_string());
        reasons.push("idempotency_key required".to_string());
    }

    // effects
    for e in &contract.effects {
        if !caps.allowed_effects.contains(e) {
            reasons.push(format!("effect not allowed: {e:?}"));
        }
    }

    let mut status = if !ghost.missing_fields.is_empty() {
        Status::Doubt
    } else if reasons.iter().any(|r| r.starts_with("effect not allowed")) {
        Status::Deny
    } else {
        Status::Allow
    };

    // override can lift Deny -> Allow, but it does NOT fix missing required fields.
    if status == Status::Deny {
        if let Some(ov) = &meta.override_info {
            reasons.push(format!("override asserted: {}", ov.reason));
            status = Status::Allow;
        }
    }

    PolicyVerdict {
        status,
        reasons,
        ghost: if ghost.missing_fields.is_empty() && ghost.missing_evidence.is_empty() {
            None
        } else {
            Some(ghost)
        },
        override_reason: meta.override_info.as_ref().map(|o| o.reason.clone()),
    }
}
