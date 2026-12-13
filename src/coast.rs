//! Cache Coast’s fixed layers and translate moving groups without keeping past frames.
use crate::app::Msg;
use enzui_core::{
    collect::SemanticsNode,
    semantics::{Role, Semantics},
};
use iced::{
    ContentFit, Element, Event, Length, Rectangle, Size,
    advanced::{
        Layout, Renderer as _, Shell, Widget,
        image::{Handle, Image, Renderer as _},
        layout, renderer,
        widget::{Operation, Tree, tree},
    },
    mouse,
    time::{Duration, Instant},
    window,
};
use resvg::{
    tiny_skia::{Mask, MaskType, Pixmap, Transform},
    usvg,
};
use std::cell::RefCell;
type Pixels = (u32, u32);
const W: f32 = 760.;
const H: f32 = 340.;
const EDGE: f32 = 1152.;
fn parse(text: &str) -> Option<usvg::Tree> {
    usvg::Tree::from_str(text, &usvg::Options::default()).ok()
}
fn scale((w, h): Pixels) -> Transform {
    Transform::from_scale(w as f32 / W, h as f32 / H)
}
fn render(tree: &usvg::Tree, px: Pixels) -> Option<Pixmap> {
    let mut img = Pixmap::new(px.0, px.1)?;
    resvg::render(tree, scale(px), &mut img.as_mut());
    Some(img)
}
fn image(img: Pixmap) -> Handle {
    let w = img.width();
    let h = img.height();
    let mut bytes = img.take();
    // tiny-skia is premultiplied; Iced takes straight RGBA.
    for p in bytes.as_chunks_mut::<4>().0 {
        let a = u32::from(p[3]);
        if a != 255 && a != 0 {
            for c in &mut p[..3] {
                *c = ((u32::from(*c) * 255 + a / 2) / a).min(255) as u8;
            }
        }
    }
    Handle::from_rgba(w, h, bytes)
}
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
        if !x.is_finite() || !y.is_finite() || (x == 0. && y == 0.) {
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
            1. - (k * 2. - 1.).abs()
        } else {
            k
        } as f32;
        (self.x * u, self.y * u)
    }
}
enum Layer {
    Still(Pixmap),
    Drifting {
        tree: Box<usvg::Tree>,
        motion: Motion,
        clip: Option<Mask>,
    },
}
struct Layers {
    px: Pixels,
    parts: Vec<Layer>,
    edge: Mask,
}
impl Layers {
    fn compile(bytes: &'static [u8], px: Pixels) -> Option<Self> {
        let text = std::str::from_utf8(bytes).ok()?;
        let doc = roxmltree::Document::parse(text).ok()?;
        let root = doc.root_element();
        let defs = root.children().find(|n| n.has_tag_name("defs"))?;
        let group = root
            .children()
            .find(|n| n.attribute("clip-path") == Some("url(#edge)"))?;
        let head = &text[..defs.range().end];
        let svg = |part: &str| parse(&format!("{head}{part}</svg>"));
        let mask = |id: &str| -> Option<Mask> {
            let node = defs.descendants().find(|n| n.attribute("id") == Some(id))?;
            let shape = node.children().find(|n| n.has_tag_name("rect"))?;
            let raster = render(&svg(&text[shape.range()])?, px)?;
            Some(Mask::from_pixmap(raster.as_ref(), MaskType::Alpha))
        };
        let mut parts = vec![];
        let mut still = String::new();
        let flush = |body: &mut String, parts: &mut Vec<Layer>| -> Option<()> {
            if !body.is_empty() {
                parts.push(Layer::Still(render(&svg(body)?, px)?));
                body.clear();
            }
            Some(())
        };
        for node in group.children().filter(|n| n.is_element()) {
            let mut motions = node
                .descendants()
                .filter(|n| n.has_tag_name("animateTransform"));
            let Some(m) = motions.next() else {
                still.push_str(&text[node.range()]);
                continue;
            };
            if motions.next().is_some() {
                return None;
            }
            flush(&mut still, &mut parts)?;
            let anchor = m.parent()?;
            let clip = if node == anchor {
                None
            } else if node.attribute("clip-path") == Some("url(#shower)")
                && anchor.parent() == Some(node)
            {
                Some(mask("shower")?)
            } else {
                return None;
            };
            let motion = Motion::from(m)?;
            let body = &text[anchor.range()];
            let tree = Box::new(svg(body)?);
            parts.push(Layer::Drifting { tree, motion, clip });
        }
        flush(&mut still, &mut parts)?;
        if parts.len() > 7 || !parts.iter().any(|p| matches!(p, Layer::Drifting { .. })) {
            return None;
        }
        Some(Self {
            px,
            parts,
            edge: mask("edge")?,
        })
    }
    fn sample(&self, time: f64) -> Option<Handle> {
        let (w, h) = self.px;
        let mut draw = Pixmap::new(w, h)?;
        for layer in &self.parts {
            match layer {
                Layer::Still(img) => draw.draw_pixmap(
                    0,
                    0,
                    img.as_ref(),
                    &Default::default(),
                    Transform::identity(),
                    None,
                ),
                Layer::Drifting { tree, motion, clip } => {
                    let (x, y) = motion.offset(time);
                    let tr = scale(self.px).pre_translate(x, y);
                    if let Some(mask) = clip {
                        // The shower falls behind the stationary opening.
                        let mut local = Pixmap::new(w, h)?;
                        resvg::render(tree, tr, &mut local.as_mut());
                        draw.draw_pixmap(
                            0,
                            0,
                            local.as_ref(),
                            &Default::default(),
                            Transform::identity(),
                            Some(mask),
                        );
                    } else {
                        resvg::render(tree, tr, &mut draw.as_mut());
                    }
                }
            }
        }
        draw.apply_mask(&self.edge);
        Some(image(draw))
    }
}
pub fn valid(b: &'static [u8]) -> bool {
    Layers::compile(b, (76, 34)).is_some_and(|l| l.sample(0.5).is_some())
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
        "rain" | "sleet" | "storm" | "hail" | "showers" => 30,
        "snow" | "drizzle" => 24,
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
    size: Pixels,
    layers: Option<Layers>,
    handle: Option<Handle>,
    from: Option<Instant>,
    elapsed: Duration,
    saved: Duration,
    shown: u64,
}
impl Frame {
    fn pause(&mut self) {
        self.from = None;
        self.saved = self.elapsed;
        self.layers = None;
    }
    fn select(&mut self, src: &'static [u8], px: Pixels) {
        if self.source.is_none_or(|old| !std::ptr::eq(old, src)) {
            *self = Self {
                source: Some(src),
                ..Self::default()
            };
        }
        if self.size != px {
            self.size = px;
            self.handle = None;
            self.layers = None;
        }
    }
    fn show(&mut self, clock: u64, rate: u64) {
        if self.shown == clock && self.handle.is_some() {
            return;
        }
        let Some(raw) = self.source else {
            return;
        };
        let frame = if clock == 0 {
            // Draw the original SVG without a layer cache at rest.
            std::str::from_utf8(raw)
                .ok()
                .and_then(parse)
                .and_then(|t| render(&t, self.size))
                .map(image)
        } else {
            if self.layers.is_none() {
                self.layers = Layers::compile(raw, self.size);
            }
            self.layers
                .as_ref()
                .and_then(|v| v.sample(clock as f64 / rate as f64))
        };
        if let Some(frame) = frame {
            self.handle = Some(frame);
            self.shown = clock;
        }
    }
    fn tick(&mut self, now: Instant, rate: u64) -> Instant {
        // Sample elapsed time instead of replaying missed frames.
        let from = *self.from.get_or_insert(now);
        // Out-of-order redraw events must never rewind a displayed scene.
        self.elapsed = self
            .elapsed
            .max(self.saved + now.saturating_duration_since(from));
        let ns = self.elapsed.as_nanos();
        let tick = ((ns + 500_000) * u128::from(rate) / 1_000_000_000) as u64;
        self.show(tick, rate);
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
    fn dimensions(&self, b: Rectangle, r: &iced::Renderer) -> Pixels {
        let f = r
            .scale()
            .map_or(1., renderer::Scale::total)
            .min(EDGE / b.width.max(1.));
        (
            (b.width * f).ceil().clamp(1., EDGE) as u32,
            (b.height * f).ceil().clamp(1., EDGE * H / W + 1.) as u32,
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
        renderer: &iced::Renderer,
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
        frame.select(self.source, self.dimensions(area, renderer));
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
        frame.select(self.source, self.dimensions(area, r));
        if self.static_art() || enzui_widgets::theme_lookup::reduced_motion(theme) {
            frame.pause();
            frame.saved = Duration::ZERO;
            frame.elapsed = Duration::ZERO;
            frame.show(0, self.rate);
        } else if !self.playing {
            frame.pause();
        }
        if frame.handle.is_none() {
            frame.show(0, self.rate);
        }
        if let Some(shown) = &frame.handle {
            r.draw_image(Image::new(shown.clone()), area, clip)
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

#[cfg(test)]
mod tests {
    use super::*;
    use iced_core::{renderer::Headless, shell};
    #[test]
    fn clipping_motion_and_desktop_opt_out() {
        let a = crate::art::Art::new();
        let view = Coast {
            source: a.scene("rain", true),
            label: "Rain".into(),
            height: 170.,
            playing: true,
            reduced: false,
            rate: 30,
        };
        let mut element: Element<'_, Msg> = Element::new(view);
        let mut tree = Tree::new(element.as_widget());
        let mut r = iced::futures::executor::block_on(iced::Renderer::new(
            Default::default(),
            Some("tiny-skia"),
        ))
        .unwrap();
        let size = Size::new(380., 170.);
        let area = Rectangle::with_size(size);
        let outside = Rectangle::new(iced::Point::new(0., 224.), size);
        let mut run = |at: Instant, viewport: Rectangle| {
            let mut bus = shell::Bus::new();
            let mut channel = Shell::new(&window::Headless, shell::Waker::noop(), &mut bus);
            element.as_widget_mut().update(
                &mut tree,
                &Event::Window(window::Event::RedrawRequested(at)),
                Layout::new(size),
                mouse::Cursor::Unavailable,
                &r,
                &mut channel,
                &viewport,
            );
            element.as_widget().draw(
                &tree,
                &mut r,
                &iced::Theme::Light,
                &renderer::Style::default(),
                Layout::new(size),
                mouse::Cursor::Unavailable,
                &viewport,
            );
            let f = tree.state.downcast_ref::<State>().borrow();
            (channel.redraw_request(), f.shown, f.layers.is_some())
        };
        let t = Instant::now();
        let later = |ms| t + Duration::from_millis(ms);
        assert_eq!(run(t, outside), (window::RedrawRequest::Wait, 0, false));
        assert!(matches!(
            run(later(50), area),
            (window::RedrawRequest::At(_), 0, false)
        ));
        let next = run(later(1050), area);
        assert_eq!((next.1, next.2), (30, true));
        assert_eq!(
            run(later(1100), outside),
            (window::RedrawRequest::Wait, 30, false)
        );
        assert_eq!(run(later(9050), area).1, 30);
        let mut p = iced_core::preferences::get();
        p.reduced_motion = true;
        iced_core::preferences::scoped(p, || {
            assert_eq!(
                run(later(9300), area),
                (window::RedrawRequest::Wait, 0, false)
            )
        });
    }
    #[test]
    fn stationary_cache_stays_bounded_on_long_replay_and_resize() {
        let art = crate::art::Art::new();
        let mut f = Frame::default();
        f.select(art.scene("snow", true), (380, 170));
        for i in 1..241 {
            f.show(i, 24);
            assert_eq!(f.shown, i);
            let cache = f.layers.as_ref().unwrap();
            let count = cache
                .parts
                .iter()
                .filter(|l| matches!(l, Layer::Still(_)))
                .count();
            assert!(count <= 4);
            assert_eq!(cache.px, (380, 170));
        }
        f.select(art.scene("snow", true), (512, 230));
        assert!(f.layers.is_none() && f.handle.is_none());
        f.show(241, 24);
        assert_eq!(f.layers.as_ref().unwrap().px, (512, 230));
        f.select(art.scene("snow", false), (512, 230));
        assert!(f.layers.is_none() && f.handle.is_none() && f.shown == 0);
    }
}
