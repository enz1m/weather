//! Two fixed HTTPS endpoints. A consented action spawns one bounded read; no retry loop.
use crate::model::{Forecast, Place, now, query_ok, search_results};
use std::{
    collections::VecDeque,
    io::{Read, Write},
    process::{Command, Stdio},
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
    thread,
    time::{Duration, Instant},
};
const MAX: usize = 128 * 1024;
const LIMIT: Duration = Duration::from_secs(14);
const HOST: &str = "https://api.open-meteo.com/v1/forecast?";
const FIND: &str = "https://geocoding-api.open-meteo.com/v1/search?name=";
const FIELDS: &str = "current=temperature_2m,apparent_temperature,weather_code,is_day,relative_humidity_2m,wind_speed_10m,wind_direction_10m&hourly=temperature_2m,weather_code,precipitation_probability,is_day&daily=temperature_2m_max,temperature_2m_min,weather_code,precipitation_probability_max,sunrise,sunset&timezone=auto&forecast_days=7&timeformat=unixtime";
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Request {
    Find(String),
    Weather(Place),
}
#[derive(Clone, Debug)]
pub enum Reply {
    Places(Vec<Place>),
    Report(Box<Forecast>),
}
#[derive(Debug, PartialEq, Eq, Clone, Copy)]
pub enum Error {
    Offline,
    Timeout,
    Traffic,
    Network,
    Service,
    Tool,
    Format,
    Cancelled,
}
impl Error {
    pub fn message(self) -> &'static str {
        match self {
            Self::Offline => "Offline mode. Restart without --offline to connect.",
            Self::Timeout => "Request timed out. Try again when connected.",
            Self::Traffic => "Request limit reached. Please wait before trying again.",
            Self::Network => "Can’t reach Open-Meteo. Check your connection.",
            Self::Service => "Open-Meteo isn’t available right now.",
            Self::Tool => "Install curl at /usr/bin/curl to get forecasts.",
            Self::Format => "Unexpected forecast or place data. Try again later.",
            Self::Cancelled => "Cancelled.",
        }
    }
}
fn encode(q: &str) -> String {
    use std::fmt::Write;
    let mut s = String::new();
    for byte in q.bytes() {
        if byte.is_ascii_alphanumeric() || b"-._~".contains(&byte) {
            s.push(byte as char)
        } else {
            let _ = write!(s, "%{byte:02X}");
        }
    }
    s
}
impl Request {
    pub fn url(&self) -> Result<String, Error> {
        match self {
            Self::Find(q) if query_ok(q) => Ok(format!(
                "{FIND}{}&count=5&language=en&format=json",
                encode(q.trim())
            )),
            Self::Weather(p) if p.valid() => {
                let (lat, lon) = p.coords();
                Ok(format!(
                    "{HOST}latitude={lat:.2}&longitude={lon:.2}&{FIELDS}"
                ))
            }
            _ => Err(Error::Format),
        }
    }
    pub fn parse(&self, data: &[u8], at: i64) -> Result<Reply, Error> {
        if data.len() > MAX {
            return Err(Error::Format);
        }
        match self {
            Self::Find(_) => search_results(data).map(Reply::Places),
            Self::Weather(p) => Forecast::parse(data, p, at).map(|f| Reply::Report(Box::new(f))),
        }
        .ok_or(Error::Format)
    }
}
pub fn available() -> bool {
    Command::new("/usr/bin/curl")
        .args(["--disable", "--version"])
        .output()
        .is_ok_and(|o| o.status.success() && String::from_utf8_lossy(&o.stdout).contains("https"))
}
pub fn body(raw: &[u8]) -> Result<&[u8], Error> {
    let len = raw.len().checked_sub(4).ok_or(Error::Format)?;
    if len > MAX {
        return Err(Error::Format);
    }
    match &raw[len..] {
        b"\n200" => Ok(&raw[..len]),
        b"\n429" => Err(Error::Traffic),
        _ => Err(Error::Service),
    }
}
pub fn fetch(req: &Request, abort: &AtomicBool) -> Result<Reply, Error> {
    let url = req.url()?;
    if abort.load(Ordering::Acquire) {
        return Err(Error::Cancelled);
    }
    let start = Instant::now();
    // The generated URL, including encoded search text, is not exposed via argv.
    let mut child = Command::new("/usr/bin/curl")
        .args([
            "--disable",
            "--silent",
            "--user-agent",
            concat!(
                "EnzWeather/",
                env!("CARGO_PKG_VERSION"),
                " (https://github.com/enz1m/weather)"
            ),
            "--proto",
            "=https",
            "--connect-timeout",
            "4",
            "--max-time",
            "12",
            "--max-filesize",
            "131072",
            "--write-out",
            "\\n%{http_code}",
            "--config",
            "-",
        ])
        .env_remove("SSLKEYLOGFILE")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|_| Error::Tool)?;
    let mut read = None;
    let result = (|| {
        let mut stdin = child.stdin.take().ok_or(Error::Tool)?;
        writeln!(stdin, "url = \"{url}\"").map_err(|_| Error::Tool)?;
        drop(stdin);
        let out = child.stdout.take().ok_or(Error::Tool)?;
        let waiter = thread::current();
        read = Some(
            thread::Builder::new()
                .name("weather-response".into())
                .spawn(move || {
                    let mut bytes = Vec::new();
                    let data = out
                        .take((MAX + 5) as u64)
                        .read_to_end(&mut bytes)
                        .map(|_| bytes);
                    waiter.unpark();
                    data
                })
                .map_err(|_| Error::Tool)?,
        );
        // Wait for EOF or cancellation; retry only until curl exits.
        let mut eof = false;
        loop {
            if abort.load(Ordering::Acquire) {
                break Err(Error::Cancelled);
            }
            if start.elapsed() > LIMIT {
                break Err(Error::Timeout);
            }
            if let Some(status) = child.try_wait().map_err(|_| Error::Network)? {
                break match status.code() {
                    Some(0) => Ok(()),
                    Some(28) => Err(Error::Timeout),
                    Some(63 | 23) => Err(Error::Format),
                    _ => Err(Error::Network),
                };
            }
            let left = LIMIT.saturating_sub(start.elapsed());
            thread::park_timeout(if eof {
                left.min(Duration::from_millis(10))
            } else {
                left
            });
            eof = true;
        }
    })();
    if result.is_err() {
        let _ = child.kill();
    }
    let _ = child.wait();
    let raw = read.and_then(|t| t.join().ok()).and_then(Result::ok);
    result?;
    if abort.load(Ordering::Acquire) {
        return Err(Error::Cancelled);
    }
    req.parse(body(&raw.ok_or(Error::Network)?)?, now())
}
type Delivery = Result<Reply, Error>;
#[derive(Clone)]
struct Completion {
    tag: u64,
    // The same key is returned by every view update. Only Iced's first
    // subscription for this particular job takes the receiving end.
    slot: Arc<std::sync::Mutex<Option<iced::futures::channel::oneshot::Receiver<Delivery>>>>,
}
impl std::hash::Hash for Completion {
    fn hash<H: std::hash::Hasher>(&self, h: &mut H) {
        h.write_u64(self.tag)
    }
}
pub struct Job {
    pub request: Request,
    pub tag: u64,
    worker: Option<thread::JoinHandle<()>>,
    abort: Arc<AtomicBool>,
    completion: Completion,
    #[cfg(test)]
    fake: Option<iced::futures::channel::oneshot::Sender<Delivery>>,
}
impl Job {
    pub fn start(tag: u64, request: Request, live: bool) -> Result<Self, Error> {
        let abort = Arc::new(AtomicBool::new(false));
        let (tx, rx) = iced::futures::channel::oneshot::channel();
        let completion = Completion {
            tag,
            slot: Arc::new(std::sync::Mutex::new(Some(rx))),
        };
        #[cfg(test)]
        if !live {
            return Ok(Self {
                tag,
                request,
                abort,
                completion,
                worker: None,
                fake: Some(tx),
            });
        }
        if !live {
            return Err(Error::Offline);
        }
        let flag = abort.clone();
        let req = request.clone();
        let worker = thread::Builder::new()
            .name("weather-fetch".into())
            .spawn(move || {
                let _ = tx.send(fetch(&req, &flag));
            })
            .map_err(|_| Error::Tool)?;
        Ok(Self {
            tag,
            request,
            abort,
            completion,
            worker: Some(worker),
            #[cfg(test)]
            fake: None,
        })
    }
    pub fn completion(&self) -> iced::Subscription<crate::app::Msg> {
        iced::Subscription::run_with(self.completion.clone(), |c| {
            let tag = c.tag;
            let rx = c
                .slot
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner)
                .take();
            iced::futures::stream::once(async move {
                let result = match rx {
                    Some(rx) => rx.await.unwrap_or(Err(Error::Network)),
                    None => Err(Error::Network),
                };
                crate::app::Msg::Received(tag, result)
            })
        })
    }
    #[cfg(test)]
    pub fn inject(&mut self, r: Delivery) {
        assert!(self.fake.take().unwrap().send(r).is_ok())
    }
    #[cfg(test)]
    pub fn token(&self) -> Arc<AtomicBool> {
        self.abort.clone()
    }
}
impl Drop for Job {
    fn drop(&mut self) {
        self.abort.store(true, Ordering::Release);
        if let Some(h) = self.worker.take() {
            h.thread().unpark();
        }
    }
}

#[derive(Default)]
pub struct Budget {
    times: VecDeque<i64>,
    until: i64,
}
impl Budget {
    pub fn allow(&mut self, t: i64) -> bool {
        if t < self.until {
            return false;
        }
        self.times.retain(|&at| t.saturating_sub(at) < 86400);
        if [(60, 6), (3600, 80), (86400, 500)].iter().any(|&(dt, n)| {
            self.times
                .iter()
                .rev()
                .take_while(|&&a| t.saturating_sub(a) < dt)
                .count()
                >= n
        }) {
            return false;
        }
        self.times.push_back(t);
        true
    }
    pub fn slow(&mut self, t: i64) {
        self.until = t.saturating_add(300)
    }
}
