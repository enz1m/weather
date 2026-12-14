//! Small, bounded SVGs for values, not just for labels. Icons duplicate native text.
use crate::model::{Forecast, fmt};
use iced::{Element, widget::svg};
use std::cell::OnceCell;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Mark {
    Humidity(u8),
    Wind(WindMark),
    Light(Light),
    Thermal(Thermal),
    Precip(Precip),
    High,
    Low,
}
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct WindMark {
    speed: u8,
    bearing: u8,
}
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Light {
    Night,
    Dawn,
    Day,
    Dusk,
    NoEvent,
}
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Thermal {
    Cold,
    Mild,
    Hot,
}
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Precip {
    Unknown,
    Dry,
    Chance,
    Likely,
}

const DIR: [&str; 8] = ["N", "NE", "E", "SE", "S", "SW", "W", "NW"];
const INK: &str = "#334157";
const STROKE: &str =
    "stroke=\"#334157\" stroke-width=\"1.7\" stroke-linecap=\"round\" stroke-linejoin=\"round\"";
const DROP: &str = "M16 3C14 7 7 13 7 20a9 9 0 0 0 18 0c0-7-7-13-9-17Z";

impl Mark {
    pub fn humidity(h: u8) -> Self {
        Self::Humidity(match h {
            0..=29 => 0,
            30..=59 => 1,
            60..=79 => 2,
            _ => 3,
        })
    }

    pub fn wind(kmh: f32, bearing: Option<u16>) -> (Self, Option<&'static str>) {
        let speed = if kmh < 2. {
            0
        } else if kmh < 20. {
            1
        } else if kmh < 40. {
            2
        } else {
            3
        };
        let bearing = if speed == 0 {
            8
        } else {
            bearing
                .filter(|&d| d <= 360)
                .map_or(8, |d| ((d + 22) / 45 % 8) as u8)
        };
        (
            Self::Wind(WindMark { speed, bearing }),
            DIR.get(usize::from(bearing)).copied(),
        )
    }

    pub fn daylight(f: &Forecast) -> (Self, &'static str, String) {
        let t = f.current.time;
        let d = &f.daily;
        let rise = d.sunrise[0];
        let set = d.sunset[0];
        let event = [
            rise.map(|r| (r, "Sunrise")),
            set.map(|s| (s, "Sunset")),
            d.sunrise[1].map(|r| (r, "Sunrise")),
            d.sunset[1].map(|s| (s, "Sunset")),
        ]
        .into_iter()
        .flatten()
        .filter(|(at, _)| *at > t)
        .min_by_key(|(at, _)| *at);
        let stage = if rise.is_some_and(|at| t.abs_diff(at) <= 3600) {
            Light::Dawn
        } else if set.is_some_and(|at| t.abs_diff(at) <= 3600) {
            Light::Dusk
        } else if f.current.is_day == 1 {
            Light::Day
        } else {
            Light::Night
        };
        let (mark, label, value) = match event {
            Some((at, label)) => (stage, label, fmt(at, &f.tz(), "%H:%M")),
            None => (Light::NoEvent, "Daylight", "—".into()),
        };
        (Self::Light(mark), label, value)
    }

    pub fn thermal(celsius: f32) -> Self {
        Self::Thermal(if celsius < 4. {
            Thermal::Cold
        } else if celsius < 25. {
            Thermal::Mild
        } else {
            Thermal::Hot
        })
    }

    pub fn precip(p: Option<u8>) -> Self {
        Self::Precip(match p {
            None => Precip::Unknown,
            Some(0) => Precip::Dry,
            Some(1..=49) => Precip::Chance,
            Some(_) => Precip::Likely,
        })
    }

    fn index(self) -> usize {
        match self {
            Self::Humidity(h) => usize::from(h.min(3)),
            Self::Wind(w) => 4 + usize::from(w.speed) * 9 + usize::from(w.bearing),
            Self::Light(l) => 40 + l as usize,
            Self::Thermal(t) => 45 + t as usize,
            Self::Precip(p) => 48 + p as usize,
            Self::High => 52,
            Self::Low => 53,
        }
    }

    fn svg(self) -> String {
        let line = |d: &str| format!(r##"<path d="{d}" fill="none" {STROKE}/>"##);
        let outlined = |d: &str| {
            format!(
                r##"<path d="{d}" fill="none" stroke="#bde3ed" stroke-width="3.6" stroke-linecap="round" stroke-linejoin="round"/>{}"##,
                line(d)
            )
        };
        let body = match self {
            Self::Humidity(h) => {
                let y = [23, 19, 15, 10][usize::from(h.min(3))];
                format!(
                    r##"<defs><clipPath id="drop"><path d="{DROP}"/></clipPath></defs>
                    <path d="{DROP}" fill="#f3f8fd" {STROKE}/>
                    <path d="M5 {y}Q11 {} 16 {y}t11 0v50H5Z" fill="#91d0de" clip-path="url(#drop)"/>
                    <path d="{DROP}" fill="none" {STROKE}/>
                    <path d="M12 19q-2 2 0 4" fill="none" stroke="#fff" stroke-width="1.4" stroke-linecap="round"/>"##,
                    y - 4
                )
            }
            Self::Wind(w) => {
                let mut stream = match w.speed {
                    0 => outlined("M5 18h14m-8 5h8"),
                    1 => outlined(
                        "M4 13h12q4 0 4-4a2.5 2.5 0 1 0-5 0M4 18h13q4 0 4 4a2.5 2.5 0 1 1-5 0",
                    ),
                    2 => outlined(
                        "M4 9h11q3 0 3-3m-14 8h13q5 0 5-4m-18 9h12q5 0 5 5a2.5 2.5 0 1 1-5 0",
                    ),
                    _ => outlined(
                        "M3 8h12q3 0 3-3M3 12h16q4 0 4-4m-20 8h17m-17 4h15q5 0 5 5m-18 0h9",
                    ),
                };
                if w.bearing < 8 {
                    let rotation = u16::from(w.bearing) * 45;
                    stream.push_str(&format!(r##"<circle cx="23" cy="21" r="7" fill="#e1f4ef" {STROKE}/><path d="M23 15.8l3.6 8.6-3.6-1.6-3.6 1.6Z" fill="#418486" stroke="{INK}" stroke-width=".75" transform="rotate({rotation} 23 21)"/>"##));
                }
                stream
            }
            Self::Light(kind) => match kind {
                Light::Night => format!(
                    r##"<path d="M20 5a10 10 0 1 0 6 16A10 10 0 0 1 20 5Z" fill="#e2dbf4" {STROKE}/>{}"##,
                    outlined("M25 6v5m-2.5-2.5h5")
                ),
                Light::Day => format!(
                    r##"<circle cx="16" cy="15" r="6.8" fill="#ffd484" {STROKE}/>{}"##,
                    outlined("M16 3v3m0 18v4M3 15h4m18 0h4M7 6l3 3m12 12 3 3m0-18-3 3M7 24l3-3")
                ),
                Light::Dawn | Light::Dusk => {
                    let (fill, arrow) = if kind == Light::Dawn {
                        ("#ffd98c", "M23 10V4m-3 3 3-3 3 3")
                    } else {
                        ("#f6afbf", "M23 4v6m-3-3 3 3 3-3")
                    };
                    format!(
                        r##"<path d="M8 21a8 8 0 1 1 16 0Z" fill="{fill}" {STROKE}/>{}"##,
                        outlined(&format!("M4 21h24m-20 5h16M8 11 6 9m9 0V6{arrow}"))
                    )
                }
                Light::NoEvent => outlined("M5 22h22m-18 4h14m-11-11h8"),
            },
            Self::Thermal(t) => {
                let (color, y) = match t {
                    Thermal::Cold => ("#8ccde4", 17),
                    Thermal::Mild => ("#99d3b3", 12),
                    Thermal::Hot => ("#f0a08a", 7),
                };
                format!(
                    r##"<path d="M12 18V7a4 4 0 0 1 8 0v11a7 7 0 1 1-8 0Z" fill="#f5f7fb" {STROKE}/>
                <path d="M16 {y}V23" fill="none" stroke="{color}" stroke-width="3.5" stroke-linecap="round"/><circle cx="16" cy="23" r="3.8" fill="{color}"/>
                <path d="M23 10h4m-4 4h3" {STROKE}/>"##
                )
            }
            Self::Precip(p) => {
                let fill = match p {
                    Precip::Unknown | Precip::Dry => "#f1f5fa",
                    Precip::Chance => "#ccebf8",
                    Precip::Likely => "#79c7e4",
                };
                let inner = match p {
                    Precip::Unknown => line("M13 21h6"),
                    Precip::Dry => line("M13 21l2 2 4-4"),
                    Precip::Chance => line("M12 20q4-3 8 0"),
                    Precip::Likely => line("M12 18l7 0m-6 4h5"),
                };
                format!(r##"<path d="{DROP}" fill="{fill}" {STROKE}/>{inner}"##)
            }
            Self::High | Self::Low => {
                let (color, d) = if self == Self::High {
                    ("#ffc7a6", "M16 22V10m-5 5 5-5 5 5")
                } else {
                    ("#b2def2", "M16 10v12m-5-5 5 5 5-5")
                };
                format!(
                    r##"<circle cx="16" cy="16" r="11" fill="{color}" {STROKE}/>{}"##,
                    line(d)
                )
            }
        };
        format!(
            r##"<svg xmlns="http://www.w3.org/2000/svg" width="32" height="32" viewBox="0 0 32 32">{body}</svg>"##
        )
    }
}

pub struct Marks([OnceCell<svg::Handle>; 54]);
impl Marks {
    pub fn new() -> Self {
        Self(std::array::from_fn(|_| OnceCell::new()))
    }
    pub fn icon<'a>(&self, mark: Mark, size: f32) -> Element<'a, crate::app::Msg> {
        let h = self.0[mark.index()]
            .get_or_init(|| svg::Handle::from_memory(mark.svg().into_bytes()))
            .clone();
        svg(h).width(size).height(size).into()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeSet;

    #[test]
    fn metric_thresholds_are_distinct_and_all_handles_are_bounded() {
        let mut keys = BTreeSet::new();
        let mut check = |m: Mark| {
            assert!(keys.insert(m.index()));
            let tree =
                resvg::usvg::Tree::from_str(&m.svg(), &resvg::usvg::Options::default()).unwrap();
            assert!(!tree.root().children().is_empty());
        };
        for x in [0, 30, 60, 80] {
            check(Mark::humidity(x))
        }
        for name in [
            None,
            Some(0),
            Some(45),
            Some(90),
            Some(135),
            Some(180),
            Some(225),
            Some(270),
            Some(315),
        ] {
            if name.is_none() {
                check(Mark::wind(0., None).0)
            }
            for v in [10., 30., 70.] {
                check(Mark::wind(v, name).0)
            }
        }
        for l in [
            Light::Night,
            Light::Dawn,
            Light::Day,
            Light::Dusk,
            Light::NoEvent,
        ] {
            check(Mark::Light(l))
        }
        for t in [-8., 12., 32.] {
            check(Mark::thermal(t))
        }
        for n in [None, Some(0), Some(25), Some(84)] {
            check(Mark::precip(n))
        }
        check(Mark::High);
        check(Mark::Low);
        assert!(keys.iter().all(|&x| x < Marks::new().0.len()));
        assert_eq!(Mark::wind(20., Some(360)).1, Some("N"));
        assert_eq!(Mark::wind(0., Some(90)).1, None);
        assert_eq!(Mark::wind(40., None).1, None);
    }

    #[test]
    fn sun_stage_uses_forecast_time_and_never_invents_a_polar_event() {
        let mut f = crate::tests::report();
        f.daily.sunrise[0] = Some(f.current.time + 15 * 60);
        f.daily.sunset[0] = Some(f.current.time + 15 * 60 + 7 * 3600);
        f.current.is_day = 0;
        assert!(matches!(
            Mark::daylight(&f),
            (Mark::Light(Light::Dawn), "Sunrise", _)
        ));
        f.current.time += 2 * 3600;
        f.current.is_day = 1;
        assert!(matches!(
            Mark::daylight(&f),
            (Mark::Light(Light::Day), "Sunset", _)
        ));
        f.current.time += 5 * 3600;
        assert!(matches!(
            Mark::daylight(&f),
            (Mark::Light(Light::Dusk), "Sunset", _)
        ));
        f.daily.sunrise.fill(None);
        f.daily.sunset.fill(None);
        assert_eq!(
            Mark::daylight(&f),
            (Mark::Light(Light::NoEvent), "Daylight", "—".into())
        );
    }
}
