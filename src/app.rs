use crate::{
    art::Art,
    model::*,
    provider::{Budget, Error, Job, Reply, Request},
    storage::Store,
};
use enzui_core::theme_file::integration::{ThemeEvent, ThemeIntegration};
use enzui_widgets::{single_instance::SingleInstance, title_bar_gesture::WindowCommand};
use iced::{
    Size, Subscription, Task,
    keyboard::{Key, key::Named},
};
use std::path::PathBuf;
pub const SIZE: Size = Size::new(412., 565.);
pub const MIN: Size = Size::new(320., 400.);
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Page {
    Home,
    Places,
    Info,
}
#[derive(Debug, Clone, Copy)]
pub enum Credit {
    Api,
    Locations,
    Licence,
    Terms,
}
impl Credit {
    pub fn url(self) -> &'static str {
        match self {
            Self::Api => "https://open-meteo.com/",
            Self::Locations => "https://www.geonames.org/",
            Self::Licence => "https://creativecommons.org/licenses/by/4.0/",
            Self::Terms => "https://open-meteo.com/en/terms",
        }
    }
}
#[derive(Clone, Debug)]
pub enum Msg {
    AppAbout(enzui_widgets::about_dialog::AboutAction),
    Age,
    Center(u64, Box<enzui_agent::center::ConnectorEvent>),
    CenterDeadline(u64),
    Share(bool),
    Received(u64, Result<Reply, Error>),
    Resize(Size),
    Focused(bool),
    Window(WindowCommand),
    Close,
    Activate,
    Theme(Box<ThemeEvent>),
    Menu,
    HideMenu,
    Units,
    Reduce,
    Info,
    Back,
    Places,
    Query(String),
    Submit,
    Select(Place),
    Refresh,
    Cancel,
    Star,
    Remove(u64),
    Confirm(bool),
    Forget,
    Tab(usize),
    Move(bool),
    Key(Key, bool),
    Link(Credit),
    Network(bool),
}
pub struct Weather {
    pub themes: ThemeIntegration,
    pub window: Size,
    pub saved: Saved,
    pub(crate) local: crate::center::Local,
    pub about_open: bool,
    pub menu: bool,
    pub confirm: bool,
    pub page: Page,
    info_from: Page,
    pub tab: usize,
    pub hour: usize,
    pub query: String,
    pub results: Option<Vec<Place>>,
    pub art: Art,
    pub focused: bool,
    pub now: i64,
    pub offline: bool,
    pub note: Option<String>,
    pub store_warning: bool,
    pub job: Option<Job>,
    online: Option<bool>,
    forced_reduce: bool,
    pub(crate) desktop: SingleInstance,
    store: Option<Store>,
    serial: u64,
    budget: Budget,
    #[cfg(test)]
    pub live: bool,
}
fn focus(id: &'static str) -> Task<Msg> {
    iced::advanced::widget::operate(enzui_core::focus::focus_and_reveal_id(
        iced::advanced::widget::Id::new(id),
    ))
}
impl Weather {
    pub fn new(
        desktop: SingleInstance,
        dark: Option<bool>,
        reduced: bool,
        offline: bool,
    ) -> (Self, Task<Msg>) {
        let path = dirs::state_dir()
            .or_else(dirs::data_local_dir)
            .map(|x| x.join("enzim-weather/state.json"));
        Self::init(desktop, dark, reduced, offline, now(), path)
    }
    pub fn init(
        desktop: SingleInstance,
        dark: Option<bool>,
        reduced: bool,
        offline: bool,
        t: i64,
        path: Option<PathBuf>,
    ) -> (Self, Task<Msg>) {
        let (mut themes, task) = ThemeIntegration::boot();
        if let Some(d) = dark {
            themes.set_mode_override(Some(if d {
                enzui_theme::EnzThemeMode::Dark
            } else {
                enzui_theme::EnzThemeMode::Light
            }));
        }
        let (store, saved) = match path.and_then(|p| Store::open(p).ok()) {
            Some((s, d)) => (Some(s), d),
            None => (None, None),
        };
        let saved = saved.unwrap_or(Saved {
            version: 1,
            ..Saved::default()
        });
        let first = saved.current.is_none();
        let page = if first { Page::Places } else { Page::Home };
        let initial = if first && !offline {
            focus("query")
        } else {
            Task::none()
        };
        let mut app = Self {
            themes,
            window: SIZE,
            saved,
            local: Default::default(),
            about_open: false,
            menu: false,
            confirm: false,
            page,
            info_from: Page::Places,
            tab: 0,
            hour: 0,
            query: String::new(),
            results: None,
            art: Art::new(),
            focused: true,
            now: t,
            offline,
            note: None,
            store_warning: store.is_none(),
            job: None,
            online: None,
            forced_reduce: reduced,
            desktop,
            store,
            serial: 0,
            budget: Budget::default(),
            #[cfg(test)]
            live: false,
        };
        app.refresh_stale(t);
        (
            app,
            Task::batch([task.map(|e| Msg::Theme(Box::new(e))), initial]),
        )
    }
    /// Fetches the saved place's forecast when no fresh one is cached: at
    /// startup and when the network comes back.
    fn refresh_stale(&mut self, t: i64) {
        if self.page != Page::Home || self.offline || self.job.is_some() {
            return;
        }
        let Some(p) = self.saved.current.clone() else {
            return;
        };
        if !self
            .saved
            .selected()
            .is_some_and(|s| s.age(t) < FRESH || s.just_received(t))
        {
            self.start(Request::Weather(p))
        }
    }
    pub fn theme(&self) -> iced::Theme {
        self.themes.iced_theme()
    }
    pub fn reduce(&self) -> bool {
        self.forced_reduce || self.saved.reduced || self.themes.theme().motion.reduced_motion
    }
    pub fn animate(&self) -> bool {
        // Focus gates scenery, never freshness or network completion.
        self.focused
            && !self.reduce()
            && self.window.width > 0.
            && self.window.height > 0.
            && self.job.is_none()
            && !self.menu
            && self.page != Page::Info
    }
    pub fn subscription(&self) -> Subscription<Msg> {
        let next = if self.page == Page::Home && self.window.width > 0. && self.window.height > 0. {
            self.saved.selected().and_then(|s| s.next_label(self.now))
        } else {
            None
        };
        Subscription::batch([
            self.themes.subscription().map(|e| Msg::Theme(Box::new(e))),
            self.desktop.subscription(|_| Msg::Activate),
            iced::event::listen_with(events),
            self.local.subscriptions(),
            enzui_core::system_status::network_subscription().map(|n| Msg::Network(n.available)),
            next.map_or_else(Subscription::none, crate::deadline::at),
            self.job
                .as_ref()
                .map_or_else(Subscription::none, Job::completion),
        ])
    }
    fn save(&mut self) {
        if let Some(store) = &self.store {
            self.store_warning = store.write(&self.saved).is_err()
        }
    }
    pub fn favorite(&self, id: u64) -> bool {
        self.saved.favorites.iter().any(|p| p.id == id)
    }
    pub fn count(&self) -> usize {
        crate::layout::ForecastLayout::new(self.window).hour_count()
    }
    pub fn can_go_back(&self) -> bool {
        self.page == Page::Info || (self.page == Page::Places && self.saved.current.is_some())
    }
    fn stop(&mut self) {
        self.job = None;
        self.note = None
    }
    fn open(&mut self, page: Page) {
        self.stop();
        self.confirm = false;
        self.page = page;
        self.query.clear();
        self.results = None;
    }
    fn start(&mut self, request: Request) {
        if self.job.as_ref().is_some_and(|j| j.request == request) {
            return;
        }
        self.stop();
        if self.offline {
            self.note = Some(crate::i18n::tr(Error::Offline.message()));
            return;
        }
        if !self.budget.allow(self.now) {
            self.note = Some(crate::i18n::tr(Error::Traffic.message()));
            return;
        }
        self.serial = self.serial.wrapping_add(1);
        #[cfg(test)]
        let live = self.live;
        #[cfg(not(test))]
        let live = true;
        match Job::start(self.serial, request, live) {
            Ok(job) => self.job = Some(job),
            Err(e) => self.note = Some(crate::i18n::tr(e.message())),
        }
    }
    pub fn accept(&mut self, tag: u64, result: Result<Reply, Error>) {
        if !self.job.as_ref().is_some_and(|j| j.tag == tag) {
            return;
        }
        let Some(job) = self.job.take() else { return };
        self.note = None;
        match (&job.request, result) {
            (Request::Find(q), Ok(Reply::Places(list)))
                if self.page == Page::Places && q.trim() == self.query.trim() =>
            {
                self.results = Some(list)
            }
            (Request::Weather(p), Ok(Reply::Report(f)))
                if Some(p) == self.saved.current.as_ref() && self.page == Page::Home =>
            {
                let s = Snapshot {
                    place: p.clone(),
                    forecast: *f,
                    at: self.now,
                };
                if !s.valid() {
                    self.note = Some(crate::i18n::tr(Error::Format.message()));
                    return;
                }
                self.saved.cache.retain(|old| s.place.id != old.place.id);
                self.saved.cache.push(s);
                self.hour = 0;
                self.save()
            }
            (_, Err(e)) => {
                if e == Error::Traffic {
                    self.budget.slow(self.now)
                }
                self.note = Some(crate::i18n::tr(e.message()))
            }
            _ => {}
        }
    }
    pub fn update(&mut self, msg: Msg) -> Task<Msg> {
        self.dispatch(msg, now())
    }
    pub fn dispatch(&mut self, msg: Msg, t: i64) -> Task<Msg> {
        // Local reads must not dismiss a menu, move a page or start a refresh.
        match msg {
            Msg::Center(id, event) => {
                self.local.receive(id, *event, &self.saved, t);
                return Task::none();
            }
            Msg::CenterDeadline(id) => {
                self.local.deadline(id);
                return Task::none();
            }
            Msg::Share(allow) => {
                if self.page == Page::Info && (!allow || !self.confirm) {
                    if allow {
                        self.local.enable()
                    } else {
                        self.local.stop()
                    }
                }
                return Task::none();
            }
            _ => {}
        }
        self.now = t;
        let mut task = Task::none();
        if !matches!(
            msg,
            Msg::Age
                | Msg::Received(..)
                | Msg::Theme(_)
                | Msg::Key(..)
                | Msg::Focused(_)
                | Msg::Resize(_)
                | Msg::Menu
                | Msg::Network(_)
        ) {
            self.menu = false
        }
        match msg {
            Msg::Age => {}
            Msg::Network(up) => {
                let back = up && self.online == Some(false);
                self.online = Some(up);
                if back {
                    self.refresh_stale(t)
                }
            }
            Msg::Received(tag, value) => self.accept(tag, value),
            Msg::Resize(s) => {
                let last = self.hour + self.count() == 24;
                self.window = s;
                let n = self.count();
                self.hour = if last { 24 - n } else { self.hour.min(24 - n) };
            }
            Msg::Focused(f) => {
                self.focused = f;
                if !f {
                    self.menu = false
                }
            }
            Msg::Theme(e) => task = self.themes.update(*e).map(|e| Msg::Theme(Box::new(e))),
            Msg::Window(WindowCommand::Close) | Msg::Close => {
                self.local.stop();
                self.stop();
                task = iced::exit()
            }
            Msg::Activate => task = self.desktop.drain(None).1,
            Msg::Window(c) => {
                task = iced::window::latest()
                    .then(move |id| id.map_or_else(Task::none, |id| c.into_task(id)))
            }
            Msg::AppAbout(event) => {
                self.menu = false;
                return event.update(&mut self.about_open);
            }
            Msg::Menu => self.menu = !self.menu,
            Msg::HideMenu => {}
            Msg::Units => {
                self.saved.us = !self.saved.us;
                self.save()
            }
            Msg::Reduce => {
                self.saved.reduced = !self.saved.reduced;
                self.save()
            }
            Msg::Info if self.page != Page::Info => {
                self.info_from = self.page;
                self.open(Page::Info);
                self.local.inspect();
                task = focus("back")
            }
            Msg::Back if self.can_go_back() => {
                let from = self.page;
                let to = match from {
                    Page::Info => self.info_from,
                    Page::Places => Page::Home,
                    Page::Home => unreachable!(),
                };
                self.open(to);
                task = focus(match (from, to, self.offline) {
                    (Page::Places, Page::Home, _) => "open-places",
                    (_, Page::Places, false) => "query",
                    _ => "weather-overflow",
                })
            }
            Msg::Places => {
                if self.page != Page::Places {
                    self.open(Page::Places);
                }
                task = focus(if self.offline {
                    "weather-overflow"
                } else {
                    "query"
                })
            }
            Msg::Query(s) if self.page == Page::Places => {
                self.stop();
                self.results = None;
                self.query = s.chars().take(96).collect()
            }
            Msg::Submit if self.page == Page::Places => {
                if query_ok(&self.query) {
                    self.results = None;
                    self.start(Request::Find(self.query.trim().to_string()))
                } else {
                    self.note = Some(crate::i18n::tr("Enter a city name using 2–64 characters."))
                }
            }
            Msg::Select(p)
                if self.page == Page::Places
                    && p.valid()
                    && (self.saved.favorites.contains(&p)
                        || self.results.as_ref().is_some_and(|r| r.contains(&p))) =>
            {
                self.open(Page::Home);
                self.tab = 0;
                self.hour = 0;
                if self.saved.current.as_ref() != Some(&p) {
                    self.local.stop()
                }
                self.saved.current = Some(p.clone());
                self.saved
                    .favorites
                    .iter_mut()
                    .filter(|c| c.id == p.id)
                    .for_each(|c| *c = p.clone());
                self.saved.prune();
                self.save();
                if !self.offline
                    && !self
                        .saved
                        .selected()
                        .is_some_and(|s| s.age(t) < FRESH || s.just_received(t))
                {
                    self.start(Request::Weather(p))
                }
                task = focus("star")
            }
            Msg::Refresh if self.page == Page::Home => {
                if let Some(p) = &self.saved.current
                    && !self.saved.selected().is_some_and(|s| s.just_received(t))
                {
                    self.start(Request::Weather(p.clone()))
                }
            }
            Msg::Cancel => self.stop(),
            Msg::Star => {
                if let Some(p) = self.saved.current.clone() {
                    if self.favorite(p.id) {
                        return self.dispatch(Msg::Remove(p.id), t);
                    }
                    if self.saved.favorites.len() < MAX_STARS {
                        self.saved.favorites.push(p);
                        self.note = None;
                        self.save()
                    } else {
                        self.note = Some(crate::i18n::tr(
                            "Eight saved places. Remove one to save another.",
                        ))
                    }
                }
            }
            Msg::Remove(id) => {
                self.saved.favorites.retain(|p| p.id != id);
                self.saved.prune();
                self.note = None;
                self.save()
            }
            Msg::Confirm(v) if self.page == Page::Info => {
                self.confirm = v;
                task = focus(if v { "keep" } else { "clear" })
            }
            Msg::Forget if self.page == Page::Info && self.confirm => {
                self.open(Page::Places);
                self.local.stop();
                self.saved.favorites.clear();
                self.saved.cache.clear();
                self.saved.current = None;
                self.save();
                task = focus("query")
            }
            Msg::Tab(i) if i < 2 => self.tab = i,
            Msg::Move(next) => {
                let n = self.count();
                // The last five-column page overlaps one hour. Back returns to a page boundary.
                self.hour = if next {
                    ((self.hour / n + 1) * n).min(24 - n)
                } else {
                    self.hour.saturating_sub(1) / n * n
                }
            }
            Msg::Key(..) if self.about_open => return Task::none(),
            Msg::Key(key, ctrl) => {
                let action = match key {
                    Key::Named(Named::Escape) if self.menu => Msg::HideMenu,
                    Key::Named(Named::Escape) if self.confirm => Msg::Confirm(false),
                    Key::Named(Named::Escape) if self.job.is_some() => Msg::Cancel,
                    Key::Named(Named::Escape) => Msg::Back,
                    Key::Character(k) if ctrl => match k.to_lowercase().as_str() {
                        "q" => Msg::Close,
                        "f" => Msg::Places,
                        "r" => Msg::Refresh,
                        "u" => Msg::Units,
                        _ => return task,
                    },
                    _ => return task,
                };
                return self.dispatch(action, t);
            }
            Msg::Link(c) if !self.offline => {
                let _ = std::thread::Builder::new()
                    .name("weather-credit".into())
                    .spawn(move || {
                        let _ = std::process::Command::new("/usr/bin/xdg-open")
                            .arg(c.url())
                            .status();
                    });
            }
            _ => {}
        }
        task
    }
}
fn events(event: iced::Event, status: iced::event::Status, _: iced::window::Id) -> Option<Msg> {
    match event {
        iced::Event::Window(iced::window::Event::Resized(s)) => Some(Msg::Resize(s)),
        iced::Event::Window(iced::window::Event::Focused) => Some(Msg::Focused(true)),
        iced::Event::Window(iced::window::Event::Unfocused) => Some(Msg::Focused(false)),
        iced::Event::Window(iced::window::Event::CloseRequested) => Some(Msg::Close),
        iced::Event::Keyboard(iced::keyboard::Event::KeyPressed {
            key,
            modifiers,
            repeat: false,
            ..
        }) if !modifiers.alt()
            && !modifiers.logo()
            && (status == iced::event::Status::Ignored || modifiers.control()) =>
        {
            Some(Msg::Key(key, modifiers.control()))
        }
        _ => None,
    }
}
