//! Local, read-only MCP Center integration. Never starts a provider job.
use crate::{
    APP_ID,
    app::Msg,
    model::{EXPIRED, FRESH, Saved, condition, fmt},
};
use enzui_agent::center::background::{
    BackgroundApp, BackgroundExit, DEFAULT_IDLE_EXIT, Disposition, run as run_background_loop,
};
use enzui_agent::center::task_host::{TaskHost, TaskHostError};
use enzui_agent::center::{
    AppFunction, AppFunctionRegistry, AppMetadata, CenterHost, CenterProvision, CenterStatus,
    CenterTurn, ConnectorEvent, ConsentScope, FunctionRisk, FunctionSpec,
    object_schema as object,
};
use iced::{Subscription, Task};
use serde::Deserialize;
use serde_json::{Value, json};
use std::{
    os::unix::fs::{FileTypeExt, MetadataExt},
    path::Path,
    sync::Arc,
    time::{Instant, SystemTime},
};

fn private_socket(path: &Path) -> bool {
    let uid = rustix::process::geteuid().as_raw();
    path.is_absolute()
        && path
            .parent()
            .and_then(|p| p.symlink_metadata().ok())
            .is_some_and(|m| m.is_dir() && m.uid() == uid && m.mode() & 0o7777 == 0o700)
        && path.symlink_metadata().is_ok_and(|m| {
            m.file_type().is_socket() && m.uid() == uid && m.mode() & 0o7777 == 0o600
        })
}
fn private_key(path: &Path) -> bool {
    path.is_absolute()
        && path.symlink_metadata().is_ok_and(|m| {
            m.is_file()
                && m.uid() == rustix::process::geteuid().as_raw()
                && m.mode() & 0o7777 == 0o600
                && m.nlink() == 1
                && (1..=65536).contains(&m.len())
        })
}
fn provision() -> Option<CenterProvision> {
    let p = CenterProvision::discover(APP_ID)?;
    (private_key(&p.credential_path) && private_socket(&p.socket_path)).then_some(p)
}
pub(crate) fn diagnose() {
    println!("{}", crate::i18n::diagnose(provision().is_some()));
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Read {
    #[serde(default = "default_hours")]
    hours: u8,
}
fn default_hours() -> u8 {
    3
}

pub(crate) enum Request {
    SelectedForecast(Read),
}

pub(crate) fn metadata() -> AppMetadata {
    AppMetadata {
        id: APP_ID.into(),
        name: crate::i18n::tr("Weather"),
        description: crate::i18n::tr(
            "Read the selected place’s cached weather without its name or coordinates.",
        ),
        version: env!("CARGO_PKG_VERSION").into(),
    }
}
pub(crate) fn registry() -> AppFunctionRegistry<Request> {
    crate::i18n::localizer(vec![enzui_core::localization::Locale::default()])
        .scope(localized_registry)
}

fn localized_registry() -> AppFunctionRegistry<Request> {
    let temp = json!({"type":"integer","minimum":-200,"maximum":200});
    let label = json!({"type":"string","minLength":1,"maxLength":32});
    let time = json!({"type":"integer","minimum":0,"maximum":4102444800i64});
    let percent = json!({"type":"integer","minimum":0,"maximum":100});
    let hour = object(
        json!({
            "at_unix":time,"local_time":label,"condition":label,"temperature":temp,
            "precipitation_probability_percent":percent
        }),
        &["at_unix", "local_time", "condition", "temperature"],
    );
    let current = object(
        json!({
            "at_unix":time,"local_time":label,"condition":label,"temperature":temp,
            "feels_like":temp,"humidity_percent":percent
        }),
        &[
            "at_unix",
            "local_time",
            "condition",
            "temperature",
            "feels_like",
            "humidity_percent",
        ],
    );
    let output = object(
        json!({
            "state":{"type":"string","enum":["fresh","stale","expired","no_selection","unavailable"]},
            "source":{"type":"string","enum":["Open-Meteo"]},
            "license":{"type":"string","enum":["CC BY 4.0"]},
            "data":{"type":"string","enum":["cached model estimates, rounded"]},
            "received_unix":time,"age_seconds":{"type":"integer","minimum":0,"maximum":EXPIRED},
            "temperature_unit":{"type":"string","enum":["C","F"]},
            "model":current,"next_hours":{"type":"array","maxItems":6,"items":hour}
        }),
        &["state", "source", "license", "data"],
    );
    let spec=FunctionSpec::new("selected_forecast",crate::i18n::tr("Read the selected forecast"),
        crate::i18n::tr("Read Weather’s current cached conditions and up to six future hours (default three; use hours=0 for current only). Stale means old, not current. No place names, other places, coordinates or refresh. Credit Open-Meteo."),
        object(json!({"hours":{"type":"integer","minimum":0,"maximum":6}}),&[]),
        output,FunctionRisk::SensitiveRead,vec![ConsentScope::Once]).max_result_bytes(4096);
    AppFunctionRegistry::from_functions(vec![
        AppFunction::typed(spec, Request::SelectedForecast).expect("fixed forecast spec"),
    ])
    .expect("Weather registry")
}

// Construct the allow-list from model fields only. Never serialize Place, Snapshot or Saved.
fn snapshot(saved: &Saved, now: i64, hours: u8) -> Value {
    let mut out = json!({"source":"Open-Meteo","license":"CC BY 4.0","data":"cached model estimates, rounded","state":"unavailable"});
    if saved.current.is_none() {
        out["state"] = json!("no_selection");
        return out;
    }
    let Some(s) = saved.selected() else {
        return out;
    };
    let age = s.age(now);
    if age == i64::MAX || !s.valid() {
        return out;
    }
    if age >= EXPIRED {
        out["state"] = json!("expired");
        return out;
    }
    let f = &s.forecast;
    let c = &f.current;
    let temp = |v: f32| (if saved.us { v * 1.8 + 32. } else { v }).round() as i32;
    let tz = f.tz();
    let local = |t| fmt(t, &tz, "%Y-%m-%d %H:%M %:z");
    out["state"] = json!(if age >= FRESH { "stale" } else { "fresh" });
    out["temperature_unit"] = json!(if saved.us { "F" } else { "C" });
    out["received_unix"] = json!(s.at);
    out["age_seconds"] = json!(age);
    out["model"] = json!({"at_unix":c.time,"local_time":local(c.time),
        "temperature":temp(c.temperature_2m),"feels_like":temp(c.apparent_temperature),
        "condition":condition(c.weather_code,c.is_day==1).1,"humidity_percent":c.relative_humidity_2m});
    let h = &f.hourly;
    let start = h.time.partition_point(|&t| t <= now.max(c.time));
    out["next_hours"]=Value::Array((start..h.time.len()).take(usize::from(hours.min(6))).map(|i|{
        let mut v=json!({"at_unix":h.time[i],"local_time":local(h.time[i]),"condition":condition(h.weather_code[i],h.is_day[i]==1).1,
            "temperature":temp(h.temperature_2m[i])});
        if let Some(p)=h.precipitation_probability[i]{v["precipitation_probability_percent"]=json!(p)}
        v
    }).collect());
    out
}

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub(crate) enum State {
    #[default]
    Hidden,
    Off,
    Connecting,
    Active,
    Lost,
}
#[derive(Default)]
pub(crate) struct Local {
    pub state: State,
    pub standalone: bool,
    generation: u64,
    host: Option<Box<CenterHost<Request>>>,
}
impl Local {
    pub fn inspect(&mut self) {
        if !self.standalone && self.host.is_none() && !cfg!(test) {
            if provision().is_some() {
                self.state = State::Off;
                self.enable();
            } else {
                self.state = State::Hidden;
            }
        }
    }
    pub fn stop(&mut self) {
        self.generation = self.generation.wrapping_add(1);
        if let Some(host) = self.host.take() {
            host.shutdown()
        }
        if self.state != State::Hidden {
            self.state = State::Off
        }
    }
    pub fn enable(&mut self) {
        if self.standalone || !matches!(self.state, State::Off | State::Lost) || self.host.is_some()
        {
            return;
        }
        self.state = State::Lost;
        #[cfg(test)]
        let host = Some(CenterHost::offline(registry()));
        #[cfg(not(test))]
        let host = provision().and_then(|p| CenterHost::spawn(p, metadata(), registry()).ok());
        if let Some(host) = host {
            self.generation = self.generation.wrapping_add(1);
            self.host = Some(Box::new(host));
            self.state = State::Connecting
        }
    }
    pub(crate) fn subscriptions(&self) -> Subscription<Msg> {
        let Some(host) = self.host.as_ref() else {
            return Subscription::none();
        };
        let generation = self.generation;
        let events = host.subscription(move |e| Msg::Center(generation, Box::new(e)));
        let Some(at) = host.next_deadline() else {
            return events;
        };
        let once =
            Subscription::run_with((generation, at), |&(id, deadline): &(u64, SystemTime)| {
                iced::futures::stream::once(async move {
                    async_io::Timer::after(
                        deadline
                            .duration_since(SystemTime::now())
                            .unwrap_or_default(),
                    )
                    .await;
                    Msg::CenterDeadline(id)
                })
            });
        Subscription::batch([events, once])
    }
    pub fn deadline(&mut self, id: u64) {
        if id == self.generation
            && let Some(host) = self.host.as_mut()
        {
            let _ = host.poll_ended();
        }
    }
    pub fn receive(&mut self, id: u64, e: ConnectorEvent, saved: &Saved, now: i64) {
        if self.standalone || id != self.generation {
            return;
        }
        let Some(host) = self.host.as_mut() else {
            return;
        };
        if matches!(&e, ConnectorEvent::Invoke(_)) && !host.is_available() {
            return;
        }
        let lost = matches!(
            &e,
            ConnectorEvent::Disconnected { .. } | ConnectorEvent::Stopped { .. }
        );
        let turn = host.receive_with_ends(e).turn;
        if lost {
            self.stop();
            self.state = State::Lost;
            return;
        }
        if host.is_available() {
            self.state = State::Active
        }
        if let CenterTurn::Call(call, req) = turn {
            if !host.is_live(&call) {
                let _ = host.poll_ended();
                return;
            }
            let reply = match req {
                Request::SelectedForecast(read) => {
                    if read.hours <= 6 {
                        Ok(snapshot(saved, now, read.hours))
                    } else {
                        Err(enzui_agent::center::CenterFailure::new(
                            "invalid_arguments",
                            crate::i18n::tr("Use 0 to 6 whole hours."),
                        ))
                    }
                }
            };
            host.answer(call, reply)
        }
    }
}

#[derive(Clone, Debug)]
enum BgMsg {
    App(Msg),
    TaskRefused,
    #[cfg(test)]
    TestForecast,
}

struct Background {
    app: crate::app::Weather,
    present: bool,
    tasks: Arc<TaskHost<BgMsg>>,
    #[cfg(test)]
    allow_idle_without_host: bool,
    #[cfg(test)]
    test_reply: Option<Value>,
}

impl BackgroundApp for Background {
    type Message = BgMsg;

    fn update(&mut self, message: BgMsg) -> Task<BgMsg> {
        match message {
            BgMsg::App(msg) => {
                if matches!(msg, Msg::Activate) {
                    if !self.app.desktop.drain::<()>(None).0.is_empty() {
                        self.present = true;
                    }
                    return Task::none();
                }
                self.app.update(msg).map(BgMsg::App)
            }
            BgMsg::TaskRefused => Task::none(),
            #[cfg(test)]
            BgMsg::TestForecast => {
                let at = self.app.saved.cache.first().map_or(0, |s| s.at);
                self.test_reply = Some(snapshot(&self.app.saved, at, 3));
                Task::none()
            }
        }
    }

    fn subscription(&self) -> Subscription<BgMsg> {
        Subscription::batch([
            self.app.local.subscriptions().map(BgMsg::App),
            self.app
                .desktop
                .subscription(|_| Msg::Activate)
                .map(BgMsg::App),
            self.tasks
                .subscription(1, |res| res.unwrap_or(BgMsg::TaskRefused)),
        ])
    }

    fn disposition(&self) -> Disposition {
        if self.present {
            return Disposition::Present;
        }
        let live_calls = self
            .app
            .local
            .host
            .as_ref()
            .map_or(0, |h| h.live_calls());
        if live_calls > 0 || self.tasks.has_work() {
            return Disposition::Working;
        }
        let Some(host) = self.app.local.host.as_ref() else {
            #[cfg(test)]
            if self.allow_idle_without_host {
                return Disposition::Idle;
            }
            return Disposition::Exit;
        };
        match host.status() {
            CenterStatus::Stopped(_) | CenterStatus::Disconnected(_) => Disposition::Exit,
            _ => Disposition::Idle,
        }
    }

    fn wake_at(&self) -> Option<Instant> {
        let deadline = self.app.local.host.as_ref()?.next_deadline()?;
        let wait = deadline
            .duration_since(SystemTime::now())
            .unwrap_or_default();
        Some(Instant::now() + wait)
    }

    fn wake(&mut self) -> Task<BgMsg> {
        if let Some(host) = self.app.local.host.as_mut() {
            let _ = host.poll_ended();
        }
        Task::none()
    }

    fn refused(&mut self, _error: TaskHostError) -> Task<BgMsg> {
        Task::none()
    }
}

pub(crate) fn run_background(
    instance: enzui_widgets::single_instance::SingleInstance,
) -> Result<Option<crate::app::Weather>, String> {
    let tasks =
        Arc::new(TaskHost::spawn().map_err(|error| format!("task host did not start: {error}"))?);
    let (mut app, boot) = crate::app::Weather::new(instance, None, false, true);
    app.local.inspect();
    match run_background_loop(
        Background {
            app,
            present: false,
            tasks: Arc::clone(&tasks),
            #[cfg(test)]
            allow_idle_without_host: false,
            #[cfg(test)]
            test_reply: None,
        },
        boot.map(BgMsg::App),
        &tasks,
        DEFAULT_IDLE_EXIT,
    )
    .map_err(|error| error.to_string())?
    {
        BackgroundExit::Present(bg) => Ok(Some(bg.app)),
        BackgroundExit::Idle(mut bg) | BackgroundExit::Exit(mut bg) => {
            bg.app.local.stop();
            Ok(None)
        }
    }
}

#[cfg(test)]
mod tests;

#[cfg(test)]
#[test]
fn background_worker_delivers_tasks_serves_call_and_exits_on_idle() {
    let tasks = Arc::new(TaskHost::spawn().expect("task host"));
    let app = crate::tests::sample(false);
    let check = Task::perform(async {}, |()| BgMsg::TestForecast);
    let exit = run_background_loop(
        Background {
            app,
            present: false,
            tasks: Arc::clone(&tasks),
            allow_idle_without_host: true,
            test_reply: None,
        },
        check,
        &tasks,
        std::time::Duration::from_millis(80),
    )
    .expect("background loop");
    let BackgroundExit::Idle(bg) = exit else {
        panic!("expected BackgroundExit::Idle");
    };
    let reply = bg.test_reply.expect("forecast served");
    assert_eq!(reply["state"], "fresh");
    assert_eq!(reply["model"]["temperature"], -7);
    assert!(!tasks.has_work());
}
