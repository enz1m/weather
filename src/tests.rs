use super::*;
use crate::{
    app::{Msg, Page, Weather},
    metrics::Mark,
    model::*,
    provider::{Error, Reply, Request},
    storage::Store,
};
use iced::{
    Size,
    advanced::widget::Id,
    keyboard::{Key, key::Named},
};
use std::{
    sync::atomic::Ordering,
    time::{Duration, Instant},
};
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
fn archived_public_data() {
    let p = oslo();
    assert_eq!((p.id, p.coords()), (3143244, (59.91, 10.75)));
    let f = report();
    assert_eq!(f.hourly.time.len(), 168);
    assert_eq!(f.daily.time.len(), 7);
    assert_eq!(fmt(f.current.time, &f.tz(), "%F %H:%M"), "2026-12-13 06:15");
    assert_eq!(f.current.temperature_2m, -7.);
    assert_eq!(fmt(f.hourly.time[f.start()], &f.tz(), "%H:%M"), "07:00");
    assert_eq!(condition(f.current.weather_code, false).1, "Clear");
}
#[test]
fn arabic_layout_mirrors_forecast_rows_and_navigation_icons() {
    use enzui_core::placement::Direction;
    use enzui_widgets::icon::icon_name_for_direction;
    let localizer = crate::i18n::localizer(vec!["ar".parse().unwrap()]);
    localizer.scope(|| {
        assert_eq!(Mark::wind(20., Some(45)).1.as_deref(), Some("شق"));
        assert_eq!(
            icon_name_for_direction("navigation.back", Direction::RightToLeft),
            "chevron-right"
        );
        assert_eq!(
            icon_name_for_direction("navigation.forward", Direction::RightToLeft),
            "chevron-left"
        );
        let mut a = sample(false);
        a.tab = 0;
        for size in [app::SIZE, Size::new(1280., 850.)] {
            a.window = size;
            let mut ui = iced_test::Simulator::with_size(Default::default(), size, view::root(&a));
            ui.draw(&a.theme());
            let mut bounds = |id| ui.find(Id::new(id)).unwrap().bounds();
            let facts = bounds("facts-row");
            let humidity = bounds("metric-humidity");
            let daylight = bounds("metric-daylight");
            assert!(humidity.x > daylight.x);
            assert!(humidity.x > facts.x);
        }
        a.tab = 1;
        a.window = app::SIZE;
        let mut ui = iced_test::Simulator::with_size(Default::default(), a.window, view::root(&a));
        ui.draw(&a.theme());
        let mut bounds = |id| ui.find(Id::new(id)).unwrap().bounds();
        assert!(bounds("daily-date").x > bounds("daily-glyph").x);
        drop(ui);
        a.tab = 0;
        a.window = app::SIZE;
        let mut ui = iced_test::Simulator::with_size(Default::default(), a.window, view::root(&a));
        ui.draw(&a.theme());
        let mut bounds = |id| ui.find(Id::new(id)).unwrap().bounds();
        let hero = bounds("temperature-unit");
        assert!(hero.width > 0.);
        assert!(bounds("temperature-value").x > bounds("temperature-symbol").x);
        let controls = bounds("hourly-controls");
        let previous = bounds("prev");
        let next = bounds("next");
        assert!(previous.x < next.x);
        assert!(previous.x >= controls.x);
        assert!(next.x + next.width <= controls.x + controls.width);
        drop(ui);
        a.tab = 1;
        let mut ui = iced_test::Simulator::with_size(Default::default(), a.window, view::root(&a));
        ui.draw(&a.theme());
        assert!(ui.find(Id::new("condition-summary")).is_ok());
        let mut bounds = |id| ui.find(Id::new(id)).unwrap().bounds();
        assert!(bounds("condition-glyph").x > bounds("condition-text").x);
    });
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
fn all_codes_and_units() {
    assert_eq!(temp(-0.1, false), "0°");
    assert_eq!(temp(-7., true), "19°");
    assert_eq!(wind(16.09, true), "10 mph");
    assert_eq!(chance(Some(0)), "0%");
    assert!(art::Art::all_animated());
    let mut seen = std::collections::HashSet::new();
    for c in [
        0, 1, 2, 3, 45, 48, 51, 53, 55, 56, 57, 61, 63, 65, 66, 67, 71, 73, 75, 77, 80, 81, 82, 85,
        86, 95, 96, 99,
    ] {
        for d in [false, true] {
            let (k, s) = condition(c, d);
            assert_ne!(s, "Unknown");
            seen.insert((k, d));
        }
    }
    assert_eq!(seen.len(), 22)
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
fn pre_cancel_never_starts_transport() {
    let cancelled = std::sync::atomic::AtomicBool::new(true);
    assert!(matches!(
        provider::fetch(&Request::Find("Oslo".into()), &cancelled),
        Err(Error::Cancelled)
    ))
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
fn search_select_refresh_and_stale_ui() {
    let mut a = empty(false);
    assert_eq!(a.page, Page::Places);
    click(&mut a, "submit");
    assert!(a.job.is_none());
    assert!(a.note.is_some());
    send(&mut a, Msg::Query("Oslo".into()));
    click(&mut a, "submit");
    reply(&mut a, Ok(Reply::Places(places())));
    assert!(a.saved.current.is_none());
    click(&mut a, "place-3143244");
    assert_eq!(a.page, Page::Home);
    assert!(matches!(
        a.job.as_ref().unwrap().request,
        Request::Weather(_)
    ));
    reply(&mut a, Ok(Reply::Report(Box::new(report()))));
    click(&mut a, "star");
    assert!(a.favorite(oslo().id));
    click(&mut a, "next");
    assert_eq!(a.hour, 6);
    click(&mut a, "prev");
    assert_eq!(a.hour, 0);
    click(&mut a, "forecast-days");
    assert_eq!(a.tab, 1);
    click(&mut a, "forecast-hours");
    assert_eq!(a.tab, 0);
    click(&mut a, "refresh");
    assert!(a.job.is_none());
    a.now += 3600;
    click(&mut a, "refresh");
    reply(&mut a, Err(Error::Timeout));
    assert!(a.note.is_some());
    assert_eq!(a.saved.selected().unwrap().age(a.now), 3600);
    click(&mut a, "weather-overflow");
    assert!(a.menu);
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
fn animation_policy_and_keyboard() {
    let mut a = sample(false);
    send(&mut a, Msg::Focused(false));
    assert!(!a.animate());
    send(&mut a, Msg::Focused(true));
    send(&mut a, Msg::Reduce);
    assert!(!a.animate());
    send(&mut a, Msg::Key(Key::Character("u".into()), true));
    assert!(a.saved.us && a.job.is_none());
    send(&mut a, Msg::Key(Key::Character("f".into()), true));
    assert_eq!(a.page, Page::Places);
    send(&mut a, Msg::Key(Key::Named(Named::Escape), false));
    assert_eq!(a.page, Page::Home)
}
#[test]
fn controls_fit_in_both_themes() {
    for dark in [false, true] {
        let mut a = empty(dark);
        for size in [app::MIN, app::SIZE, Size::new(868., 577.)] {
            send(&mut a, Msg::Resize(size));
            visible(&a, &["query", "submit", "source", "licence", "locations"])
        }
        let mut a = sample(dark);
        for size in [app::MIN, app::SIZE, Size::new(868., 577.)] {
            send(&mut a, Msg::Resize(size));
            visible(&a, &["star", "refresh", "source", "licence", "locations"]);
            if size != app::MIN {
                visible(&a, &["next", "prev"])
            }
        }
    }
}
#[test]
fn motion_pixels_and_static_opt_out() {
    let dir = tempfile::tempdir().unwrap();
    for (reduced, focused, should_change) in [
        (false, true, true),
        (true, true, false),
        (false, false, false),
    ] {
        let mut a = sample(false);
        a.saved.reduced = reduced;
        a.focused = focused;
        let name = dir.path().join(format!("test-{reduced}-{focused}"));
        let mut ui = iced_test::Simulator::with_size(Default::default(), a.window, view::root(&a));
        // Sample ahead of the extra wall-time redraw triggered by snapshot().
        let start = Instant::now();
        ui.simulate([iced::Event::Window(iced::window::Event::RedrawRequested(
            start,
        ))]);
        assert!(
            ui.snapshot(&a.theme())
                .unwrap()
                .matches_hash(&name)
                .unwrap()
        );
        ui.simulate([iced::Event::Window(iced::window::Event::RedrawRequested(
            start + Duration::from_secs(2),
        ))]);
        let unchanged = ui
            .snapshot(&a.theme())
            .unwrap()
            .matches_hash(&name)
            .unwrap();
        if should_change && a.reduce() {
            assert!(unchanged)
        } else {
            assert_eq!(
                !unchanged, should_change,
                "reduced {reduced}, focused {focused}"
            )
        }
    }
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
const FAMILIES: [(u8, &str); 11] = [
    (0, "clear"),
    (2, "fair"),
    (3, "cloud"),
    (45, "fog"),
    (53, "drizzle"),
    (63, "rain"),
    (81, "showers"),
    (67, "sleet"),
    (75, "snow"),
    (95, "storm"),
    (99, "hail"),
];

fn probe(
    ui: &mut iced_test::Simulator<'_, Msg>,
    id: &'static str,
) -> enzui_widgets::scroll_view::ScrollGeometry {
    let mut op = enzui_widgets::scroll_view::QueryScrollGeometry::new(Id::new(id));
    ui.operate(&mut op);
    op.result().unwrap_or_else(|| panic!("missing {id}"))
}

#[test]
fn search_action_occupies_trailing_slot_and_activates_once() {
    use iced::advanced::widget::{
        Operation,
        operation::{Outcome, TextInput},
    };
    #[derive(Default)]
    struct Editor(Option<iced::Rectangle>);
    impl Operation for Editor {
        fn text_input(&mut self, _: Option<&Id>, rect: iced::Rectangle, _: &mut dyn TextInput) {
            self.0 = Some(rect)
        }
        fn traverse(&mut self, f: &mut dyn FnMut(&mut dyn Operation)) {
            f(self)
        }
    }
    for dark in [false, true] {
        for size in [app::MIN, app::SIZE, Size::new(877., 585.)] {
            for method in ["Click", "Enter", "Tab-Tab-Space", "Clear"] {
                let mut a = empty(dark);
                a.window = size;
                send(&mut a, Msg::Query("Oslo".into()));
                let mut before = None;
                for active in [false, true] {
                    let mut ui = iced_test::Simulator::with_size(
                        Default::default(),
                        a.window,
                        view::root(&a),
                    );
                    ui.draw(&a.theme());
                    let id = Id::new(if active { "cancel" } else { "submit" });
                    let button = ui.find(id.clone()).unwrap().bounds();
                    let frame = ui.find(Id::new("search-frame")).unwrap().bounds();
                    let mut op = Editor::default();
                    ui.operate(&mut op);
                    let edit = op.0.unwrap();
                    assert!(edit.width > 100. && button.x >= edit.x + edit.width);
                    assert!(
                        button.x + button.width <= frame.x + frame.width
                            && button.x >= frame.x + frame.width * 0.6
                    );
                    assert!(
                        button.height == 30.
                            && button.width == 30.
                            && button.y >= frame.y
                            && button.y + button.height <= frame.y + frame.height
                    );
                    // First submission must not make the field jump as Search becomes Cancel.
                    if let Some(r) = before {
                        assert_eq!(frame, r)
                    }
                    before = Some(frame);
                    match method {
                        "Click" => {
                            ui.click(id).unwrap();
                        }
                        "Enter" => {
                            ui.click(Id::new("query")).unwrap();
                            ui.tap_key(Named::Enter);
                        }
                        _ => {
                            ui.click(Id::new("query")).unwrap();
                            let steps = if method == "Clear" { 1 } else { 2 };
                            for _ in 0..steps {
                                let mut focus: Box<dyn Operation> =
                                    Box::new(enzui_core::focus::focus_next_wrapping::<()>());
                                loop {
                                    ui.operate(&mut *focus);
                                    match focus.finish() {
                                        Outcome::Chain(op) => focus = op,
                                        _ => break,
                                    }
                                }
                            }
                            ui.tap_key(Named::Space);
                        }
                    }
                    let messages: Vec<_> = ui.into_messages().collect();
                    if method == "Clear" {
                        assert_eq!(
                            messages
                                .iter()
                                .filter(|m| matches!(m, Msg::Query(q) if q.is_empty()))
                                .count(),
                            1
                        );
                        assert!(
                            !messages
                                .iter()
                                .any(|m| matches!(m, Msg::Submit | Msg::Cancel))
                        );
                        break;
                    }
                    assert_eq!(
                        messages
                            .iter()
                            .filter(|m| if active {
                                matches!(m, Msg::Cancel)
                            } else {
                                matches!(m, Msg::Submit)
                            })
                            .count(),
                        1,
                        "{method} at {size:?}: {messages:?}"
                    );
                    for m in messages {
                        send(&mut a, m)
                    }
                    assert_eq!(a.job.is_some(), !active);
                }
            }
        }
    }
}

#[test]
fn narrow_scroll_navigation_reveals_content_but_keeps_credits_still() {
    for dark in [false, true] {
        for page in [Page::Home, Page::Places, Page::Info] {
            let mut a = sample(dark);
            a.focused = false;
            a.window = app::MIN;
            let (region, target, id) = match page {
                Page::Home => ("forecast-view", "next", "hourly"),
                Page::Info => {
                    send(&mut a, Msg::Info);
                    send(&mut a, Msg::Confirm(true));
                    ("info-view", "forget", "privacy")
                }
                Page::Places => {
                    send(&mut a, Msg::Places);
                    send(&mut a, Msg::Query("Oslo".into()));
                    send(&mut a, Msg::Submit);
                    reply(&mut a, Ok(Reply::Places(places())));
                    ("places-view", "place-4167241", "results")
                }
            };
            let mut ui =
                iced_test::Simulator::with_size(Default::default(), a.window, view::root(&a));
            ui.draw(&a.theme());
            let g = probe(&mut ui, region);
            assert!(g.is_overflowing_y() && !g.is_overflowing_x(), "{id}: {g:?}");
            let footer = ui.find(Id::new("source")).unwrap().bounds();
            ui.point_at(g.bounds.center());
            ui.tap_key(Named::End);
            ui.draw(&a.theme());
            assert!(probe(&mut ui, region).translation.y > 0., "{id}");
            let ctl = ui.find(Id::new(target)).unwrap();
            assert!(
                ctl.visible_bounds()
                    .is_some_and(|v| v.height >= ctl.bounds().height - 1.)
            );
            assert!(
                ctl.bounds().x + ctl.bounds().width
                    <= g.bounds.x + g.bounds.width
                        - enzui_theme::text_defaults::scrollbar().hit_width
                        + 0.5
            );
            assert_eq!(footer, ui.find(Id::new("source")).unwrap().bounds());
            ui.tap_key(Named::Home);
            ui.draw(&a.theme());
            assert_eq!(probe(&mut ui, region).translation.y, 0.);
            ui.scroll(iced::mouse::ScrollDelta::Pixels { x: 0., y: -55. });
            ui.draw(&a.theme());
            assert!(probe(&mut ui, region).translation.y > 0.);
            assert_eq!(ui.into_messages().count(), 0)
        }
    }
}

#[test]
fn overlay_scrollbar_follows_framework_and_desktop() {
    use enzui_core::desktop_settings::{DesktopSettings, with_settings};
    for dark in [false, true] {
        let mut a = sample(dark);
        a.window = app::MIN;
        send(&mut a, Msg::Reduce);
        let mut ui = iced_test::Simulator::with_size(Default::default(), a.window, view::root(&a));
        ui.draw(&a.theme());
        let g = probe(&mut ui, "forecast-view");
        assert!(g.is_overflowing_y());
        let temp = tempfile::tempdir().unwrap();
        let mut frame = |overlay: bool, x: f32| {
            with_settings(
                DesktopSettings {
                    overlay_scrolling: Some(overlay),
                    ..Default::default()
                },
                || {
                    let p = iced::Point::new(g.bounds.x + g.bounds.width - x, g.bounds.y + 132.);
                    ui.point_at(p);
                    ui.simulate([iced::Event::Mouse(iced::mouse::Event::CursorMoved {
                        position: p,
                    })]);
                    let image = ui.snapshot(&a.theme()).unwrap();
                    image.matches_image(temp.path().join("rest")).unwrap()
                },
            )
        };
        assert!(frame(true, 60.));
        assert!(!frame(true, 6.));
        assert!(frame(true, 60.));
        assert!(!frame(false, 60.));
    }
}

#[test]
fn every_scene_draws_and_respects_reduced_motion() {
    for (code, key) in FAMILIES {
        for day in [false, true] {
            assert_eq!(condition(code, day).0, key);
            let dir_tmp = tempfile::tempdir().unwrap();
            for reduced in [false, true] {
                let mut a = sample(false);
                a.saved.reduced = reduced;
                let expected = !a.reduce();
                let mut ui = iced_test::Simulator::with_size(
                    Default::default(),
                    Size::new(380., 170.),
                    view::scene(&a, key, day, 380., &condition(code, day).1),
                );
                // Sample ahead of the extra wall-time redraw triggered by snapshot().
                let start = Instant::now();
                ui.simulate([iced::Event::Window(iced::window::Event::RedrawRequested(
                    start,
                ))]);
                let frame = ui.snapshot(&a.theme()).unwrap();
                let path = dir_tmp.path().join(format!("{key}-{day}-{reduced}"));
                assert!(frame.matches_hash(&path).unwrap());
                ui.simulate([iced::Event::Window(iced::window::Event::RedrawRequested(
                    start + Duration::from_millis(2300),
                ))]);
                let changed = !ui
                    .snapshot(&a.theme())
                    .unwrap()
                    .matches_hash(&path)
                    .unwrap();
                assert_eq!(changed, expected, "{key} {day} reduced={reduced}")
            }
        }
    }
}

#[test]
fn age_only_changes_on_visible_boundaries() {
    let mut a = sample(false);
    let s = &mut a.saved.cache[0];
    s.at = s.forecast.current.time - 900;
    assert!(s.valid());
    s.at -= 1;
    assert!(!s.valid());
    s.at = T;
    s.forecast.current.time = T;
    assert_eq!(s.next_label(T), Some(T + FRESH));
    assert_eq!(s.next_label(T + FRESH), Some(T + EXPIRED));
    assert_eq!(s.next_label(T + EXPIRED), None);
    assert_eq!(s.next_label(T - 61), Some(T - 60));
    s.forecast.current.time = T - 1000;
    assert_eq!(s.next_label(T), Some(T + FRESH - 100));
    assert_eq!(s.next_label(T + FRESH - 100), Some(T + EXPIRED - 100));
    for t in [
        T,
        T + FRESH - 101,
        T + FRESH - 100,
        T + EXPIRED,
        T + EXPIRED + 60,
    ] {
        let _ = a.dispatch(Msg::Age, t);
        assert!(a.job.is_none());
    }
}
#[test]
fn deadline_tracks_visible_status_not_focus() {
    use iced::advanced::subscription::into_recipes;
    let mut a = empty(false);
    let count = |a: &Weather| into_recipes(a.subscription()).len();
    let plain = count(&a);
    a = sample(false);
    assert_eq!(count(&a), plain + 1);
    send(&mut a, Msg::Focused(false));
    assert_eq!(count(&a), plain + 1);
    send(&mut a, Msg::Resize(Size::ZERO));
    assert_eq!(count(&a), plain);
    send(&mut a, Msg::Resize(app::SIZE));
    assert_eq!(count(&a), plain + 1);
    send(&mut a, Msg::Info);
    assert_eq!(count(&a), plain);
    send(&mut a, Msg::Back);
    a.now = T + EXPIRED;
    assert_eq!(count(&a), plain);
    a.saved.cache.clear();
    assert_eq!(count(&a), plain);
    assert!(a.job.is_none());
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
fn compact_paging_roundtrips_the_partial_last_page() {
    let mut a = sample(false);
    send(&mut a, Msg::Resize(app::MIN));
    for start in [5, 10, 15, 19] {
        send(&mut a, Msg::Move(true));
        assert_eq!(a.hour, start);
    }
    for width in [325., 413., 516., 812., 325.] {
        send(&mut a, Msg::Resize(Size::new(width, 500.)));
        assert_eq!(a.hour + a.count(), 24);
    }
    for start in [15, 10, 5, 0] {
        send(&mut a, Msg::Move(false));
        assert_eq!(a.hour, start);
    }
    send(&mut a, Msg::Move(true));
    for width in [413., 516., 812., 325.] {
        send(&mut a, Msg::Resize(Size::new(width, 500.)));
        assert_eq!(a.hour, 5);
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
fn whole_city_row_activates_once_with_mouse_touch_and_keyboard() {
    use iced::{
        Event, Point,
        advanced::widget::{Operation, operation::Outcome},
        mouse::{Button, Event as Mouse},
        touch::{Event as Touch, Finger},
    };
    for method in 0..5 {
        let mut a = empty(method % 2 == 1);
        a.window = app::MIN;
        send(&mut a, Msg::Query("Oslo".into()));
        send(&mut a, Msg::Submit);
        reply(&mut a, Ok(Reply::Places(places())));
        let mut ui = iced_test::Simulator::with_size(Default::default(), a.window, view::root(&a));
        ui.draw(&a.theme());
        let target = Id::new("place-3143244");
        let bounds = ui.find(target.clone()).unwrap().bounds();
        assert!(bounds.width >= 242. && bounds.height >= 44.);
        if method < 2 {
            ui.point_at(Point::new(
                if method == 0 {
                    bounds.x + 5.
                } else {
                    bounds.x + bounds.width - 5.
                },
                bounds.center().y,
            ));
            ui.simulate([
                Event::Mouse(Mouse::ButtonPressed(Button::Left)),
                Event::Mouse(Mouse::ButtonReleased(Button::Left)),
            ]);
        } else if method == 2 {
            let position = bounds.center();
            let id = Finger(0);
            ui.simulate([
                Event::Touch(Touch::FingerPressed { id, position }),
                Event::Touch(Touch::FingerLifted { id, position }),
            ]);
        } else {
            let mut op: Box<dyn Operation> = enzui_core::focus::focus_and_reveal_id::<()>(target);
            loop {
                ui.operate(&mut *op);
                match op.finish() {
                    Outcome::Chain(next) => op = next,
                    _ => break,
                }
            }
            ui.tap_key(if method == 3 {
                Named::Enter
            } else {
                Named::Space
            });
        }
        let m = ui.into_messages().collect::<Vec<_>>();
        assert_eq!(
            m.iter()
                .filter(|x| matches!(x,Msg::Select(p) if p.id==3143244))
                .count(),
            1,
            "{method} {m:?}"
        );
        for m in m {
            send(&mut a, m)
        }
        assert_eq!(a.page, Page::Home);
        assert!(
            matches!(a.job.as_ref().map(|j|&j.request),Some(Request::Weather(p)) if p.id==3143244)
        );
    }
    let mut a = sample(false);
    send(&mut a, Msg::Star);
    send(&mut a, Msg::Places);
    click(&mut a, "remove-3143244");
    assert_eq!(a.page, Page::Places);
    assert!(!a.favorite(oslo().id) && a.job.is_none());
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
fn weekday_respects_forecast_zone_and_desktop_language() {
    use enzui_core::localization::{Catalog, Localizer};
    let now = "2026-12-13T23:45:00Z"
        .parse::<jiff::Timestamp>()
        .unwrap()
        .as_second();
    let tz = jiff::tz::TimeZone::get("Europe/Oslo").unwrap();
    let english = Localizer::new(
        Catalog::default(),
        vec!["en-US".parse().unwrap()],
        "en-US".parse().unwrap(),
    );
    assert_eq!(english.scope(|| crate::i18n::weekday(now, &tz)), "Mon");
    assert_eq!(
        english.scope(|| crate::i18n::weekday(now, &jiff::tz::TimeZone::UTC)),
        "Sun"
    );
    let french = Localizer::new(
        Catalog::default(),
        vec!["fr-FR".parse().unwrap()],
        "en-US".parse().unwrap(),
    );
    assert_eq!(french.scope(|| crate::i18n::weekday(now, &tz)), "lun.");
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
fn titlebar_keeps_long_city_and_native_actions_separate() {
    for dark in [false, true] {
        let _scope = enzui_core::widget_runtime::WidgetRuntimeScope::new();
        for size in [app::MIN, app::SIZE, Size::new(984., 680.)] {
            let mut a = sample(dark);
            send(&mut a, Msg::Resize(size));
            let p = a.saved.current.as_mut().unwrap();
            p.name = "Saint-Jean-de-la-Rivière-du-Nord".into();
            p.country = "United States".into();
            p.country_code = Some("US".into());
            a.saved.cache[0].place = p.clone();
            visible(
                &a,
                &[
                    "location-title",
                    "star",
                    "refresh",
                    "open-places",
                    "weather-overflow",
                ],
            );
            let mut ui = iced_test::Simulator::with_size(Default::default(), size, view::root(&a));
            ui.draw(&a.theme());
            if size == app::MIN {
                assert!(ui.find("USA").is_ok());
            } else if size.width > 900. {
                assert!(ui.find("United States").is_ok());
            }
            let mut bounds = |k| ui.find(Id::new(k)).unwrap().bounds();
            let top = bounds("forecast-view").y;
            let title = bounds("location-title");
            let postcard = bounds("postcard");
            assert!(postcard.y >= top && postcard.y < top + 8.);
            let mut earlier = title.x + title.width;
            for k in ["star", "refresh", "open-places", "weather-overflow"] {
                let b = bounds(k);
                assert!(
                    b.width >= 24. && b.height >= 24. && b.x >= earlier - 0.1,
                    "{k}: {b:?}, earlier={earlier}, title={title:?}"
                );
                assert!(b.y >= 0. && b.y + b.height <= top + 1.);
                earlier = b.x + b.width;
            }
            assert!(title.width > 44. && title.height <= 36.);
            assert!(ui.find("Weather").is_err());
            drop(ui);
            click(&mut a, "star");
            assert!(a.favorite(oslo().id));
            click(&mut a, "open-places");
            assert_eq!(a.page, Page::Places);
            visible(&a, &["back", "query", "weather-overflow"]);
        }
    }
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

#[test]
fn roomy_windows_show_more_forecast_and_keep_metric_values_centered() {
    use crate::layout::{ForecastLayout, Mode};
    for (size, mode) in [
        (app::MIN, Mode::Tabs),
        (app::SIZE, Mode::Tabs),
        (Size::new(440., 850.), Mode::Stack),
        (Size::new(984., 680.), Mode::Split),
        (Size::new(1280., 850.), Mode::Split),
    ] {
        let mut a = sample(mode == Mode::Split);
        send(&mut a, Msg::Resize(size));
        let layout = ForecastLayout::new(size);
        assert!(layout.mode == mode);
        let mut ui = iced_test::Simulator::with_size(Default::default(), size, view::root(&a));
        ui.draw(&a.theme());
        let has_switch = ui.find(Id::new("forecast-days")).is_ok();
        let mut bounds = |k: &str| ui.find(Id::from(k.to_owned())).unwrap().bounds();
        let card = bounds("postcard");
        let hours = bounds("hourly-panel");
        let mut previous_width: Option<f32> = None;
        for k in ["humidity", "wind", "daylight"] {
            let base = bounds(&format!("metric-{k}"));
            let label = bounds(&format!("metric-{k}-label"));
            let value = bounds(&format!("metric-{k}-value"));
            assert!((base.center().x - label.center().x).abs() < 0.3);
            assert!((base.center().x - value.center().x).abs() < 0.3);
            if let Some(w) = previous_width {
                assert!((base.width - w).abs() < 0.3);
            }
            previous_width = Some(base.width);
        }
        assert_eq!(has_switch, mode == Mode::Tabs);
        if has_switch {
            assert!(ui.find(Id::new("daily-6")).is_err());
        } else {
            let week = bounds("daily-0");
            let last = ui.find(Id::new("daily-6")).unwrap();
            let span = last.visible_bounds().expect("last forecast day visible");
            assert!(
                span.height >= last.bounds().height - 1.,
                "{size:?} {span:?} vs {:?}",
                last.bounds()
            );
            assert!(last.bounds().height > if mode == Mode::Split { 58. } else { 30. });
            if mode == Mode::Split {
                assert!(card.x + card.width < week.x + 1. && card.width > 450.);
            } else {
                assert!(week.y > hours.y + hours.height);
            }
        }
        let g = probe(&mut ui, "forecast-view");
        assert!(!g.is_overflowing_x() && g.bounds.width >= size.width - 1.);
    }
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
