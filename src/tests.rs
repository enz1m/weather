use super::*;
use crate::{
    app::{Msg, Page, Weather},
    model::*,
    provider::{Error, Reply, Request},
    storage::Store,
};
use iced::{
    advanced::widget::Id,
    keyboard::{Key, key::Named},
};
use std::{sync::atomic::Ordering, time::Duration};
const SEARCH: &[u8] = include_bytes!("../tests/data/search.json");
const FORECAST: &[u8] = include_bytes!("../tests/data/forecast.json");
pub(crate) const T: i64 = 1797139740;
pub(crate) fn places() -> Vec<Place> {
    search_results(SEARCH).unwrap()
}
pub(crate) fn oslo() -> Place {
    places().remove(0)
}
pub(crate) fn report() -> Forecast {
    Forecast::parse(FORECAST, &oslo(), T).unwrap()
}
pub(crate) fn empty(dark: bool) -> Weather {
    let mut a = Weather::init(
        enzui_widgets::single_instance::SingleInstance::standalone(),
        Some(dark),
        false,
        false,
        T,
        None,
    )
    .0;
    a.store_warning = false;
    a
}
pub(crate) fn sample(dark: bool) -> Weather {
    let mut a = empty(dark);
    send(&mut a, Msg::Query("Oslo".into()));
    send(&mut a, Msg::Submit);
    reply(&mut a, Ok(Reply::Places(places())));
    send(&mut a, Msg::Select(oslo()));
    reply(&mut a, Ok(Reply::Report(Box::new(report()))));
    a
}
fn reply(a: &mut Weather, r: Result<Reply, Error>) {
    a.accept(a.job.as_ref().unwrap().tag, r)
}
pub(crate) fn send(a: &mut Weather, m: Msg) {
    let _ = a.dispatch(m, a.now);
}
pub(crate) fn click(a: &mut Weather, id: &str) {
    let mut ui = iced_test::Simulator::with_size(Default::default(), a.window, view::root(a));
    ui.draw(&a.theme());
    ui.click(Id::from(id.to_owned()))
        .unwrap_or_else(|e| panic!("{id}: {e:?}"));
    let messages: Vec<_> = ui.into_messages().collect();
    assert!(!messages.is_empty(), "{id} never sent an action");
    for m in messages {
        send(a, m)
    }
}
pub(crate) fn visible(a: &Weather, ids: &[&str]) {
    let mut ui = iced_test::Simulator::with_size(Default::default(), a.window, view::root(a));
    ui.draw(&a.theme());
    for id in ids {
        let target = ui
            .find(Id::from(id.to_string()))
            .unwrap_or_else(|e| panic!("{id}: {e:?}"));
        let v = target
            .visible_bounds()
            .unwrap_or_else(|| panic!("{id} {:?}: {:?}", a.window, target));
        let r = target.bounds();
        assert!(
            v.height >= r.height - 1.1
                && v.width >= r.width - 1.1
                && v.height > 2.
                && v.width > 2.
                && v.x + v.width <= a.window.width + 1.
                && v.y + v.height <= a.window.height + 1.,
            "Clipped {id}: {target:?} at {:?}",
            a.window
        )
    }
}
#[test]
fn fixed_endpoints_and_encoding() {
    let q = Request::Find("New York & a=b\"/%".into()).url().unwrap();
    assert_eq!(
        q,
        "https://geocoding-api.open-meteo.com/v1/search?name=New%20York%20%26%20a%3Db%22%2F%25&count=5&language=en&format=json"
    );
    assert!(
        Request::Find("Évora".into())
            .url()
            .unwrap()
            .contains("%C3%89vora")
    );
    for s in ["", "\nOslo", "X", "Ω\u{202e}"] {
        assert!(Request::Find(s.into()).url().is_err())
    }
    let p = oslo();
    let url = Request::Weather(p.clone()).url().unwrap();
    assert!(url.starts_with(
        "https://api.open-meteo.com/v1/forecast?latitude=59.91&longitude=10.75&current="
    ));
    assert!(!url.contains("Oslo"));
    assert!(!url.contains("3143244"));
    let mut bad = p;
    bad.lon = i32::MIN;
    assert!(Request::Weather(bad).url().is_err());
}
#[test]
fn response_boundaries() {
    for (body, err) in [
        (b"\n429".as_slice(), Error::Traffic),
        (b"\n302", Error::Service),
        (b"{}", Error::Format),
    ] {
        assert_eq!(provider::body(body), Err(err))
    }
    assert_eq!(provider::body(b"{}\n200"), Ok(b"{}".as_slice()));
    assert!(
        Request::Find("Oslo".into())
            .parse(&vec![0; 131073], T)
            .is_err()
    );
    assert!(search_results(br#"{"error":true}"#).is_none());
    assert!(search_results(br#"{"results":[]}"#).unwrap().is_empty());
    assert!(Forecast::parse(FORECAST, &places()[1], T).is_none());
    assert!(Forecast::parse(FORECAST, &oslo(), T + EXPIRED).is_none());
    assert!(Forecast::parse(FORECAST, &oslo(), T - 7200).is_none());
}
#[test]
fn reject_malformed_parallel_arrays_and_units() {
    for (path, value) in [
        ("/hourly/time", serde_json::json!([])),
        ("/daily/time/4", serde_json::json!(i64::MAX)),
        ("/current/weather_code", serde_json::json!(19)),
        ("/current/time", serde_json::json!(0)),
        ("/current/relative_humidity_2m", serde_json::json!(122)),
        ("/current_units/temperature_2m", serde_json::json!("°F")),
        ("/daily/temperature_2m_max/1", serde_json::json!(-80.)),
        ("/hourly/is_day/2", serde_json::json!(2)),
        ("/timezone", serde_json::json!("../bad")),
        ("/daily/sunrise/0", serde_json::json!(0)),
    ] {
        let mut v: serde_json::Value = serde_json::from_slice(FORECAST).unwrap();
        *v.pointer_mut(path).unwrap() = value;
        assert!(
            Forecast::parse(&serde_json::to_vec(&v).unwrap(), &oslo(), T).is_none(),
            "{path}"
        )
    }
}
#[test]
fn absent_polar_sun_and_precipitation_dont_invent_values() {
    let mut f = report();
    f.daily.sunset.fill(None);
    f.daily.sunrise.fill(None);
    f.hourly.precipitation_probability.fill(None);
    let b = serde_json::to_vec(&f).unwrap();
    assert!(Forecast::parse(&b, &oslo(), T).is_some());
    assert_eq!(chance(None), "—")
}
#[test]
fn local_dst_fall_and_spring() {
    let z = jiff::tz::TimeZone::get("Europe/Oslo").unwrap();
    let local = |s: &str| {
        fmt(
            s.parse::<jiff::Timestamp>().unwrap().as_second(),
            &z,
            "%H:%M %z",
        )
    };
    assert_eq!(local("2026-03-29T00:00:00Z"), "01:00 +0100");
    assert_eq!(local("2026-03-29T01:00:00Z"), "03:00 +0200");
    assert_eq!(local("2026-10-25T00:00:00Z"), "02:00 +0200");
    assert_eq!(local("2026-10-25T01:00:00Z"), "02:00 +0100");
}
#[test]
fn request_rate_and_backoff() {
    let mut b = provider::Budget::default();
    for _ in 0..6 {
        assert!(b.allow(T))
    }
    assert!(!b.allow(T + 59));
    assert!(b.allow(T + 60));
    b.slow(T + 61);
    assert!(!b.allow(T + 360));
    assert!(b.allow(T + 361));
}
#[test]
fn cancelled_or_superseded_reply_never_applies() {
    let mut a = empty(false);
    send(&mut a, Msg::Query("Oslo".into()));
    assert!(a.job.is_none());
    send(&mut a, Msg::Submit);
    let tag = a.job.as_ref().unwrap().tag;
    let flag = a.job.as_ref().unwrap().token();
    send(&mut a, Msg::Submit);
    assert_eq!(tag, a.job.as_ref().unwrap().tag);
    send(&mut a, Msg::Query("Paris".into()));
    assert!(flag.load(Ordering::Acquire));
    send(&mut a, Msg::Submit);
    a.accept(tag, Ok(Reply::Places(places())));
    assert!(a.results.is_none());
    assert!(a.job.is_some());
    send(&mut a, Msg::Key(Key::Named(Named::Escape), false));
    assert!(a.job.is_none())
}
#[test]
fn starred_switch_cache_and_erase() {
    let mut a = sample(false);
    send(&mut a, Msg::Star);
    send(&mut a, Msg::Places);
    click(&mut a, "place-3143244");
    assert!(a.job.is_none());
    assert!(a.saved.selected().is_some());
    send(&mut a, Msg::Places);
    a.results = Some(places());
    send(&mut a, Msg::Select(places()[1].clone()));
    assert!(a.saved.selected().is_none());
    assert_eq!(a.saved.cache.len(), 1);
    let old = a.job.as_ref().unwrap().tag;
    send(&mut a, Msg::Places);
    click(&mut a, "place-3143244");
    a.accept(old, Err(Error::Network));
    assert!(a.note.is_none());
    assert_eq!(a.saved.current, Some(oslo()));
    send(&mut a, Msg::Info);
    send(&mut a, Msg::Forget);
    assert!(a.saved.current.is_some());
    click(&mut a, "clear");
    click(&mut a, "keep");
    assert!(!a.confirm && a.saved.selected().is_some());
    click(&mut a, "clear");
    click(&mut a, "forget");
    assert!(a.saved.current.is_none() && a.saved.cache.is_empty() && a.saved.favorites.is_empty())
}
#[test]
fn offline_never_requests_and_cache_expires() {
    let mut a = sample(true);
    a.offline = true;
    send(&mut a, Msg::Star);
    a.now += FRESH;
    send(&mut a, Msg::Places);
    send(&mut a, Msg::Select(oslo()));
    send(&mut a, Msg::Refresh);
    assert!(a.job.is_none());
    assert_eq!(a.saved.selected().unwrap().age(a.now), FRESH);
    assert_eq!(a.saved.selected().unwrap().age(T - 500), i64::MAX);
    a.now = T + EXPIRED;
    visible(&a, &["find", "source"])
}
#[test]
fn private_store_roundtrip_and_invalid_state() {
    use std::os::unix::fs::{PermissionsExt, symlink};
    let tmp = tempfile::tempdir().unwrap();
    let p = tmp.path().join("local/state.json");
    let a = sample(true);
    let s = Store::open(p.clone()).unwrap().0;
    assert!(Store::open(p.clone()).is_err());
    s.write(&a.saved).unwrap();
    assert_eq!(
        std::fs::metadata(&p).unwrap().permissions().mode() & 0o077,
        0
    );
    drop(s);
    let (s2, loaded) = Store::open(p.clone()).unwrap();
    assert_eq!(loaded.unwrap().selected().unwrap().place, oslo());
    drop(s2);
    std::fs::write(&p, "{}").unwrap();
    assert!(Store::open(p.clone()).is_err());
    let link = tmp.path().join("link");
    symlink(&p, &link).unwrap();
    assert!(Store::open(link).is_err())
}
#[test]
fn typed_query_does_not_fetch_before_enter() {
    let mut a = empty(false);
    let mut ui = iced_test::Simulator::with_size(Default::default(), a.window, view::root(&a));
    ui.draw(&a.theme());
    ui.click(Id::new("query")).unwrap();
    ui.typewrite("Oslo");
    ui.tap_key(Named::Enter);
    let m: Vec<_> = ui.into_messages().collect();
    assert!(matches!(m.last(), Some(Msg::Submit)), "{m:?}");
    for item in m {
        assert!(a.job.is_none());
        send(&mut a, item)
    }
    assert!(a.job.is_some());
    assert_eq!(a.query, "Oslo")
}
#[test]
fn cache_retention_limit_and_bad_switch() {
    let mut a = sample(false);
    let mut invented = oslo();
    invented.id = 42;
    send(&mut a, Msg::Places);
    send(&mut a, Msg::Select(invented));
    assert!(a.job.is_none());
    send(&mut a, Msg::Back);
    for id in 21..29 {
        let mut p = oslo();
        p.id = id;
        a.saved.favorites.push(p)
    }
    send(&mut a, Msg::Star);
    assert_eq!(a.saved.favorites.len(), MAX_STARS);
    assert!(a.note.is_some());
    assert!(a.saved.check());
    a.saved.favorites.push(oslo());
    assert!(!a.saved.check())
}
#[test]
fn transport_replies_once_without_ticks_and_rejects_stale_delivery() {
    use iced::{
        advanced::subscription::into_recipes,
        futures::{FutureExt, StreamExt, stream},
    };
    let pending = |a: &Weather| {
        into_recipes(a.subscription())
            .pop()
            .unwrap()
            .stream(Box::pin(stream::empty()))
    };
    let mut a = empty(false);
    send(&mut a, Msg::Query("Oslo".into()));
    send(&mut a, Msg::Submit);
    assert!(!a.animate());
    let mut old = pending(&a);
    assert!(old.next().now_or_never().is_none());
    a.job.as_mut().unwrap().inject(Ok(Reply::Places(places())));
    let late = old.next().now_or_never().unwrap().unwrap();
    assert!(old.next().now_or_never().unwrap().is_none());
    send(&mut a, Msg::Cancel);
    send(&mut a, Msg::Submit);
    send(&mut a, late);
    assert!(a.job.is_some() && a.results.is_none());
    // Worker may complete before the first subscription poll.
    a.job.as_mut().unwrap().inject(Ok(Reply::Places(places())));
    let mut fresh = pending(&a);
    send(&mut a, fresh.next().now_or_never().unwrap().unwrap());
    assert!(a.job.is_none());
    assert_eq!(a.results.as_ref().unwrap().len(), places().len());
    send(&mut a, Msg::Select(oslo()));
    let mut rx = pending(&a);
    a.job
        .as_mut()
        .unwrap()
        .inject(Ok(Reply::Report(Box::new(report()))));
    send(&mut a, rx.next().now_or_never().unwrap().unwrap());
    assert!(a.job.is_none() && a.saved.selected().is_some());
}
#[test]
fn idle_search_week_and_restored_cache_do_not_request() {
    let mut a = sample(false);
    for m in [
        Msg::Focused(false),
        Msg::Age,
        Msg::Focused(true),
        Msg::Tab(1),
        Msg::Menu,
        Msg::HideMenu,
        Msg::Reduce,
        Msg::Age,
        Msg::Places,
        Msg::Query("Oslo".into()),
        Msg::Back,
        Msg::Age,
    ] {
        send(&mut a, m);
        assert!(a.job.is_none());
    }
}

#[test]
fn model_age_is_not_the_refresh_cooldown() {
    let mut a = sample(false);
    a.now = T + 3600;
    send(&mut a, Msg::Refresh);
    reply(&mut a, Ok(Reply::Report(Box::new(report()))));
    assert!(a.saved.selected().unwrap().age(a.now) >= FRESH);
    send(&mut a, Msg::Refresh);
    assert!(
        a.job.is_none(),
        "a new download must not immediately start a second request"
    );
    send(&mut a, Msg::Star);
    send(&mut a, Msg::Places);
    a.now += 59;
    send(&mut a, Msg::Select(oslo()));
    assert!(a.job.is_none());
    a.now += 1;
    send(&mut a, Msg::Refresh);
    assert!(a.job.is_some());
}

#[test]
fn deadline_delivers_once() {
    use iced::{
        advanced::subscription::into_recipes,
        futures::{StreamExt, stream},
    };
    tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .unwrap()
        .block_on(async {
            let at = now() + 1;
            let recipe = into_recipes(crate::deadline::at(at)).pop().unwrap();
            let mut rx = recipe.stream(Box::pin(stream::empty()));
            let event = tokio::time::timeout(Duration::from_secs(3), rx.next())
                .await
                .unwrap();
            assert!(matches!(event, Some(Msg::Age)));
            assert!(now() >= at);
            assert!(rx.next().await.is_none());
        })
}

#[test]
fn refresh_success_and_cooldown_are_silent_but_failure_keeps_cache() {
    let mut a = sample(true);
    a.now += 3600;
    click(&mut a, "refresh");
    assert!(a.job.is_some());
    reply(&mut a, Ok(Reply::Report(Box::new(report()))));
    assert!(a.note.is_none() && a.job.is_none());
    let saved = a.saved.selected().unwrap().at;
    click(&mut a, "refresh");
    assert!(a.note.is_none() && a.job.is_none());
    a.now += 3600;
    click(&mut a, "refresh");
    reply(&mut a, Err(Error::Timeout));
    assert_eq!(a.note, Some(crate::i18n::tr(Error::Timeout.message())));
    assert_eq!(a.saved.selected().unwrap().at, saved);
}

#[test]
fn optional_wind_direction_uses_same_provider_and_validates_units() {
    let p = oslo();
    assert!(report().current.wind_direction_10m.is_none());
    let mut f: serde_json::Value = serde_json::from_slice(FORECAST).unwrap();
    f["current"]["wind_direction_10m"] = 88.into();
    f["current_units"]["wind_direction_10m"] = "°".into();
    let parse = |x: &serde_json::Value| Forecast::parse(&serde_json::to_vec(x).unwrap(), &p, T);
    assert_eq!(parse(&f).unwrap().current.wind_direction_10m, Some(88));
    f["current"]["wind_direction_10m"] = 361.into();
    assert!(parse(&f).is_none());
    f["current"]["wind_direction_10m"] = 90.into();
    f["current_units"]["wind_direction_10m"] = "rad".into();
    assert!(parse(&f).is_none());
    assert!(
        Request::Weather(p)
            .url()
            .unwrap()
            .contains("wind_speed_10m,wind_direction_10m&hourly=")
    );
}

#[test]
fn back_button_cancels_stale_search_and_escape_unwinds_the_current_layer() {
    use iced::advanced::widget::{Operation, operation::Outcome};
    let mut a = sample(false);
    click(&mut a, "open-places");
    send(&mut a, Msg::Query("Oslo".into()));
    click(&mut a, "submit");
    let (tag, flag) = a.job.as_ref().map(|j| (j.tag, j.token())).unwrap();
    click(&mut a, "back");
    assert_eq!(a.page, Page::Home);
    assert!(a.job.is_none() && flag.load(Ordering::Acquire));
    a.accept(tag, Ok(Reply::Places(places())));
    assert!(a.results.is_none() && a.saved.current.as_ref() == Some(&oslo()));
    a.now += 3600;
    click(&mut a, "refresh");
    assert!(matches!(
        a.job.as_ref().map(|j| &j.request),
        Some(Request::Weather(_))
    ));
    click(&mut a, "cancel");
    assert!(a.job.is_none());
    click(&mut a, "open-places");
    send(&mut a, Msg::Query("Oslo".into()));
    click(&mut a, "submit");
    send(&mut a, Msg::Key(Key::Named(Named::Escape), false));
    assert!(a.job.is_none() && a.page == Page::Places);
    send(&mut a, Msg::Info);
    send(&mut a, Msg::Confirm(true));
    send(&mut a, Msg::Key(Key::Named(Named::Escape), false));
    assert!(!a.confirm && a.page == Page::Info);
    let mut ui = iced_test::Simulator::with_size(Default::default(), a.window, view::root(&a));
    ui.draw(&a.theme());
    let mut op: Box<dyn Operation> = enzui_core::focus::focus_and_reveal_id::<()>(Id::new("back"));
    loop {
        ui.operate(&mut *op);
        match op.finish() {
            Outcome::Chain(next) => op = next,
            _ => break,
        }
    }
    ui.tap_key(Named::Space);
    let m = ui.into_messages().collect::<Vec<_>>();
    assert_eq!(m.iter().filter(|x| matches!(x, Msg::Back)).count(), 1);
    for m in m {
        send(&mut a, m);
    }
    assert_eq!(a.page, Page::Places);
    send(&mut a, Msg::Key(Key::Named(Named::Escape), false));
    assert_eq!(a.page, Page::Home);
    let mut first = empty(true);
    assert!(!first.can_go_back());
    send(&mut first, Msg::Info);
    click(&mut first, "back");
    assert_eq!(first.page, Page::Places);
    let mut ui =
        iced_test::Simulator::with_size(Default::default(), first.window, view::root(&first));
    ui.draw(&first.theme());
    assert!(ui.find(Id::new("back")).is_err());
}

fn reopen(saved: &Saved, t: i64) -> (tempfile::TempDir, Weather) {
    let tmp = tempfile::tempdir().unwrap();
    let p = tmp.path().join("state.json");
    let s = Store::open(p.clone()).unwrap().0;
    s.write(saved).unwrap();
    drop(s);
    let a = Weather::init(
        enzui_widgets::single_instance::SingleInstance::standalone(),
        Some(false),
        false,
        false,
        t,
        Some(p),
    )
    .0;
    (tmp, a)
}
#[test]
fn startup_fetches_a_saved_place_without_a_fresh_forecast() {
    let mut saved = sample(false).saved;
    let (_tmp, a) = reopen(&saved, T + 60);
    assert!(a.job.is_none(), "a fresh forecast needs no download");
    let (_tmp, a) = reopen(&saved, T + FRESH + 60);
    assert!(matches!(&a.job.as_ref().unwrap().request, Request::Weather(p) if *p == oslo()));
    saved.cache.clear();
    let (_tmp, mut a) = reopen(&saved, T);
    assert_eq!(a.page, Page::Home);
    assert!(matches!(&a.job.as_ref().unwrap().request, Request::Weather(p) if *p == oslo()));
    reply(&mut a, Ok(Reply::Report(Box::new(report()))));
    assert!(a.saved.selected().is_some());
}
#[test]
fn reconnecting_fetches_a_missing_forecast() {
    let mut saved = sample(false).saved;
    saved.cache.clear();
    let (_tmp, mut a) = reopen(&saved, T);
    send(&mut a, Msg::Network(false));
    reply(&mut a, Err(Error::Network));
    assert!(a.job.is_none());
    send(&mut a, Msg::Network(false));
    assert!(a.job.is_none());
    a.now += 60;
    send(&mut a, Msg::Network(true));
    assert!(
        a.job.is_some(),
        "the forecast is fetched when the network returns"
    );
    reply(&mut a, Ok(Reply::Report(Box::new(report()))));
    send(&mut a, Msg::Network(false));
    send(&mut a, Msg::Network(true));
    assert!(a.job.is_none(), "a fresh forecast is not fetched again");
}

#[test]
fn country_codes_survive_search_and_older_saved_places() {
    let place = oslo();
    assert_eq!(place.country_code.as_deref(), Some("NO"));
    let mut saved = serde_json::to_value(place).unwrap();
    saved.as_object_mut().unwrap().remove("country_code");
    saved["country"] = "Germany".into();
    let restored: Place = serde_json::from_value(saved).unwrap();
    assert_eq!(restored.short_country(), Some("DE"));
}
