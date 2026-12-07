//! RBAC unit tests: the decision table, the generated policy table and the caller of a request.

use super::*;

fn policy(role: Role, public: bool, role_setting: Option<&str>, ci_token: bool) -> Policy {
    Policy {
        method: "GET".to_owned(),
        path: "/api/v1/things".to_owned(),
        operation_id: "getThings".to_owned(),
        role,
        public,
        role_setting: role_setting.map(str::to_owned),
        ci_token,
    }
}

#[test]
fn decide_follows_the_role_order_the_setting_and_the_ci_token_mark() {
    use Decision::{Allow, Forbidden, Unauthenticated};
    let (admin, analyst, auditor) = (
        Caller::User(Role::Admin),
        Caller::User(Role::Analyst),
        Caller::User(Role::Auditor),
    );
    let on = RoleSettings::new([("lower".to_owned(), true)]);
    let off = RoleSettings::new([("lower".to_owned(), false)]);
    let missing = RoleSettings::default();
    let public = policy(Role::Auditor, true, None, false);
    let admin_only = policy(Role::Admin, false, None, false);
    let analyst_only = policy(Role::Analyst, false, None, false);
    let analyst_setting = policy(Role::Analyst, false, Some("lower"), false);
    let admin_setting = policy(Role::Admin, false, Some("lower"), false);
    let ci = policy(Role::Analyst, false, None, true);
    for (policy, caller, settings, expected) in [
        (&public, Caller::Anonymous, &missing, Allow),
        (&public, auditor, &missing, Allow),
        (&public, Caller::CiToken, &missing, Forbidden),
        (&admin_only, Caller::Anonymous, &missing, Unauthenticated),
        (&admin_only, auditor, &missing, Forbidden),
        (&admin_only, analyst, &missing, Forbidden),
        (&admin_only, admin, &missing, Allow),
        (&admin_only, Caller::CiToken, &missing, Forbidden),
        (&analyst_only, auditor, &missing, Forbidden),
        (&analyst_only, analyst, &missing, Allow),
        (&analyst_only, admin, &missing, Allow),
        (&analyst_setting, auditor, &on, Allow),
        (&analyst_setting, auditor, &off, Forbidden),
        (&analyst_setting, auditor, &missing, Forbidden),
        (&admin_setting, analyst, &on, Allow),
        (&admin_setting, auditor, &on, Forbidden),
        (&ci, Caller::CiToken, &missing, Allow),
        (&ci, Caller::UnverifiedCiToken, &missing, Unauthenticated),
        (&admin_only, Caller::UnverifiedCiToken, &missing, Forbidden),
        (&public, Caller::UnverifiedCiToken, &missing, Forbidden),
        (&ci, auditor, &missing, Forbidden),
        (&ci, Caller::Anonymous, &missing, Unauthenticated),
    ] {
        assert_eq!(
            decide(policy, caller, settings),
            expected,
            "{} as {caller:?}",
            policy.operation_id
        );
    }
}

#[test]
fn the_generated_table_is_valid_and_broken_tables_are_refused() {
    let policies = Policies::generated().unwrap();
    assert!(policies.get(&Method::GET, "/api/v1/me").is_some());
    assert!(policies.get(&Method::HEAD, "/api/v1/me").is_some());
    assert!(policies.get(&Method::POST, "/api/v1/me").is_none());
    assert_eq!(policies.allowed_methods("/api/v1/me"), ["GET", "HEAD"]);
    assert_eq!(policies.allowed_methods("/api/v1/sessions"), ["POST"]);
    assert!(policies.allowed_methods("/api/v1/unknown").is_empty());

    let valid = policy(Role::Admin, false, None, false);
    let mut other = valid.clone();
    other.operation_id = "other".to_owned();
    for (table, what) in [
        (vec![policy(Role::Admin, true, None, false)], "public admin"),
        (
            vec![policy(Role::Admin, false, Some(" "), false)],
            "empty setting",
        ),
        (vec![valid.clone(), valid.clone()], "duplicate ID"),
        (vec![valid.clone(), other], "duplicate route"),
        (
            vec![Policy {
                method: "GE T".to_owned(),
                ..valid.clone()
            }],
            "bad method",
        ),
    ] {
        assert!(Policies::new(table).is_err(), "{what}");
    }
    assert!(Policies::new(vec![valid]).is_ok());
    let unknown_role = r#"[{"method":"GET","path":"/x","operation_id":"x","role":"root","public":false,"role_setting":null,"ci_token":false}]"#;
    assert!(serde_json::from_str::<Vec<Policy>>(unknown_role).is_err());
}

#[test]
fn the_caller_takes_the_role_of_its_session_and_a_bearer_request_is_never_a_user() {
    let id = super::super::session::SessionId::generate().unwrap().hash();
    for role in [Role::Admin, Role::Analyst, Role::Auditor] {
        let claims = Claims::new(
            id,
            "test#ana".to_owned(),
            "ana".to_owned(),
            &role.to_string(),
        )
        .unwrap();
        assert_eq!(caller_of(false, Some(&claims)), Caller::User(role));
        assert_eq!(caller_of(true, Some(&claims)), Caller::UnverifiedCiToken);
    }
    assert_eq!(caller_of(false, None), Caller::Anonymous);
    assert_eq!(caller_of(true, None), Caller::UnverifiedCiToken);
}

#[test]
fn every_bearer_authorization_value_makes_a_ci_token_caller() {
    for (values, expected) in [
        (vec!["Bearer x"], true),
        (vec!["bearer x"], true),
        (vec!["Bearer"], true),
        (vec!["Basic YTpi", "Bearer x"], true),
        (vec!["Basic YTpi"], false),
        (vec!["Bearerx"], false),
        (vec![], false),
    ] {
        let mut headers = http::HeaderMap::new();
        for value in &values {
            headers.append(AUTHORIZATION, HeaderValue::from_static(value));
        }
        assert_eq!(has_bearer(&headers), expected, "{values:?}");
    }
}
