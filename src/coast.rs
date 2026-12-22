//! Keep a bounded set of stable SVG handles. The renderer owns raster scale and
//! cache; animation only updates offsets instead of rebuilding a full image.
use crate::app::Msg;
use enzui_core::{
    collect::SemanticsNode,
    semantics::{Role, Semantics},
};
use iced::{
    ContentFit, Element, Event, Length, Rectangle, Size,
    advanced::{
        Layout, Shell, Widget, layout, renderer,
        widget::{Operation, Tree, tree},
    },
    mouse,
    time::{Duration, Instant},
    window,
};
use iced_core::svg::{Handle, Renderer as _, Svg};
use std::cell::RefCell;

const W: f32 = 760.;
const H: f32 = 340.;
const STAGE: Rectangle = Rectangle {
    x: 0.,
    y: 0.,
    width: W,
    height: H,
};

struct Motion {
    x: f32,
    y: f32,
    period: f64,
    reverse: bool,
}
impl Motion {
    fn from(a: roxmltree::Node<'_, '_>) -> Option<Self> {
        if a.attribute("attributeName")? != "transform"
            || a.attribute("type")? != "translate"
            || a.attribute("repeatCount")? != "indefinite"
        {
            return None;
        }
        let period: f64 = a.attribute("dur")?.strip_suffix("s")?.parse().ok()?;
        let mut items = a.attribute("values")?.split(';');
        if !(1.0..=90.0).contains(&period) || items.next()? != "0 0" {
            return None;
        }
        let (x, y) = items.next()?.split_once(' ')?;
        let (x, y) = (x.parse::<f32>().ok()?, y.parse::<f32>().ok()?);
        if !x.is_finite()
            || !y.is_finite()
            || x.abs() > 128.
            || y.abs() > 128.
            || (x == 0. && y == 0.)
        {
            return None;
        }
        let reverse = match items.next() {
            None => false,
            Some("0 0") => true,
            _ => return None,
        };
        if items.next().is_some() {
            return None;
        }
        Some(Self {
            x,
            y,
            period,
            reverse,
        })
    }
    fn offset(&self, t: f64) -> (f32, f32) {
        let k = (t / self.period).fract();
        let u = if self.reverse {
            (1. - (k * std::f64::consts::TAU).cos()) / 2.
        } else {
            k
        } as f32;
        (self.x * u, self.y * u)
    }
}
struct Sprite {
    handle: Handle,
    source: Rectangle,
}
enum Layer {
    Still(Sprite),
    Drifting {
        sprite: Sprite,
        motion: Motion,
        clip: Option<Rectangle>,
    },
}
struct Layers {
    parts: Vec<Layer>,
}
fn paint_bounds(value: &str) -> Option<Rectangle> {
    let mut nums = value.split_ascii_whitespace().map(str::parse::<f32>);
    let x = nums.next()?.ok()?;
    let y = nums.next()?.ok()?;
    let width = nums.next()?.ok()?;
    let height = nums.next()?.ok()?;
    let bounds = Rectangle {
        x,
        y,
        width,
        height,
    };
    if nums.next().is_some()
        || ![x, y, width, height]
            .into_iter()
            .all(|v| v.is_finite() && v >= 0.)
        || x + width > W
        || y + height > H
        || width == 0.
        || height == 0.
    {
        return None;
    }
    Some(bounds)
}
impl Layers {
    fn compile(bytes: &'static [u8]) -> Option<Self> {
        let text = std::str::from_utf8(bytes).ok()?;
        let doc = roxmltree::Document::parse(text).ok()?;
        let root = doc.root_element();
        let defs = root.children().find(|n| n.has_tag_name("defs"))?;
        let defs_text = &text[defs.range()];
        let body = root
            .children()
            .find(|n| n.attribute("clip-path") == Some("url(#edge)"))?;
        let sprite = |s: &str, area: Rectangle| {
            let Rectangle {
                x,
                y,
                width,
                height,
            } = area;
            let source = format!(
                r#"<svg xmlns="http://www.w3.org/2000/svg" width="{width}" height="{height}" viewBox="{x} {y} {width} {height}">{defs_text}{s}</svg>"#
            );
            Sprite {
                handle: Handle::from_memory(source.into_bytes()),
                source: area,
            }
        };
        let shower = || {
            let r = defs
                .children()
                .find(|n| n.attribute("id") == Some("shower"))?
                .children()
                .find(|n| n.has_tag_name("rect"))?;
            let n = |key| {
                r.attribute(key)?
                    .parse::<f32>()
                    .ok()
                    .filter(|v| v.is_finite() && *v >= 0.)
            };
            let r = Rectangle {
                x: n("x")?,
                y: n("y")?,
                width: n("width")?,
                height: n("height")?,
            };
            STAGE.intersection(&r)
        };
        let flush = |still: &mut String, parts: &mut Vec<Layer>| {
            if !still.is_empty() {
                let body = format!(r##"<g clip-path="url(#edge)">{still}</g>"##);
                parts.push(Layer::Still(sprite(&body, STAGE)));
                still.clear();
            }
        };
        let mut still = String::new();
        let mut parts = Vec::new();
        for n in body.children().filter(|n| n.is_element()) {
            let mut animations = n
                .descendants()
                .filter(|n| n.has_tag_name("animateTransform"));
            let Some(first) = animations.next() else {
                still.push_str(&text[n.range()]);
                continue;
            };
            if animations.next().is_some() {
                return None;
            }
            flush(&mut still, &mut parts);
            let anchor = first.parent()?;
            let (clip, field) = if anchor == n {
                let field = n
                    .attribute("data-bounds")
                    .map_or(Some(STAGE), paint_bounds)?;
                (None, field)
            } else if n.attribute("clip-path") == Some("url(#shower)") && anchor.parent() == Some(n)
            {
                let clip = shower()?;
                (Some(clip), clip)
            } else {
                return None;
            };
            let motion = Motion::from(first)?;
            // Overscan only the animation range. A drop can arrive from beyond the
            // clip's top and right without a seam when the periodic layer wraps.
            let area = Rectangle {
                x: field.x - motion.x.max(0.).ceil() - 2.,
                y: field.y - motion.y.max(0.).ceil() - 2.,
                width: field.width + motion.x.abs().ceil() + 4.,
                height: field.height + motion.y.abs().ceil() + 4.,
            };
            let mut drawing = String::new();
            drawing.push_str(&text[anchor.range().start..first.range().start]);
            drawing.push_str(&text[first.range().end..anchor.range().end]);
            parts.push(Layer::Drifting {
                sprite: sprite(&drawing, area),
                motion,
                clip,
            });
        }
        flush(&mut still, &mut parts);
        (parts.len() <= 7 && parts.iter().any(|p| matches!(p, Layer::Drifting { .. })))
            .then_some(Self { parts })
    }

    fn draw(&self, r: &mut iced::Renderer, area: Rectangle, viewport: Rectangle, time: f64) {
        let sx = area.width / W;
        let sy = area.height / H;
        let project = |b: Rectangle, x: f32, y: f32| Rectangle {
            x: area.x + (b.x + x) * sx,
            y: area.y + (b.y + y) * sy,
            width: b.width * sx,
            height: b.height * sy,
        };
        for layer in &self.parts {
            let (sprite, x, y, clip) = match layer {
                Layer::Still(s) => (s, 0., 0., None),
                Layer::Drifting {
                    sprite,
                    motion,
                    clip,
                } => {
                    let (x, y) = motion.offset(time);
                    (sprite, x, y, *clip)
                }
            };
            let clip = match clip {
                None => viewport,
                Some(c) => {
                    if let Some(c) = viewport.intersection(&project(c, 0., 0.)) {
                        c
                    } else {
                        continue;
                    }
                }
            };
            r.draw_svg(
                Svg::new(sprite.handle.clone()),
                project(sprite.source, x, y),
                clip,
            );
        }
    }
}

fn drawable(h: &Handle) -> bool {
    match h.data() {
        iced_core::svg::Data::Bytes(b) => {
            resvg::usvg::Tree::from_data(b, &resvg::usvg::Options::default())
                .is_ok_and(|t| !t.root().children().is_empty())
        }
        _ => false,
    }
}
pub fn valid(b: &'static [u8]) -> bool {
    Layers::compile(b).is_some_and(|ls| {
        ls.parts.iter().all(|l| {
            drawable(match l {
                Layer::Still(x) => &x.handle,
                Layer::Drifting { sprite, .. } => &sprite.handle,
            })
        })
    }) && drawable(&Handle::from_memory(b))
}
pub fn view<'a>(
    source: &'static [u8],
    k: &str,
    w: f32,
    label: &str,
    playing: bool,
    reduced: bool,
) -> Element<'a, Msg> {
    let rate = match k {
        "rain" | "sleet" | "storm" | "hail" | "showers" | "snow" | "drizzle" => 24,
        _ => 12,
    };
    Element::new(Coast {
        source,
        label: label.into(),
        height: (w * H / W).max(1.),
        playing,
        reduced,
        rate,
    })
}
struct Coast {
    source: &'static [u8],
    label: String,
    height: f32,
    playing: bool,
    reduced: bool,
    rate: u64,
}
#[derive(Default)]
struct Frame {
    source: Option<&'static [u8]>,
    postcard: Option<Handle>,
    layers: Option<Layers>,
    from: Option<Instant>,
    elapsed: Duration,
    saved: Duration,
    shown: u64,
}
impl Frame {
    fn pause(&mut self) {
        self.from = None;
        self.saved = self.elapsed;
    }
    fn select(&mut self, src: &'static [u8]) {
        if self.source.is_none_or(|old| !std::ptr::eq(old, src)) {
            *self = Self {
                source: Some(src),
                postcard: Some(Handle::from_memory(src)),
                ..Default::default()
            };
        }
    }
    fn show(&mut self, clock: u64) {
        self.shown = clock;
        if clock != 0 && self.layers.is_none() {
            self.layers = self.source.and_then(Layers::compile);
        }
    }
    fn tick(&mut self, now: Instant, rate: u64) -> Instant {
        let from = *self.from.get_or_insert(now);
        self.elapsed = self
            .elapsed
            .max(self.saved + now.saturating_duration_since(from));
        let ns = self.elapsed.as_nanos();
        let tick = ((ns + 500_000) * u128::from(rate) / 1_000_000_000) as u64;
        self.show(tick);
        let next = (u128::from(tick) + 1) * 1_000_000_000 / u128::from(rate);
        now + Duration::from_nanos(next.saturating_sub(ns) as u64)
    }
}
impl Coast {
    fn area(&self, r: Rectangle) -> Rectangle {
        let size = ContentFit::Contain.fit(Size::new(W, H), r.size());
        Rectangle::new(
            iced::Point::new(
                r.center_x() - size.width / 2.,
                r.center_y() - size.height / 2.,
            ),
            size,
        )
    }
    fn static_art(&self) -> bool {
        self.reduced || iced_core::preferences::get().reduced_motion
    }
}
type State = RefCell<Frame>;
impl Widget<Msg, iced::Theme, iced::Renderer> for Coast {
    fn tag(&self) -> tree::Tag {
        tree::Tag::of::<State>()
    }
    fn state(&self) -> tree::State {
        tree::State::new(State::default())
    }
    fn size(&self) -> Size<Length> {
        Size::new(Length::Fill, Length::Fixed(self.height))
    }
    fn layout(&mut self, tree: &mut Tree, _: &iced::Renderer, limits: &layout::Limits) {
        tree.size = limits.resolve(Length::Fill, Length::Fixed(self.height), Size::new(W, H));
    }
    fn frame_interest(&self, _: &Tree) -> bool {
        self.playing && !self.static_art()
    }
    fn update(
        &mut self,
        tree: &mut Tree,
        event: &Event,
        layout: Layout,
        _: mouse::Cursor,
        _: &iced::Renderer,
        shell: &mut Shell<'_, Msg>,
        viewport: &Rectangle,
    ) {
        let Event::Window(window::Event::RedrawRequested(now)) = event else {
            return;
        };
        let frame = tree.state.downcast_mut::<State>().get_mut();
        let area = self.area(layout.bounds());
        if !area.intersects(viewport) {
            frame.pause();
            return;
        }
        frame.select(self.source);
        if !self.playing || self.static_art() {
            frame.pause();
            return;
        }
        shell.schedule_redraw_at(frame.tick(*now, self.rate));
    }
    fn draw(
        &self,
        tree: &Tree,
        r: &mut iced::Renderer,
        theme: &iced::Theme,
        _: &renderer::Style,
        layout: Layout,
        _: mouse::Cursor,
        viewport: &Rectangle,
    ) {
        let area = self.area(layout.bounds());
        let mut frame = tree.state.downcast_ref::<State>().borrow_mut();
        let Some(clip) = area.intersection(viewport) else {
            frame.pause();
            return;
        };
        frame.select(self.source);
        if self.static_art() || enzui_widgets::theme_lookup::reduced_motion(theme) {
            frame.pause();
            frame.saved = Duration::ZERO;
            frame.elapsed = Duration::ZERO;
            frame.show(0);
        } else if !self.playing {
            frame.pause();
        }
        if frame.shown != 0
            && let Some(layers) = &frame.layers
        {
            layers.draw(r, area, clip, frame.shown as f64 / self.rate as f64);
        } else if let Some(h) = &frame.postcard {
            r.draw_svg(Svg::new(h.clone()), area, clip)
        }
    }
    fn operate(
        &mut self,
        _: &mut Tree,
        layout: Layout,
        _: &Rectangle,
        _: &iced::Renderer,
        op: &mut dyn Operation,
    ) {
        let mut node = SemanticsNode::new(Semantics::new(Role::Image).label(self.label.clone()));
        op.custom(None, layout.bounds(), &mut node);
    }
}
