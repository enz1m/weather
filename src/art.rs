//! Only bundled art is parsed. All SVG references resolve inside their own files.
use iced::widget::svg::Handle;
pub const POSTCARD_FONTS: [&[u8]; 2] = [
    include_bytes!("../assets/fonts/Fredoka-500.ttf"),
    include_bytes!("../assets/fonts/Fredoka-600.ttf"),
];
type Pair = [&'static [u8]; 2];
const IMAGES: [(&str, Pair, Pair); 11] = [
    (
        "clear",
        [
            include_bytes!("../assets/scenes/clear-night.svg"),
            include_bytes!("../assets/scenes/clear-day.svg"),
        ],
        [
            include_bytes!("../assets/glyphs/clear-night.svg"),
            include_bytes!("../assets/glyphs/clear-day.svg"),
        ],
    ),
    (
        "fair",
        [
            include_bytes!("../assets/scenes/fair-night.svg"),
            include_bytes!("../assets/scenes/fair-day.svg"),
        ],
        [
            include_bytes!("../assets/glyphs/fair-night.svg"),
            include_bytes!("../assets/glyphs/fair-day.svg"),
        ],
    ),
    (
        "cloud",
        [
            include_bytes!("../assets/scenes/cloud-night.svg"),
            include_bytes!("../assets/scenes/cloud-day.svg"),
        ],
        [
            include_bytes!("../assets/glyphs/cloud-night.svg"),
            include_bytes!("../assets/glyphs/cloud-day.svg"),
        ],
    ),
    (
        "fog",
        [
            include_bytes!("../assets/scenes/fog-night.svg"),
            include_bytes!("../assets/scenes/fog-day.svg"),
        ],
        [
            include_bytes!("../assets/glyphs/fog-night.svg"),
            include_bytes!("../assets/glyphs/fog-day.svg"),
        ],
    ),
    (
        "drizzle",
        [
            include_bytes!("../assets/scenes/drizzle-night.svg"),
            include_bytes!("../assets/scenes/drizzle-day.svg"),
        ],
        [
            include_bytes!("../assets/glyphs/drizzle-night.svg"),
            include_bytes!("../assets/glyphs/drizzle-day.svg"),
        ],
    ),
    (
        "rain",
        [
            include_bytes!("../assets/scenes/rain-night.svg"),
            include_bytes!("../assets/scenes/rain-day.svg"),
        ],
        [
            include_bytes!("../assets/glyphs/rain-night.svg"),
            include_bytes!("../assets/glyphs/rain-day.svg"),
        ],
    ),
    (
        "showers",
        [
            include_bytes!("../assets/scenes/showers-night.svg"),
            include_bytes!("../assets/scenes/showers-day.svg"),
        ],
        [
            include_bytes!("../assets/glyphs/showers-night.svg"),
            include_bytes!("../assets/glyphs/showers-day.svg"),
        ],
    ),
    (
        "sleet",
        [
            include_bytes!("../assets/scenes/sleet-night.svg"),
            include_bytes!("../assets/scenes/sleet-day.svg"),
        ],
        [
            include_bytes!("../assets/glyphs/sleet-night.svg"),
            include_bytes!("../assets/glyphs/sleet-day.svg"),
        ],
    ),
    (
        "snow",
        [
            include_bytes!("../assets/scenes/snow-night.svg"),
            include_bytes!("../assets/scenes/snow-day.svg"),
        ],
        [
            include_bytes!("../assets/glyphs/snow-night.svg"),
            include_bytes!("../assets/glyphs/snow-day.svg"),
        ],
    ),
    (
        "storm",
        [
            include_bytes!("../assets/scenes/storm-night.svg"),
            include_bytes!("../assets/scenes/storm-day.svg"),
        ],
        [
            include_bytes!("../assets/glyphs/storm-night.svg"),
            include_bytes!("../assets/glyphs/storm-day.svg"),
        ],
    ),
    (
        "hail",
        [
            include_bytes!("../assets/scenes/hail-night.svg"),
            include_bytes!("../assets/scenes/hail-day.svg"),
        ],
        [
            include_bytes!("../assets/glyphs/hail-night.svg"),
            include_bytes!("../assets/glyphs/hail-day.svg"),
        ],
    ),
];
pub struct Art {
    glyphs: [[std::cell::OnceCell<Handle>; 2]; 11],
    pub marks: crate::metrics::Marks,
    star_filled: std::cell::OnceCell<Handle>,
}
impl Art {
    pub fn new() -> Self {
        Self {
            glyphs: Default::default(),
            marks: crate::metrics::Marks::new(),
            star_filled: std::cell::OnceCell::new(),
        }
    }
    pub fn star_filled(&self) -> Handle {
        self.star_filled
            .get_or_init(|| {
                Handle::from_memory(include_bytes!("../assets/star-filled.svg").as_slice())
            })
            .clone()
    }
    pub fn all_animated() -> bool {
        IMAGES
            .iter()
            .all(|(_, pair, _)| pair.iter().all(|b| crate::coast::valid(b)))
    }
    fn idx(k: &str) -> usize {
        IMAGES.iter().position(|(key, _, _)| *key == k).unwrap_or(2)
    }
    pub fn scene(&self, k: &str, day: bool) -> &'static [u8] {
        IMAGES[Self::idx(k)].1[day as usize]
    }
    pub fn glyph(&self, k: &str, day: bool) -> Handle {
        let i = Self::idx(k);
        let j = day as usize;
        self.glyphs[i][j]
            .get_or_init(|| Handle::from_memory(IMAGES[i].2[j]))
            .clone()
    }
}
