use super::*;
use crate::{
    app::{Page, Weather},
    tests::{T, click, empty, places, sample, send},
};
use enzui_agent::center::{Invocation, InvocationEvent as Reply, test_invocation};
fn event(a: &mut Weather, e: ConnectorEvent) {
    let id = a.local.generation;
    send(a, Msg::Center(id, Box::new(e)));
}
fn attach(a: &mut Weather) {
    if a.page != Page::Info {
        send(a, Msg::Info)
    }
    a.local.state = State::Off;
    click(a, "agent-access");
    assert_eq!(a.local.state, State::Connecting);
    event(
        a,
        ConnectorEvent::Connected {
            display_name: "Weather".into(),
        },
    );
    event(a, ConnectorEvent::Registered);
    assert_eq!(a.local.state, State::Active);
}
fn call(a: &mut Weather, i: Invocation) -> Vec<Reply> {
    event(a, ConnectorEvent::Invoke(Box::new(i)));
    a.local.host.as_mut().unwrap().take_sent()
}
fn ok(a: &mut Weather, args: Value) -> Value {
    let v = call(a, test_invocation("selected_forecast", args));
    assert_eq!(v.iter().filter(|x| x.is_terminal()).count(), 1);
    match v.last().unwrap() {
        Reply::Completed { result, .. } => result.clone(),
        _ => panic!("unexpected rejection {v:?}"),
    }
}
#[test]
fn no_service_or_no_opt_in_is_inert() {
    for standalone in [true, false] {
        let mut a = sample(false);
        let n = a.subscription().units();
        a.local.standalone = standalone;
        send(&mut a, Msg::Info);
        send(&mut a, Msg::Share(true));
        event(&mut a, ConnectorEvent::Registered);
        send(&mut a, Msg::Back);
        assert!(a.local.host.is_none() && a.local.state == State::Hidden);
        assert_eq!(n, a.subscription().units());
        assert_eq!(a.local.subscriptions().units(), 0);
        assert!(a.job.is_none());
    }
    let d = tempfile::tempdir().unwrap();
    let p = d.path().join("not-a-real-credential");
    use std::os::unix::fs::{PermissionsExt, symlink};
    assert!(!private_key(&p) && !private_socket(&p));
    std::fs::write(&p, b"invalid fixture").unwrap();
    std::fs::set_permissions(&p, std::fs::Permissions::from_mode(0o600)).unwrap();
    assert!(private_key(&p) && !private_socket(&p));
    let other = d.path().join("copy");
    symlink(&p, &other).unwrap();
    assert!(!private_key(&other) && !private_socket(&other));
    std::fs::set_permissions(&p, std::fs::Permissions::from_mode(0o644)).unwrap();
    assert!(!private_key(&p));
}
#[test]
fn read_is_closed_one_use_and_refuses_bad_arguments() {
    let spec = registry().registration(metadata()).unwrap();
    assert_eq!(spec.app.id, APP_ID);
    assert_eq!(spec.functions.len(), 1);
    let f = &spec.functions[0];
    assert_eq!(f.risk, FunctionRisk::SensitiveRead);
    assert_eq!(f.allowed_consent, vec![ConsentScope::Once]);
    assert_eq!(f.input_schema["additionalProperties"], false);
    assert_eq!(f.output_schema["additionalProperties"], false);
    assert_eq!(f.max_result_bytes, 4096);
    let mut a = sample(false);
    attach(&mut a);
    for args in [
        json!({"refresh":true}),
        json!({"city":"Oslo"}),
        json!({"lat":1}),
        json!({"hours":-1}),
        json!({"hours":7}),
        json!({"hours":1.5}),
        json!({"hours":"2"}),
        json!({"hours":null}),
    ] {
        assert!(matches!(
            call(&mut a, test_invocation("selected_forecast", args)).last(),
            Some(Reply::Failed { .. })
        ));
    }
    assert!(matches!(
        call(&mut a, test_invocation("other", json!({}))).last(),
        Some(Reply::Failed { .. })
    ));
    let mut inv = test_invocation("selected_forecast", json!({}));
    inv.deadline_unix_ms = 1;
    assert!(matches!(
        call(&mut a, inv).last(),
        Some(Reply::Failed { .. })
    ));
    assert!(a.job.is_none());
}
#[test]
fn reads_only_selected_cached_estimate_without_queries_or_saved_places() {
    for offline in [true, false] {
        let mut a = sample(false);
        a.offline = offline;
        a.saved.favorites = places();
        a.query = "private query".into();
        let mut other = a.saved.cache[0].clone();
        other.place.id = 0x10000;
        other.place.name = "private favorite".into();
        other.forecast.current.temperature_2m = 45.;
        a.saved.cache.insert(0, other);
        attach(&mut a);
        send(&mut a, Msg::Back);
        send(&mut a, Msg::Menu);
        let old = serde_json::to_vec(&a.saved).unwrap();
        let v = ok(&mut a, json!({}));
        assert!(a.menu && a.job.is_none());
        assert_eq!(old, serde_json::to_vec(&a.saved).unwrap());
        assert_eq!(v["source"], "Open-Meteo");
        assert_eq!(v["state"], "fresh");
        assert_eq!(v["temperature_unit"], "C");
        assert_eq!(v["model"]["temperature"], -7);
        assert_eq!(v["next_hours"].as_array().unwrap().len(), 3);
        let printed = v.to_string().to_lowercase();
        for content in [
            "lat", "lon", "coord", "geoname", "place", "oslo", "norway", "region", "city",
            "country", "favorite", "private", "query", "3143244",
        ] {
            assert!(!printed.contains(content), "{content}");
        }
        send(&mut a, Msg::Units);
        let v = ok(&mut a, json!({"hours":0}));
        assert_eq!(v["temperature_unit"], "F");
        assert_eq!(v["model"]["temperature"], 19);
        assert_eq!(v["next_hours"], json!([]));
        assert!(a.job.is_none());
    }
}
#[test]
fn ignores_pending_transport_and_preserves_request() {
    let mut a = sample(true);
    attach(&mut a);
    send(&mut a, Msg::Back);
    a.now = T + 100;
    send(&mut a, Msg::Refresh);
    let t = a.job.as_ref().unwrap().tag;
    let v = ok(&mut a, json!({}));
    assert_eq!(v["age_seconds"], 100);
    assert_eq!(a.job.as_ref().unwrap().tag, t);
    send(&mut a, Msg::Cancel);
    assert!(a.job.is_none());
}
#[test]
fn unavailable_stale_and_expired_cannot_look_live() {
    let mut a = empty(false);
    attach(&mut a);
    assert_eq!(ok(&mut a, json!({}))["state"], "no_selection");
    a.saved.current = Some(places().remove(0));
    let missing = ok(&mut a, json!({}));
    assert_eq!(missing["state"], "unavailable");
    assert!(missing.get("model").is_none());
    a.saved = sample(false).saved;
    a.now = T + FRESH;
    let stale = ok(&mut a, json!({"hours":6}));
    assert_eq!(stale["state"], "stale");
    assert_eq!(stale["age_seconds"], FRESH);
    let h = stale["next_hours"].as_array().unwrap();
    assert_eq!(h.len(), 6);
    assert!(h.iter().all(|v| v["at_unix"].as_i64().unwrap() > a.now));
    assert!(stale.to_string().len() < 4096);
    a.now = T + EXPIRED;
    let expired = ok(&mut a, json!({}));
    assert_eq!(expired["state"], "expired");
    assert!(expired.get("model").is_none() && expired.get("next_hours").is_none());
    a.now = T - 61;
    assert_eq!(ok(&mut a, json!({}))["state"], "unavailable");
    a.now = T;
    a.saved.cache[0].forecast.hourly.time.clear();
    assert_eq!(ok(&mut a, json!({}))["state"], "unavailable");
}
#[test]
fn loss_revocation_stale_generation_and_changing_selection_stop_the_read() {
    let mut a = sample(true);
    attach(&mut a);
    let old = a.local.generation;
    event(
        &mut a,
        ConnectorEvent::Disconnected {
            reason: "test".into(),
        },
    );
    assert_eq!(a.local.state, State::Lost);
    assert!(a.local.host.is_none() && a.local.subscriptions().units() == 0);
    click(&mut a, "agent-access");
    assert_eq!(a.local.state, State::Connecting);
    assert!(call(&mut a, test_invocation("selected_forecast", json!({}))).is_empty());
    event(
        &mut a,
        ConnectorEvent::Connected {
            display_name: "Weather".into(),
        },
    );
    event(&mut a, ConnectorEvent::Registered);
    send(
        &mut a,
        Msg::Center(
            old,
            Box::new(ConnectorEvent::Stopped {
                reason: "late".into(),
            }),
        ),
    );
    assert_eq!(a.local.state, State::Active);
    assert_eq!(ok(&mut a, json!({}))["state"], "fresh");
    click(&mut a, "agent-access");
    assert_eq!(a.local.state, State::Off);
    assert!(a.local.host.is_none());
    attach(&mut a);
    send(&mut a, Msg::Places);
    a.offline = true;
    let other = places().remove(1);
    a.saved.favorites.push(other.clone());
    send(&mut a, Msg::Select(other));
    assert!(a.local.host.is_none());
    attach(&mut a);
    send(&mut a, Msg::Confirm(true));
    send(&mut a, Msg::Forget);
    assert!(a.local.host.is_none() && a.saved.current.is_none());
}
