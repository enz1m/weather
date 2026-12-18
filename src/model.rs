//! Bounded, typed API payloads. Only rounded public place coordinates survive a search.
use jiff::{Timestamp, tz::TimeZone};
use serde::{Deserialize, Serialize};
use std::collections::HashSet;
pub const MAX_STARS: usize = 8;
pub const FRESH: i64 = 1800;
pub const EXPIRED: i64 = 48 * 3600;
pub fn now() -> i64 {
    Timestamp::now().as_second()
}
pub fn fmt(t: i64, tz: &TimeZone, pattern: &str) -> String {
    Timestamp::from_second(t)
        .map(|s| s.to_zoned(tz.clone()).strftime(pattern).to_string())
        .unwrap_or_else(|_| "—".into())
}
pub fn query_ok(q: &str) -> bool {
    (2..=64).contains(&q.trim().chars().count())
        && clean(q, 96)
        && q.chars().any(|c| c.is_alphanumeric())
}
fn clean(s: &str, max: usize) -> bool {
    !s.trim().is_empty()
        && s.chars().count() <= max
        && !s
            .chars()
            .any(|c| c.is_control() || matches!(c,'\u{202a}'..='\u{202e}'|'\u{2066}'..='\u{2069}'))
}
fn geovalid(lat: f64, lon: f64) -> bool {
    (-90.0..=90.0).contains(&lat) && (-180.0..=180.0).contains(&lon)
}
fn timegood(t: i64) -> bool {
    (946684800..4102444800).contains(&t)
}
fn validzone(s: &str) -> bool {
    clean(s, 80)
        && s.split('/').all(|p| {
            !p.is_empty()
                && p.bytes()
                    .all(|b| b.is_ascii_alphanumeric() || b"-+_".contains(&b))
        })
        && TimeZone::get(s).is_ok()
}
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct Place {
    pub id: u64,
    pub name: String,
    pub region: String,
    pub country: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub country_code: Option<String>,
    pub lat: i32,
    pub lon: i32,
    pub zone: String,
}
impl Place {
    pub fn valid(&self) -> bool {
        self.id > 0
            && (-9000..=9000).contains(&self.lat)
            && (-18000..=18000).contains(&self.lon)
            && clean(&self.name, 90)
            && clean(&self.country, 90)
            && (self.region.is_empty() || clean(&self.region, 100))
            && validzone(&self.zone)
    }
    pub fn coords(&self) -> (f64, f64) {
        (self.lat as f64 / 100., self.lon as f64 / 100.)
    }
    pub fn short_country(&self) -> Option<&str> {
        let code = self
            .country_code
            .as_deref()
            .filter(|s| s.len() == 2 && s.bytes().all(|b| b.is_ascii_uppercase()))
            .or_else(|| {
                // Older saved locations have only the English name from geocoding.
                include_str!("../assets/countries.tsv")
                    .lines()
                    .find_map(|line| {
                        let (code, name) = line.split_once('\t')?;
                        (name == self.country).then_some(code)
                    })
            })?;
        Some(if code == "US" { "USA" } else { code })
    }
    pub fn area(&self) -> String {
        if self.region.is_empty() || self.region == self.name || self.region == self.country {
            self.country.clone()
        } else {
            format!("{}, {}", self.region, self.country)
        }
    }
}
#[derive(Deserialize)]
struct Geocode {
    #[serde(default)]
    results: Vec<Geo>,
    #[serde(default)]
    error: bool,
}
#[derive(Deserialize)]
struct Geo {
    id: u64,
    name: String,
    latitude: f64,
    longitude: f64,
    country: Option<String>,
    country_code: Option<String>,
    admin1: Option<String>,
    timezone: Option<String>,
}
pub fn search_results(data: &[u8]) -> Option<Vec<Place>> {
    let g: Geocode = serde_json::from_slice(data).ok()?;
    if g.error || g.results.len() > 5 {
        return None;
    }
    let had = !g.results.is_empty();
    let mut ids = HashSet::new();
    let list: Vec<_> = g
        .results
        .into_iter()
        .filter_map(|g| {
            if !geovalid(g.latitude, g.longitude) {
                return None;
            }
            let p = Place {
                id: g.id,
                name: g.name,
                country: g.country?,
                country_code: g.country_code,
                region: g.admin1.unwrap_or_default(),
                lat: (100. * g.latitude).round() as i32,
                lon: (100. * g.longitude).round() as i32,
                zone: g.timezone?,
            };
            (p.valid() && ids.insert(p.id)).then_some(p)
        })
        .collect();
    (!had || !list.is_empty()).then_some(list)
}
#[derive(Serialize, Deserialize, Debug, Clone)]
pub struct Current {
    pub time: i64,
    pub temperature_2m: f32,
    pub apparent_temperature: f32,
    pub weather_code: u8,
    pub is_day: u8,
    pub relative_humidity_2m: u8,
    pub wind_speed_10m: f32,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub wind_direction_10m: Option<u16>,
}
#[derive(Serialize, Deserialize, Debug, Clone)]
pub struct Hourly {
    pub time: Vec<i64>,
    pub temperature_2m: Vec<f32>,
    pub weather_code: Vec<u8>,
    pub is_day: Vec<u8>,
    pub precipitation_probability: Vec<Option<u8>>,
}
#[derive(Serialize, Deserialize, Debug, Clone)]
pub struct Daily {
    pub time: Vec<i64>,
    pub temperature_2m_max: Vec<f32>,
    pub temperature_2m_min: Vec<f32>,
    pub weather_code: Vec<u8>,
    pub precipitation_probability_max: Vec<Option<u8>>,
    pub sunrise: Vec<Option<i64>>,
    pub sunset: Vec<Option<i64>>,
}
#[derive(Debug, Clone, Deserialize, Serialize)]
struct CurrentUnits {
    time: String,
    temperature_2m: String,
    apparent_temperature: String,
    wind_speed_10m: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    wind_direction_10m: Option<String>,
    relative_humidity_2m: String,
    weather_code: String,
}
#[derive(Debug, Clone, Deserialize, Serialize)]
struct HourlyUnits {
    time: String,
    temperature_2m: String,
    precipitation_probability: String,
    weather_code: String,
}
#[derive(Debug, Clone, Deserialize, Serialize)]
struct DailyUnits {
    time: String,
    temperature_2m_max: String,
    temperature_2m_min: String,
    precipitation_probability_max: String,
    sunrise: String,
    sunset: String,
    weather_code: String,
}
#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct Forecast {
    latitude: f64,
    longitude: f64,
    pub timezone: String,
    pub current: Current,
    pub hourly: Hourly,
    pub daily: Daily,
    current_units: CurrentUnits,
    hourly_units: HourlyUnits,
    daily_units: DailyUnits,
}
pub fn temp(value: f32, us: bool) -> String {
    let n = if us { value * 1.8 + 32. } else { value }.round() as i32;
    format!("{n}°").replace('-', "−")
}
pub fn wind(value: f32, us: bool) -> String {
    if us {
        format!("{} mph", (value * 0.621371).round() as u32)
    } else {
        format!("{} km/h", value.round() as u32)
    }
}
pub fn chance(n: Option<u8>) -> String {
    n.map_or_else(|| "—".into(), |p| format!("{p}%"))
}
pub fn condition(w: u8, day: bool) -> (&'static str, String) {
    let (key, name) = match w {
        0 => ("clear", if day { "Sunny" } else { "Clear" }),
        1 => ("fair", "Mostly clear"),
        2 => ("fair", "Partly cloudy"),
        3 => ("cloud", "Overcast"),
        45 | 48 => ("fog", "Fog"),
        51 | 53 | 55 => ("drizzle", "Drizzle"),
        56 | 57 => ("sleet", "Icy drizzle"),
        61 | 63 => ("rain", "Rain"),
        65 => ("rain", "Heavy rain"),
        66 | 67 => ("sleet", "Freezing rain"),
        71 | 73 | 77 => ("snow", "Snow"),
        75 => ("snow", "Heavy snow"),
        80..=82 => ("showers", "Rain showers"),
        85 | 86 => ("snow", "Snow showers"),
        95 => ("storm", "Thunderstorm"),
        96 | 99 => ("hail", "Hailstorm"),
        _ => ("cloud", "Unknown"),
    };
    (key, crate::i18n::tr(name))
}
fn temp_ok(x: f32) -> bool {
    (-125.0..=90.0).contains(&x)
}
fn code_ok(x: u8) -> bool {
    condition(x, true).1 != "Unknown"
}
impl Forecast {
    pub fn parse(bytes: &[u8], p: &Place, at: i64) -> Option<Self> {
        let f: Self = serde_json::from_slice(bytes).ok()?;
        f.valid_at(p, at).then_some(f)
    }
    fn valid_at(&self, place: &Place, at: i64) -> bool {
        self.valid(place)
            && self.current.time <= at.saturating_add(900)
            && self.current.time >= at.saturating_sub(EXPIRED)
    }
    pub fn tz(&self) -> TimeZone {
        TimeZone::get(&self.timezone).unwrap_or(TimeZone::UTC)
    }
    pub fn start(&self) -> usize {
        self.hourly
            .time
            .partition_point(|&t| t <= self.current.time)
    }
    fn valid(&self, p: &Place) -> bool {
        let c = &self.current;
        let h = &self.hourly;
        let d = &self.daily;
        let u = &self.current_units;
        let v = &self.hourly_units;
        let w = &self.daily_units;
        let (lat, lon) = p.coords();
        if !geovalid(self.latitude, self.longitude)
            || (self.latitude - lat).abs() > 0.75
            || ((self.longitude - lon + 180.).rem_euclid(360.) - 180.).abs() > 0.75
            || !validzone(&self.timezone)
        {
            return false;
        }
        if [
            u.time.as_str(),
            v.time.as_str(),
            w.time.as_str(),
            w.sunrise.as_str(),
            w.sunset.as_str(),
        ]
        .iter()
        .any(|&s| s != "unixtime")
            || [
                &u.temperature_2m,
                &u.apparent_temperature,
                &v.temperature_2m,
                &w.temperature_2m_min,
                &w.temperature_2m_max,
            ]
            .iter()
            .any(|s| s.as_str() != "°C")
            || u.wind_speed_10m != "km/h"
            || c.wind_direction_10m
                .is_some_and(|angle| angle > 360 || u.wind_direction_10m.as_deref() != Some("°"))
            || u.relative_humidity_2m != "%"
            || v.precipitation_probability != "%"
            || w.precipitation_probability_max != "%"
            || [&u.weather_code, &v.weather_code, &w.weather_code]
                .iter()
                .any(|s| s.as_str() != "wmo code")
        {
            return false;
        }
        if !timegood(c.time)
            || !temp_ok(c.temperature_2m)
            || !temp_ok(c.apparent_temperature)
            || !code_ok(c.weather_code)
            || c.is_day > 1
            || c.relative_humidity_2m > 100
            || !(0.0..=500.0).contains(&c.wind_speed_10m)
        {
            return false;
        }
        let n = h.time.len();
        if !(166..=170).contains(&n)
            || [
                h.weather_code.len(),
                h.temperature_2m.len(),
                h.precipitation_probability.len(),
                h.is_day.len(),
            ]
            .iter()
            .any(|k| *k != n)
            || [
                d.time.len(),
                d.weather_code.len(),
                d.temperature_2m_max.len(),
                d.temperature_2m_min.len(),
                d.precipitation_probability_max.len(),
                d.sunrise.len(),
                d.sunset.len(),
            ]
            .iter()
            .any(|k| *k != 7)
        {
            return false;
        }
        if h.time.iter().chain(&d.time).any(|&t| !timegood(t))
            || h.time.windows(2).any(|ts| ts[1] - ts[0] != 3600)
            || d.time
                .windows(2)
                .any(|ts| !(82800..=90000).contains(&(ts[1] - ts[0])))
            || h.time[0].abs_diff(d.time[0]) > 3600
            || !(d.time[0]..d.time[1]).contains(&c.time)
        {
            return false;
        }
        if h.weather_code
            .iter()
            .chain(&d.weather_code)
            .any(|&c| !code_ok(c))
            || h.is_day.iter().any(|&x| x > 1)
            || h.temperature_2m
                .iter()
                .chain(&d.temperature_2m_min)
                .chain(&d.temperature_2m_max)
                .any(|&x| !temp_ok(x))
            || h.precipitation_probability
                .iter()
                .chain(&d.precipitation_probability_max)
                .flatten()
                .any(|&n| n > 100)
        {
            return false;
        }
        (0..7).all(|i| {
            d.temperature_2m_min[i] <= d.temperature_2m_max[i]
                && [d.sunrise[i], d.sunset[i]]
                    .into_iter()
                    .flatten()
                    .all(|s| timegood(s) && s.abs_diff(d.time[i]) <= 97200)
        })
    }
}
#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct Snapshot {
    pub place: Place,
    pub at: i64,
    pub forecast: Forecast,
}
impl Snapshot {
    // An old model run can still have been downloaded seconds ago.
    pub fn just_received(&self, now: i64) -> bool {
        self.at.abs_diff(now) < 60
    }
    /// Same two clocks as age(): receipt and model run + 15 minutes.
    pub fn next_label(&self, now: i64) -> Option<i64> {
        if self.at > now.saturating_add(60) {
            return Some(self.at.saturating_sub(60));
        }
        let start = self.at.min(self.forecast.current.time.saturating_add(900));
        [FRESH, EXPIRED]
            .into_iter()
            .map(|delta| start.saturating_add(delta))
            .find(|&at| at > now)
    }
    pub fn age(&self, now: i64) -> i64 {
        if self.at > now.saturating_add(60) {
            i64::MAX
        } else {
            now.saturating_sub(self.at)
                .max(
                    now.saturating_sub(self.forecast.current.time)
                        .saturating_sub(900),
                )
                .max(0)
        }
    }
    pub fn valid(&self) -> bool {
        self.place.valid() && timegood(self.at) && self.forecast.valid_at(&self.place, self.at)
    }
}
#[derive(Serialize, Deserialize, Debug, Default)]
pub struct Saved {
    pub version: u8,
    pub current: Option<Place>,
    pub favorites: Vec<Place>,
    pub us: bool,
    pub reduced: bool,
    pub cache: Vec<Snapshot>,
}
impl Saved {
    pub fn check(&self) -> bool {
        let mut ids = HashSet::new();
        self.version == 1
            && self.current.as_ref().is_none_or(Place::valid)
            && self.favorites.len() <= MAX_STARS
            && self.favorites.iter().all(|p| p.valid() && ids.insert(p.id))
            && self.cache.len() <= MAX_STARS + 1
            && {
                let mut seen = HashSet::new();
                self.cache.iter().all(|s| {
                    s.valid()
                        && seen.insert(s.place.id)
                        && (self.current.as_ref() == Some(&s.place)
                            || self.favorites.contains(&s.place))
                })
            }
    }
    pub fn prune(&mut self) {
        self.cache.retain(|s| {
            Some(&s.place) == self.current.as_ref() || self.favorites.contains(&s.place)
        })
    }
    pub fn selected(&self) -> Option<&Snapshot> {
        self.cache
            .iter()
            .find(|s| Some(&s.place) == self.current.as_ref())
    }
}
