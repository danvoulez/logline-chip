//! Policy unit tests
//!
//! Tests for evaluate_policy() outcomes:
//! - Deny on effects not allowed
//! - Doubt on missing tenant/idempotency
//! - Allow when all requirements met
//! - Override lifts Deny but not missing fields

#[cfg(test)]
mod tests {
    use crate::policy::{evaluate_policy, Capabilities};
    use logline_core::{
        Actor, ApiExpose, AuthLevel, Budget, CliExpose, CommandContract, Effect, Expose,
        IdempotencyRequirement, InvocationMeta, McpExpose, Mode, OverrideInfo, Status,
        TenantRequirement,
    };

    fn make_contract(
        effects: Vec<Effect>,
        tenant: TenantRequirement,
        idempotency: IdempotencyRequirement,
    ) -> CommandContract {
        CommandContract {
            version: 1,
            id: "test.command".to_string(),
            dim: 100,
            summary: "Test command".to_string(),
            stability: "experimental".to_string(),
            handler: "test".to_string(),
            mode: Mode::Direct,
            auth: AuthLevel::Public,
            tenant,
            idempotency,
            effects,
            budget: Budget {
                cpu_ms: 1000,
                net_calls: 0,
                fs_writes: 0,
            },
            expose: Expose {
                cli: CliExpose {
                    path: vec!["test".to_string()],
                    stdin: "optional".to_string(),
                },
                api: ApiExpose {
                    method: "POST".to_string(),
                    path: "/test".to_string(),
                },
                mcp: McpExpose {
                    tool: "test".to_string(),
                },
            },
            input_schema: serde_json::json!({}),
            output_schema: serde_json::json!({}),
            examples: vec![],
        }
    }

    fn make_meta() -> InvocationMeta {
        InvocationMeta {
            actor: Actor {
                user_id: Some("test-actor".to_string()),
                auth: AuthLevel::Public,
            },
            tenant: None,
            idempotency_key: None,
            dry_run: false,
            plan_only: false,
            lens: None,
            trace_id: None,
            override_info: None,
            mode: None,
        }
    }

    #[test]
    fn test_allow_when_no_requirements() {
        let contract = make_contract(
            vec![],
            TenantRequirement::Optional,
            IdempotencyRequirement::Optional,
        );
        let meta = make_meta();
        let caps = Capabilities::conservative();

        let verdict = evaluate_policy(&contract, &meta, &caps);

        assert_eq!(verdict.status, Status::Allow);
        assert!(verdict.ghost.is_none());
    }

    #[test]
    fn test_deny_on_effect_not_allowed() {
        // Contract requires Write effect, but caps only allow Read
        let contract = make_contract(
            vec![Effect::Write],
            TenantRequirement::Optional,
            IdempotencyRequirement::Optional,
        );
        let meta = make_meta();
        let caps = Capabilities::conservative(); // Only Read allowed

        let verdict = evaluate_policy(&contract, &meta, &caps);

        assert_eq!(verdict.status, Status::Deny);
        assert!(verdict
            .reasons
            .iter()
            .any(|r| r.contains("effect not allowed")));
    }

    #[test]
    fn test_doubt_on_missing_tenant() {
        let contract = make_contract(
            vec![],
            TenantRequirement::Required,
            IdempotencyRequirement::Optional,
        );
        let meta = make_meta(); // No tenant set

        let caps = Capabilities::conservative();

        let verdict = evaluate_policy(&contract, &meta, &caps);

        assert_eq!(verdict.status, Status::Doubt);
        assert!(verdict.ghost.is_some());
        let ghost = verdict.ghost.unwrap();
        assert!(ghost.missing_fields.contains(&"tenant".to_string()));
    }

    #[test]
    fn test_doubt_on_missing_idempotency() {
        let contract = make_contract(
            vec![],
            TenantRequirement::Optional,
            IdempotencyRequirement::Required,
        );
        let meta = make_meta(); // No idempotency_key set

        let caps = Capabilities::conservative();

        let verdict = evaluate_policy(&contract, &meta, &caps);

        assert_eq!(verdict.status, Status::Doubt);
        assert!(verdict.ghost.is_some());
        let ghost = verdict.ghost.unwrap();
        assert!(ghost
            .missing_fields
            .contains(&"idempotency_key".to_string()));
    }

    #[test]
    fn test_override_lifts_deny_to_allow() {
        // Contract requires Write, caps don't allow it
        let contract = make_contract(
            vec![Effect::Write],
            TenantRequirement::Optional,
            IdempotencyRequirement::Optional,
        );
        let mut meta = make_meta();
        meta.override_info = Some(OverrideInfo {
            reason: "emergency deploy".to_string(),
            signed_by: None,
        });
        let caps = Capabilities::conservative();

        let verdict = evaluate_policy(&contract, &meta, &caps);

        // Override should lift Deny -> Allow
        assert_eq!(verdict.status, Status::Allow);
        assert!(verdict
            .reasons
            .iter()
            .any(|r| r.contains("override asserted")));
    }

    #[test]
    fn test_override_does_not_fix_missing_fields() {
        // Contract requires tenant, but meta doesn't have it
        let contract = make_contract(
            vec![],
            TenantRequirement::Required,
            IdempotencyRequirement::Optional,
        );
        let mut meta = make_meta();
        meta.override_info = Some(OverrideInfo {
            reason: "trying to bypass".to_string(),
            signed_by: None,
        });
        let caps = Capabilities::conservative();

        let verdict = evaluate_policy(&contract, &meta, &caps);

        // Override should NOT fix missing required fields -> stays Doubt
        assert_eq!(verdict.status, Status::Doubt);
        assert!(verdict.ghost.is_some());
    }

    #[test]
    fn test_allow_with_all_effects_permitted() {
        let contract = make_contract(
            vec![Effect::Write, Effect::Filesystem],
            TenantRequirement::Optional,
            IdempotencyRequirement::Optional,
        );
        let meta = make_meta();
        let caps = Capabilities::allow_all();

        let verdict = evaluate_policy(&contract, &meta, &caps);

        assert_eq!(verdict.status, Status::Allow);
    }

    #[test]
    fn test_deny_on_auth_insufficient() {
        let mut contract = make_contract(
            vec![],
            TenantRequirement::Optional,
            IdempotencyRequirement::Optional,
        );
        contract.auth = AuthLevel::Admin; // Requires admin

        let meta = make_meta(); // Has Public auth
        let caps = Capabilities::conservative();

        let verdict = evaluate_policy(&contract, &meta, &caps);

        assert_eq!(verdict.status, Status::Deny);
        assert!(verdict
            .reasons
            .iter()
            .any(|r| r.contains("auth insufficient")));
    }
}
