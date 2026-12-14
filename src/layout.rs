//! One set of geometry rules for the forecast slots and the paging model.
use iced::Size;

pub(crate) fn gutter() -> f32 {
    enzui_theme::text_defaults::scrollbar()
        .normalized()
        .hit_width
        .max(14.)
}
pub(crate) const SPLIT_GAP: f32 = 18.;
const MAX_WIDTH: f32 = 1200.;
const MAX_PAGE: f32 = 580.;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Mode {
    Tabs,
    Stack,
    Split,
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct ForecastLayout {
    pub mode: Mode,
    pub total: f32,
    pub current: f32,
    pub daily: f32,
    pub hour_glyph: f32,
    pub daily_row: f32,
    pub hour_room: f32,
}

impl ForecastLayout {
    pub fn new(size: Size) -> Self {
        let w = size.width;
        let h = size.height;
        let total = (w - 2. * gutter()).clamp(1., MAX_WIDTH);
        let mode = if w >= 770. {
            Mode::Split
        } else if h >= 700. {
            Mode::Stack
        } else {
            Mode::Tabs
        };
        let total = if mode == Mode::Split {
            total
        } else {
            total.min(if mode == Mode::Stack { 720. } else { 650. })
        };
        let (current, daily) = if mode == Mode::Split {
            let pair = total - SPLIT_GAP;
            let current = pair * 0.58;
            (current, pair - current)
        } else {
            (total, total)
        };

        // Current conditions and hours keep real intrinsic heights. Once a full week
        // is on screen, give the daily rows the remaining useful height.
        let roomy = (h - 386. - current * 340. / 760.).clamp(0., 155.);
        let hour_room = if mode == Mode::Split { roomy } else { 0. };
        let hour_glyph = match mode {
            Mode::Tabs => (30. + (h - 440.) / 17.).clamp(30., 38.),
            Mode::Stack => (30. + (h - 500.) / 23.).clamp(30., 46.),
            Mode::Split => 36. + hour_room / 5.2,
        };
        let daily_space = match mode {
            Mode::Tabs => h - 245.,
            Mode::Stack => h - 385. - current * 340. / 760. - hour_glyph,
            Mode::Split => h - 152.,
        };
        let daily_row = (daily_space / 7.).clamp(28., if mode == Mode::Split { 100. } else { 78. });
        Self {
            mode,
            total,
            current,
            daily,
            hour_glyph,
            daily_row,
            hour_room,
        }
    }

    pub fn page_width(window: Size) -> f32 {
        (window.width - gutter() * 2.).clamp(1., MAX_PAGE)
    }

    pub fn hour_count(self) -> usize {
        if self.current < 343. {
            5
        } else if self.current < 455. {
            6
        } else if self.current < 596. {
            8
        } else {
            10
        }
    }
}
