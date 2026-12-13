//! Forecast labels show the actual model/update times, not a running clock.
//! Arm only the next visible change of freshness. No network actions here.
use crate::app::Msg;
use iced::{Subscription, futures::stream};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

#[cfg(target_os = "linux")]
async fn absolute(at: i64) -> Result<(), ()> {
    use rustix::time::{
        Itimerspec, TimerfdClockId, TimerfdFlags, TimerfdTimerFlags, Timespec, timerfd_create,
        timerfd_settime,
    };
    let fd = timerfd_create(
        TimerfdClockId::Realtime,
        TimerfdFlags::NONBLOCK | TimerfdFlags::CLOEXEC,
    )
    .map_err(|_| ())?;
    let settings = Itimerspec {
        it_interval: Timespec::default(),
        it_value: Timespec {
            tv_sec: at,
            tv_nsec: 0,
        },
    };
    timerfd_settime(
        &fd,
        TimerfdTimerFlags::ABSTIME | TimerfdTimerFlags::CANCEL_ON_SET,
        &settings,
    )
    .map_err(|_| ())?;
    // CANCEL_ON_SET also wakes the stream after a system clock change.
    let io = async_io::Async::new_nonblocking(fd).map_err(|_| ())?;
    io.readable().await.map_err(|_| ())?;
    Ok(())
}
async fn wait(at: i64) {
    if crate::model::now() >= at {
        return;
    }
    #[cfg(target_os = "linux")]
    if absolute(at).await.is_ok() {
        return;
    }
    // Fallback if timerfd is unavailable. Recheck at most every 30s in
    // this task only, never sending a UI tick while the label is unchanged.
    let Some(limit) = UNIX_EPOCH.checked_add(Duration::from_secs(at.max(0) as u64)) else {
        return;
    };
    let mut last = SystemTime::now();
    while let Ok(remaining) = limit.duration_since(last) {
        if remaining.is_zero() {
            return;
        }
        tokio::time::sleep(remaining.min(Duration::from_secs(30))).await;
        let now = SystemTime::now();
        if now < last {
            return;
        }
        last = now;
    }
}
pub fn at(at: i64) -> Subscription<Msg> {
    Subscription::run_with(at, |at| {
        let at = *at;
        stream::unfold(true, move |arm| async move {
            if !arm {
                return None;
            }
            wait(at).await;
            // Re-arm if a wall-clock correction interrupted this deadline
            // without causing the view to choose a different one.
            Some((Msg::Age, crate::model::now() < at))
        })
    })
}
