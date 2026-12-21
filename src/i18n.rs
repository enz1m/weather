use enzui_core::localization::{self, CatalogBuilder, Localizer};

include!(concat!(env!("OUT_DIR"), "/embedded_locales.rs"));

pub(crate) fn from_environment() -> Localizer {
    from_env_reader(|key| std::env::var(key).ok())
}

fn explicit_category_locale_from_env(
    category: localization::LocaleCategory,
    read: impl Fn(&str) -> Option<String>,
) -> Option<localization::Locale> {
    if read("ENZUI_LOCALE")
        .and_then(|tag| tag.parse::<localization::Locale>().ok())
        .is_some()
    {
        return None;
    }
    ["LC_ALL", category.variable()]
        .into_iter()
        .filter_map(&read)
        .find_map(|value| localization::Locale::from_posix(&value).ok())
}

fn from_env_reader(read: impl Fn(&str) -> Option<String>) -> Localizer {
    let preferred = read("ENZUI_LOCALE")
        .and_then(|tag| tag.parse().ok())
        .map_or_else(
            || localization::preferred_locales_from_env(&read),
            |locale| vec![locale],
        );
    let localizer = localizer(preferred);
    for category in localization::LocaleCategory::ALL {
        let _ = localizer.set_category_locale(
            category,
            explicit_category_locale_from_env(category, &read),
        );
    }
    localizer
}

pub(crate) fn localizer(locales: Vec<localization::Locale>) -> Localizer {
    let mut catalog = CatalogBuilder::new();
    for &(locale, source) in LOCALES {
        if locale == "en-US" {
            catalog
                .add_resource(locale, source)
                .expect("valid English catalog");
        } else if let Err(error) = catalog.add_resource(locale, source) {
            eprintln!("warning: skipping invalid locale {locale:?}: {error}");
        }
    }
    Localizer::new(catalog.build(), locales, localization::Locale::default())
}

pub(crate) fn tr(source: &str) -> String {
    let key = match source {
        "Weather" => "weather-app",
        "Find a city" => "weather-find-city",
        "Back" => "weather-back",
        "Cancel forecast refresh" => "weather-cancel-refresh",
        "Use °C & km/h" => "weather-use-celsius",
        "Use °F & mph" => "weather-use-fahrenheit",
        "Follow system motion" => "weather-follow-system-motion",
        "Reduce motion" => "weather-reduce-motion",
        "Data & privacy" => "weather-data-privacy",
        "Data & privacy · Agent access on" => "weather-data-privacy-agent-on",
        "Session only · local storage unavailable" => "weather-session-only",
        "Offline mode · saved forecasts only" => "weather-offline-only",
        "Agent access · Off" => "weather-agent-off",
        "Agent access · On" => "weather-agent-on",
        "Allow requests" => "weather-allow-requests",
        "Connecting…" => "weather-connecting",
        "Cancel" => "weather-cancel",
        "Turn off" => "weather-turn-off",
        "Disconnected" => "weather-disconnected",
        "Retry" => "weather-retry",
        "MCP Center asks before each read. Agents get this forecast, not place names or coordinates. They may send it elsewhere." => {
            "weather-agent-consent"
        }
        "Access ends when you switch places or quit." => "weather-access-ends",
        "Clear all" => "weather-clear-all",
        "Remove all saved places and forecasts from this device?" => "weather-clear-confirmation",
        "Clear saved places & forecasts…" => "weather-clear-saved",
        "Done" => "weather-done",
        "Forecasts by Open-Meteo" => "weather-forecasts-by",
        "Model estimates, not station readings. Values are rounded and converted locally. Times follow the forecast location. Place names come from GeoNames. Data: CC BY 4.0." => {
            "weather-forecast-description"
        }
        "The free service is for noncommercial use. This is not an emergency alert service." => {
            "weather-service-notice"
        }
        "Service terms" => "weather-service-terms",
        "Only when you ask" => "weather-only-when-you-ask",
        "Search sends the city name. Choosing a place or refreshing sends its coordinates rounded to two decimals. No GPS, IP lookup or analytics. The service sees your connection address." => {
            "weather-search-privacy"
        }
        "Cities and forecasts stay on this device. Refresh manually. A forecast is marked old 30 minutes after download or 45 minutes after model time, whichever comes first. Expired data is hidden." => {
            "weather-local-data"
        }
        "Weather stores forecasts locally. Refresh manually. A forecast is marked old 30 minutes after download or 45 minutes after model time, whichever comes first. Expired data is hidden." => {
            "weather-local-data-shared"
        }
        "Ctrl+F  Find city     Ctrl+R  Refresh     Ctrl+U  Units" => "weather-shortcuts",
        "Sun and cloud over the lake" => "weather-sun-cloud-lake",
        "Moon and cloud over the lake" => "weather-moon-cloud-lake",
        "Choose a city" => "weather-choose-city",
        "Places" => "weather-places",
        "Cancel city search" => "weather-cancel-search",
        "Search" => "weather-search",
        "Search for this city" => "weather-search-city",
        "City name" => "weather-city-name",
        "Search sends a city name to Open-Meteo. Choose a result to share its rounded city coordinates." => {
            "weather-search-disclosure"
        }
        "Looking up places…" => "weather-looking-up",
        "No places found" => "weather-no-places",
        "Check the spelling or try a nearby city." => "weather-check-spelling",
        "No saved places. Restart without --offline to search." => "weather-no-saved-offline",
        "Saved" => "weather-saved",
        "Remove from favorites" => "weather-remove-favorite",
        "View forecast" => "weather-view-forecast",
        "Selecting a city sends its rounded coordinates to Open-Meteo." => {
            "weather-select-disclosure"
        }
        "Save place" => "weather-save-place",
        "Refresh forecast" => "weather-refresh-forecast",
        "Getting the weather…" => "weather-getting",
        "Forecast expired" => "weather-expired",
        "No forecast yet" => "weather-no-forecast",
        "Connect to refresh this city." => "weather-connect-refresh",
        "Refresh, or use search to choose another city." => "weather-refresh-or-search",
        "Updating forecast…" => "weather-updating",
        "Seven days" => "weather-seven-days",
        "Hourly" => "weather-hourly",
        "7 days" => "weather-7-days",
        "Forecast view" => "weather-forecast-view",
        "High" => "weather-high",
        "Low" => "weather-low",
        "Humidity" => "weather-humidity",
        "Wind" => "weather-wind",
        "Sunrise" => "weather-sunrise",
        "Sunset" => "weather-sunset",
        "Daylight" => "weather-daylight",
        "N" => "weather-direction-n",
        "NE" => "weather-direction-ne",
        "E" => "weather-direction-e",
        "SE" => "weather-direction-se",
        "S" => "weather-direction-s",
        "SW" => "weather-direction-sw",
        "W" => "weather-direction-w",
        "NW" => "weather-direction-nw",
        "Previous hours" => "weather-previous-hours",
        "Next hours" => "weather-next-hours",
        "Precipitation %" => "weather-precipitation-percent",
        "Day" => "weather-day",
        "Precip." => "weather-precip",
        "Enter a city name using 2–64 characters." => "weather-enter-city",
        "Just checked. Try refreshing again in a minute." => "weather-just-checked",
        "Eight saved places. Remove one to save another." => "weather-eight-saved",
        "Offline mode. Restart without --offline to connect." => "weather-error-offline",
        "Request timed out. Try again when connected." => "weather-error-timeout",
        "Request limit reached. Please wait before trying again." => "weather-error-traffic",
        "Can’t reach Open-Meteo. Check your connection." => "weather-error-network",
        "Open-Meteo isn’t available right now." => "weather-error-service",
        "Install curl at /usr/bin/curl to get forecasts." => "weather-error-tool",
        "Unexpected forecast or place data. Try again later." => "weather-error-format",
        "Cancelled." => "weather-error-cancelled",
        "Sunny" => "weather-condition-sunny",
        "Clear" => "weather-condition-clear",
        "Mostly clear" => "weather-condition-mostly-clear",
        "Partly cloudy" => "weather-condition-partly-cloudy",
        "Overcast" => "weather-condition-overcast",
        "Fog" => "weather-condition-fog",
        "Drizzle" => "weather-condition-drizzle",
        "Icy drizzle" => "weather-condition-icy-drizzle",
        "Rain" => "weather-condition-rain",
        "Heavy rain" => "weather-condition-heavy-rain",
        "Freezing rain" => "weather-condition-freezing-rain",
        "Snow" => "weather-condition-snow",
        "Heavy snow" => "weather-condition-heavy-snow",
        "Rain showers" => "weather-condition-rain-showers",
        "Snow showers" => "weather-condition-snow-showers",
        "Thunderstorm" => "weather-condition-thunderstorm",
        "Hailstorm" => "weather-condition-hailstorm",
        "Unknown" => "weather-condition-unknown",
        "Read the selected place’s cached weather without its name or coordinates." => {
            "weather-agent-description"
        }
        "Read the selected forecast" => "weather-agent-function-name",
        "Read Weather’s cached model estimate and up to six future hours (default three). Stale means old, not current. No place names, other places, coordinates or refresh. Credit Open-Meteo." => {
            "weather-agent-function-description"
        }
        "Use 0 to 6 whole hours." => "weather-agent-invalid-hours",
        "Check curl HTTPS support, timezone data and scene assets." => "weather-check-failed",
        "Usage: enzim-weather [--offline] [--standalone] [--light | --dark] [--reduce-motion] [--check | --check-local | --version]" => {
            "weather-cli-usage"
        }
        "Unknown option. Use enzim-weather --help." => "weather-unknown-option",
        "Weather needs a graphical session. Use enzim-weather --check for a headless self-check." => {
            "weather-graphical-session"
        }
        other => return other.to_owned(),
    };
    let translated = localization::text(key);
    if translated == key {
        source.to_owned()
    } else {
        translated
    }
}

pub(crate) fn unsave(place: &str) -> String {
    enzui_core::localized!("weather-unsave", "place" => place)
}

pub(crate) fn forecast_for(place: &str, area: &str) -> String {
    enzui_core::localized!("weather-forecast-for", "place" => place, "area" => area)
}

pub(crate) fn feels_like(temperature: &str) -> String {
    enzui_core::localized!("weather-feels-like", "temperature" => temperature)
}

pub(crate) fn high_low(high: &str, low: &str) -> String {
    enzui_core::localized!(
        "weather-high-low",
        "high" => tr("High"),
        "high_temperature" => high,
        "low" => tr("Low"),
        "low_temperature" => low,
    )
}

pub(crate) fn old_forecast(time: &str) -> String {
    enzui_core::localized!("weather-old-forecast", "time" => time)
}

pub(crate) fn forecast_time(date: &str, time: &str) -> String {
    enzui_core::localized!("weather-forecast-time", "date" => date, "time" => time)
}

pub(crate) fn saved_at(time: &str) -> String {
    enzui_core::localized!("weather-saved-at", "time" => time)
}

pub(crate) fn updated_at(time: &str) -> String {
    enzui_core::localized!("weather-updated-at", "time" => time)
}

pub(crate) fn current_summary(temperature: &str, unit: &str, condition: &str) -> String {
    enzui_core::localized!(
        "weather-current-summary",
        "temperature" => temperature,
        "unit" => unit,
        "condition" => condition,
    )
}

pub(crate) fn hourly_tooltip(time: &str, condition: &str) -> String {
    enzui_core::localized!("weather-hourly-tooltip", "time" => time, "condition" => condition)
}

pub(crate) fn hourly_range(start: &str, end: &str) -> String {
    enzui_core::localized!("weather-hourly-range", "start" => start, "end" => end)
}

pub(crate) fn timezone_range(range: &str, start: &str, end: &str) -> String {
    enzui_core::localized!(
        "weather-timezone-range",
        "range" => range,
        "start" => start,
        "end" => end,
    )
}

pub(crate) fn week_columns() -> String {
    enzui_core::localized!(
        "weather-week-columns",
        "precipitation" => tr("Precip."),
        "low" => tr("Low"),
        "high" => tr("High"),
    )
}

pub(crate) fn cli_ready(version: &str) -> String {
    enzui_core::localized!("weather-check-ready", "version" => version)
}

pub(crate) fn diagnose(available: bool) -> String {
    enzui_core::localized!("weather-diagnose", "available" => available)
}

pub(crate) fn rtl() -> bool {
    localization::current().locale().direction() == enzui_core::placement::Direction::RightToLeft
}

pub(crate) fn time(t: i64, zone: &jiff::tz::TimeZone) -> String {
    use enzui_core::{localization::LocaleCategory, time_of_day::TimeOfDay};
    jiff::Timestamp::from_second(t)
        .ok()
        .and_then(|timestamp| {
            let datetime = timestamp.to_zoned(zone.clone()).datetime();
            let time = TimeOfDay::new(
                datetime.hour().try_into().ok()?,
                datetime.minute().try_into().ok()?,
                datetime.second().try_into().ok()?,
            )?;
            localization::current()
                .locale_for(LocaleCategory::Time)
                .format_time(time, false)
                .ok()
        })
        .unwrap_or_else(|| crate::model::fmt(t, zone, "%H:%M"))
}

pub(crate) fn compact_hour(t: i64, zone: &jiff::tz::TimeZone) -> String {
    use enzui_core::time_of_day::TimeOfDay;
    jiff::Timestamp::from_second(t)
        .ok()
        .and_then(|timestamp| {
            let datetime = timestamp.to_zoned(zone.clone()).datetime();
            let hour = datetime.hour().try_into().ok()?;
            let time = TimeOfDay::new(hour, 0, 0)?;
            localization::current().format_compact_hour(time).ok()
        })
        .unwrap_or_else(|| crate::model::fmt(t, zone, "%H"))
}

pub(crate) fn weekday(t: i64, zone: &jiff::tz::TimeZone) -> String {
    use enzui_core::{calendar_semantics::CalendarLabels, localization::LocaleCalendarLabels};
    date_parts(t, zone)
        .and_then(|(_, date)| {
            LocaleCalendarLabels::new(&localization::current())
                .ok()
                .map(|labels| labels.weekday_short(date.weekday()))
        })
        .unwrap_or_else(|| crate::model::fmt(t, zone, "%a"))
}

pub(crate) fn day_number(t: i64, zone: &jiff::tz::TimeZone) -> String {
    use enzui_core::{calendar_semantics::CalendarLabels, localization::LocaleCalendarLabels};
    date_parts(t, zone)
        .and_then(|(_, date)| {
            LocaleCalendarLabels::new(&localization::current())
                .ok()
                .map(|labels| labels.day_number(date.day()))
        })
        .unwrap_or_else(|| crate::model::fmt(t, zone, "%d"))
}

pub(crate) fn date_time(t: i64, zone: &jiff::tz::TimeZone) -> String {
    use enzui_core::localization::{DateStyle, LocaleCategory};
    date_parts(t, zone)
        .and_then(|(_, date)| {
            localization::current()
                .locale_for(LocaleCategory::Time)
                .format_date(date, DateStyle::Medium)
                .ok()
        })
        .unwrap_or_else(|| crate::model::fmt(t, zone, "%d %b"))
}

fn date_parts(
    t: i64,
    zone: &jiff::tz::TimeZone,
) -> Option<(jiff::civil::DateTime, enzui_core::civil_date::Date)> {
    let datetime = jiff::Timestamp::from_second(t)
        .ok()?
        .to_zoned(zone.clone())
        .datetime();
    let date = enzui_core::civil_date::Date::new(
        datetime.year().into(),
        datetime.month().try_into().ok()?,
        datetime.day().try_into().ok()?,
    )?;
    Some((datetime, date))
}

#[cfg(test)]
mod tests {
    use super::*;
    use enzui_core::localization::{Locale, coverage};

    #[test]
    fn catalogs_cover_every_message_and_resolve_translations() {
        let english = include_str!("../assets/locales/en-US.ftl");
        for (locale, source) in LOCALES {
            assert!(coverage(english, source).unwrap().is_complete(), "{locale}");
        }
        let localizer = localizer(vec!["de".parse::<Locale>().unwrap()]);
        localizer.scope(|| {
            assert_eq!(tr("Done"), "Fertig");
            assert_eq!(tr("Weather"), "Wetter");
            assert_eq!(tr("Heavy rain"), "Starker Regen");
            assert_eq!(tr("NE"), "NO");
            assert!(unsave("Berlin").contains("Berlin"));
            assert_eq!(feels_like("12°"), "Gefühlt \u{2068}12°\u{2069}");
            assert!(forecast_for("Berlin", "Deutschland").contains("Deutschland"));
            localizer.set_category_locale(
                localization::LocaleCategory::Time,
                Some("de".parse().unwrap()),
            );
            let zone = jiff::tz::TimeZone::get("Europe/Berlin").unwrap();
            let date = "2026-12-13T11:05:00Z"
                .parse::<jiff::Timestamp>()
                .unwrap()
                .as_second();
            assert_eq!(time(date, &zone), "12:05");
            assert_eq!(day_number(date, &zone), "13");
        });
    }

    #[test]
    fn every_german_message_resolves_from_the_german_catalog() {
        let localizer = localizer(vec!["de".parse().unwrap()]);
        let english = include_str!("../assets/locales/en-US.ftl");
        for line in english.lines().filter_map(|line| line.split_once(" = ")) {
            if !line.0.starts_with("weather-") {
                continue;
            }
            let key = line.0;
            let arguments = localization::Arguments::from_iter([
                ("place", "Berlin"),
                ("area", "Deutschland"),
                ("temperature", "12°"),
                ("unit", "C"),
                ("condition", "Regen"),
                ("high", "Max."),
                ("high_temperature", "15°"),
                ("low", "Min."),
                ("low_temperature", "8°"),
                ("time", "12:30"),
                ("date", "13. Dez."),
                ("start", "Mo"),
                ("end", "Di"),
                ("range", "Mo / Di"),
                ("precipitation", "Niederschlag"),
                ("version", "1"),
                ("available", "true"),
            ]);
            let resolved = localizer.resolve(
                key,
                (english_value(key).contains("{ $")).then_some(&arguments),
            );
            assert_eq!(resolved.locale.as_deref(), Some("de"), "{key}");
            assert!(resolved.errors.is_empty(), "{key}: {:?}", resolved.errors);
        }
    }

    fn english_value(key: &str) -> &str {
        include_str!("../assets/locales/en-US.ftl")
            .lines()
            .find_map(|line| line.strip_prefix(&format!("{key} = ")))
            .unwrap_or_else(|| panic!("missing English key {key}"))
    }

    #[test]
    fn agent_permission_catalog_stays_english() {
        let localizer = localizer(vec![Locale::default()]);
        localizer.scope(|| {
            assert_eq!(
                tr("Read the selected forecast"),
                "Read the selected forecast"
            );
        });
    }

    #[test]
    fn localized_controls_fit_in_compact_layouts() {
        for locale in ["de", "ar"] {
            let localizer = localizer(vec![locale.parse().unwrap()]);
            localizer.scope(|| {
                for dark in [false, true] {
                    let mut app = crate::tests::empty(dark);
                    for size in [crate::app::MIN, crate::app::SIZE] {
                        crate::tests::send(&mut app, crate::app::Msg::Resize(size));
                        crate::tests::visible(&app, &["query", "submit", "source", "licence"]);
                    }
                    let mut app = crate::tests::sample(dark);
                    for size in [crate::app::MIN, crate::app::SIZE] {
                        crate::tests::send(&mut app, crate::app::Msg::Resize(size));
                        crate::tests::visible(&app, &["star", "refresh", "source", "licence"]);
                        if size != crate::app::MIN {
                            crate::tests::visible(&app, &["next", "prev"]);
                        }
                    }
                }
            });
        }
    }

    #[test]
    fn german_language_uses_24_hour_time_despite_english_lang() {
        let localizer = from_env_reader(|key| match key {
            "LANGUAGE" => Some("de".to_owned()),
            "LANG" => Some("en_US.UTF-8".to_owned()),
            _ => None,
        });
        let utc = jiff::tz::TimeZone::UTC;
        // 2026-12-21T16:30:00Z
        let ts = 1797870600_i64;
        localizer.scope(|| {
            assert_eq!(time(ts, &utc), "16:30");
            assert_eq!(compact_hour(ts, &utc), "16");
        });
    }
}
