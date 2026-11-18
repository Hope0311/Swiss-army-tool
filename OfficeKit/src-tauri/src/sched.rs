//! Reminders and timers. They live in Rust so they keep firing while the window is hidden.

use std::{
    sync::{
        atomic::{AtomicU64, Ordering},
        Mutex,
    },
    time::{Duration as StdDuration, SystemTime, UNIX_EPOCH},
};

use chrono::{Datelike, Duration, Local, Months, TimeZone, Weekday};
use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Emitter, Manager, State};
use tauri_plugin_notification::NotificationExt;

use crate::{
    state::{lock, AppState, Res},
    storage::atomic_write,
    windows,
};

pub fn now_ms() -> i64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_millis() as i64).unwrap_or(0)
}

fn gen_id() -> String {
    static N: AtomicU64 = AtomicU64::new(0);
    format!("{:x}{:x}", now_ms(), N.fetch_add(1, Ordering::Relaxed))
}

fn none() -> String {
    "none".into()
}

#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct Reminder {
    #[serde(default)]
    pub id: String,
    pub text: String,
    /// Due time, ms since epoch.
    pub due: i64,
    #[serde(default = "none")]
    pub repeat: String,
    #[serde(default)]
    pub done: bool,
    /// True once the pop-up has been shown and not yet answered.
    #[serde(default)]
    pub fired: bool,
    #[serde(default)]
    pub done_at: Option<i64>,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct Timer {
    pub id: String,
    pub label: String,
    /// "timer" or "stopwatch"
    pub kind: String,
    pub total_ms: i64,
    /// "running", "paused" or "finished"
    pub state: String,
    pub end_at: i64,
    pub remaining_ms: i64,
    pub started_at: i64,
    pub elapsed_ms: i64,
    pub alerted: bool,
}

#[derive(Serialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct Alert {
    kind: String,
    id: String,
    text: String,
    due: i64,
}

// ---------------------------------------------------------------- recurrence

/// Next occurrence strictly after `now` for a repeating reminder. Calendar maths is done on local time.
pub fn advance(due: i64, repeat: &str, now: i64) -> i64 {
    let fallback = now + 86_400_000;
    let Some(base) = Local.timestamp_millis_opt(due).single() else { return fallback };
    let naive = base.naive_local();
    let mut walk = naive;
    for k in 1..=5000u32 {
        let cand = match repeat {
            "daily" => naive + Duration::days(k as i64),
            "weekly" => naive + Duration::days(7 * k as i64),
            "monthly" => match naive.checked_add_months(Months::new(k)) {
                Some(x) => x,
                None => return fallback,
            },
            "weekdays" => {
                walk += Duration::days(1);
                if matches!(walk.weekday(), Weekday::Sat | Weekday::Sun) {
                    continue;
                }
                walk
            }
            _ => return due,
        };
        if let Some(l) = Local.from_local_datetime(&cand).earliest() {
            if l.timestamp_millis() > now {
                return l.timestamp_millis();
            }
        }
    }
    fallback
}

// ---------------------------------------------------------------- persistence

pub fn load(app: &AppHandle) {
    let state = app.state::<AppState>();
    let path = state.dir().join("reminders.json");
    let mut list: Vec<Reminder> = crate::storage::read_text(&path)
        .ok()
        .and_then(|s| serde_json::from_str(&s).ok())
        .unwrap_or_default();
    for r in &mut list {
        r.fired = false; // anything overdue is shown again on launch
        if r.id.is_empty() {
            r.id = gen_id();
        }
    }
    *lock(&state.reminders) = list;
    notify(app);
}

fn persist(app: &AppHandle) {
    let state = app.state::<AppState>();
    let json = serde_json::to_string_pretty(&*lock(&state.reminders)).unwrap_or_else(|_| "[]".into());
    let _ = atomic_write(&state.dir().join("reminders.json"), json.as_bytes());
}

pub fn alerts(state: &AppState) -> Vec<Alert> {
    let mut out: Vec<Alert> = lock(&state.reminders)
        .iter()
        .filter(|r| r.fired && !r.done)
        .map(|r| Alert { kind: "reminder".into(), id: r.id.clone(), text: r.text.clone(), due: r.due })
        .collect();
    out.extend(
        lock(&state.timers)
            .iter()
            .filter(|t| t.state == "finished" && !t.alerted)
            .map(|t| Alert {
                kind: "timer".into(),
                id: t.id.clone(),
                text: if t.label.is_empty() { "Timer finished".into() } else { t.label.clone() },
                due: t.end_at,
            }),
    );
    out
}

/// Tell every window something changed and hide the pop-up when nothing is left to answer.
fn notify(app: &AppHandle) {
    let _ = app.emit("reminders-changed", ());
    let _ = app.emit("timers-changed", ());
    let state = app.state::<AppState>();
    let list = alerts(&state);
    let _ = app.emit("alerts-changed", &list);
    if list.is_empty() {
        windows::hide_popup(app, "alert");
    }
}

// ---------------------------------------------------------------- reminder commands

#[tauri::command]
pub fn reminders_get(state: State<AppState>) -> Vec<Reminder> {
    lock(&state.reminders).clone()
}

#[tauri::command]
pub fn reminder_save(app: AppHandle, state: State<AppState>, mut r: Reminder) -> Res<Reminder> {
    if r.text.trim().is_empty() {
        return Err("A reminder needs some text.".into());
    }
    {
        let mut list = lock(&state.reminders);
        if r.id.is_empty() {
            r.id = gen_id();
        }
        match list.iter_mut().find(|x| x.id == r.id) {
            Some(x) => {
                if x.due != r.due || (x.done && !r.done) {
                    r.fired = false;
                } else {
                    r.fired = x.fired;
                }
                *x = r.clone();
            }
            None => {
                r.fired = false;
                list.push(r.clone());
            }
        }
    }
    persist(&app);
    notify(&app);
    Ok(r)
}

#[tauri::command]
pub fn reminder_delete(app: AppHandle, state: State<AppState>, id: String) {
    lock(&state.reminders).retain(|r| r.id != id);
    persist(&app);
    notify(&app);
}

#[tauri::command]
pub fn reminder_done(app: AppHandle, state: State<AppState>, id: String) {
    {
        let now = now_ms();
        let mut list = lock(&state.reminders);
        if let Some(r) = list.iter_mut().find(|r| r.id == id) {
            if r.repeat != "none" {
                r.due = advance(r.due, &r.repeat, now);
                r.fired = false;
            } else {
                r.done = true;
                r.fired = false;
                r.done_at = Some(now);
            }
        }
    }
    persist(&app);
    notify(&app);
}

#[tauri::command]
pub fn reminder_snooze(app: AppHandle, state: State<AppState>, id: String, minutes: i64) {
    {
        let mut list = lock(&state.reminders);
        if let Some(r) = list.iter_mut().find(|r| r.id == id) {
            r.due = now_ms() + minutes.clamp(1, 24 * 60) * 60_000;
            r.fired = false;
        }
    }
    persist(&app);
    notify(&app);
}

#[tauri::command]
pub fn alerts_get(state: State<AppState>) -> Vec<Alert> {
    alerts(&state)
}

// ---------------------------------------------------------------- timer commands

#[tauri::command]
pub fn timers_get(state: State<AppState>) -> Vec<Timer> {
    lock(&state.timers).clone()
}

#[tauri::command]
pub fn timer_create(app: AppHandle, state: State<AppState>, label: String, minutes: f64, stopwatch: bool) -> Res<Timer> {
    let now = now_ms();
    if !stopwatch && !(minutes > 0.0 && minutes <= 24.0 * 60.0) {
        return Err("Enter a time between 1 second and 24 hours.".into());
    }
    let total = (minutes * 60_000.0).round() as i64;
    let t = Timer {
        id: gen_id(),
        label: label.trim().to_string(),
        kind: if stopwatch { "stopwatch".into() } else { "timer".into() },
        total_ms: if stopwatch { 0 } else { total },
        state: "running".into(),
        end_at: now + total,
        remaining_ms: total,
        started_at: now,
        elapsed_ms: 0,
        alerted: false,
    };
    lock(&state.timers).push(t.clone());
    notify(&app);
    Ok(t)
}

fn with_timer(app: &AppHandle, state: &AppState, id: &str, f: impl FnOnce(&mut Timer, i64)) {
    {
        let mut list = lock(&state.timers);
        if let Some(t) = list.iter_mut().find(|t| t.id == id) {
            f(t, now_ms());
        }
    }
    notify(app);
}

#[tauri::command]
pub fn timer_pause(app: AppHandle, state: State<AppState>, id: String) {
    with_timer(&app, &state, &id, |t, now| {
        if t.state != "running" {
            return;
        }
        if t.kind == "timer" {
            t.remaining_ms = (t.end_at - now).max(0);
        } else {
            t.elapsed_ms += now - t.started_at;
        }
        t.state = "paused".into();
    });
}

#[tauri::command]
pub fn timer_resume(app: AppHandle, state: State<AppState>, id: String) {
    with_timer(&app, &state, &id, |t, now| {
        if t.state != "paused" {
            return;
        }
        if t.kind == "timer" {
            if t.remaining_ms <= 0 {
                t.remaining_ms = t.total_ms;
            }
            t.end_at = now + t.remaining_ms;
        } else {
            t.started_at = now;
        }
        t.state = "running".into();
        t.alerted = false;
    });
}

#[tauri::command]
pub fn timer_reset(app: AppHandle, state: State<AppState>, id: String) {
    with_timer(&app, &state, &id, |t, _| {
        t.state = "paused".into();
        t.alerted = false;
        t.remaining_ms = t.total_ms;
        t.elapsed_ms = 0;
    });
}

/// "+5 min": extends a running/paused timer, or restarts a finished one for that long.
#[tauri::command]
pub fn timer_add(app: AppHandle, state: State<AppState>, id: String, minutes: f64) {
    let ms = (minutes * 60_000.0).round() as i64;
    with_timer(&app, &state, &id, |t, now| {
        if t.kind != "timer" || ms <= 0 {
            return;
        }
        match t.state.as_str() {
            "finished" => {
                t.total_ms = ms;
                t.end_at = now + ms;
                t.remaining_ms = ms;
                t.state = "running".into();
                t.alerted = false;
            }
            "running" => {
                t.end_at += ms;
                t.total_ms += ms;
            }
            _ => {
                t.remaining_ms += ms;
                t.total_ms += ms;
            }
        }
    });
}

#[tauri::command]
pub fn timer_dismiss(app: AppHandle, state: State<AppState>, id: String) {
    with_timer(&app, &state, &id, |t, _| t.alerted = true);
}

#[tauri::command]
pub fn timer_remove(app: AppHandle, state: State<AppState>, id: String) {
    lock(&state.timers).retain(|t| t.id != id);
    notify(&app);
}

// ---------------------------------------------------------------- ticking

fn fmt_clock(ms: i64) -> String {
    let s = (ms.max(0) + 999) / 1000;
    if s >= 3600 {
        format!("{}:{:02}:{:02}", s / 3600, (s / 60) % 60, s % 60)
    } else {
        format!("{}:{:02}", s / 60, s % 60)
    }
}

fn tooltip(state: &AppState, now: i64) -> String {
    let mut lines = vec!["OfficeKit".to_string()];
    let next = lock(&state.reminders)
        .iter()
        .filter(|r| !r.done)
        .min_by_key(|r| r.due)
        .cloned();
    if let Some(r) = next {
        let when = Local.timestamp_millis_opt(r.due).single().map(|d| d.format("%a %H:%M").to_string()).unwrap_or_default();
        let mut text: String = r.text.chars().take(40).collect();
        if r.text.chars().count() > 40 {
            text.push('…');
        }
        lines.push(format!("Next: {text} ({when})"));
    }
    for t in lock(&state.timers).iter().filter(|t| t.state == "running").take(2) {
        let shown = if t.kind == "timer" { fmt_clock(t.end_at - now) } else { fmt_clock(t.elapsed_ms + now - t.started_at) };
        let label = if t.label.is_empty() { "Timer" } else { t.label.as_str() };
        lines.push(format!("{label}: {shown}"));
    }
    let mut s = lines.join("\n");
    if s.chars().count() > 120 {
        s = s.chars().take(119).collect::<String>() + "…";
    }
    s
}

fn tick(app: &AppHandle, last_tip: &Mutex<String>) {
    let state = app.state::<AppState>();
    let now = now_ms();
    let mut fired_any = false;
    let mut timers_changed = false;
    let mut notes: Vec<String> = Vec::new();
    for r in lock(&state.reminders).iter_mut() {
        if !r.done && !r.fired && r.due <= now {
            r.fired = true;
            fired_any = true;
            notes.push(r.text.clone());
        }
    }
    for t in lock(&state.timers).iter_mut() {
        if t.kind == "timer" && t.state == "running" && t.end_at <= now {
            t.state = "finished".into();
            t.remaining_ms = 0;
            t.alerted = false;
            fired_any = true;
            timers_changed = true;
            notes.push(if t.label.is_empty() { "Timer finished".into() } else { format!("{} — timer finished", t.label) });
        }
    }
    if fired_any {
        let list = alerts(&state);
        let _ = app.emit("alerts-changed", &list);
        if timers_changed {
            let _ = app.emit("timers-changed", ());
        }
        let _ = app.emit("reminders-changed", ());
        windows::show_alert(app);
        // Also a Windows notification, so it shows in the action centre if the pop-up is missed.
        for body in notes {
            let _ = app.notification().builder().title("OfficeKit").body(body).show();
        }
    }
    let tip = tooltip(&state, now);
    let mut last = lock(last_tip);
    if *last != tip {
        if let Some(tray) = app.tray_by_id("main") {
            let _ = tray.set_tooltip(Some(&tip));
        }
        *last = tip;
    }
}

pub fn start_ticker(app: AppHandle) {
    std::thread::spawn(move || {
        let last = Mutex::new(String::new());
        loop {
            std::thread::sleep(StdDuration::from_millis(1000));
            tick(&app, &last);
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::NaiveDate;

    fn ms(y: i32, m: u32, d: u32, h: u32, mi: u32) -> i64 {
        let n = NaiveDate::from_ymd_opt(y, m, d).unwrap().and_hms_opt(h, mi, 0).unwrap();
        Local.from_local_datetime(&n).earliest().unwrap().timestamp_millis()
    }

    #[test]
    fn daily_skips_to_future() {
        let due = ms(2026, 11, 10, 9, 0);
        let now = ms(2026, 11, 16, 10, 0);
        assert_eq!(advance(due, "daily", now), ms(2026, 11, 17, 9, 0));
    }

    #[test]
    fn weekdays_skip_weekend() {
        // Fri 20 Nov 2026 -> Mon 23 Nov
        let due = ms(2026, 11, 20, 9, 0);
        let now = ms(2026, 11, 20, 9, 30);
        assert_eq!(advance(due, "weekdays", now), ms(2026, 11, 23, 9, 0));
    }

    #[test]
    fn weekly_and_monthly() {
        let due = ms(2026, 11, 16, 9, 0);
        assert_eq!(advance(due, "weekly", due + 1000), ms(2026, 11, 23, 9, 0));
        let jan31 = ms(2027, 1, 31, 9, 0);
        assert_eq!(advance(jan31, "monthly", jan31 + 1000), ms(2027, 2, 28, 9, 0));
        // day-of-month is kept relative to the original, so March is back on the 31st
        assert_eq!(advance(jan31, "monthly", ms(2027, 3, 1, 0, 0)), ms(2027, 3, 31, 9, 0));
    }

    #[test]
    fn clock_format() {
        assert_eq!(fmt_clock(65_000), "1:05");
        assert_eq!(fmt_clock(3_661_000), "1:01:01");
        assert_eq!(fmt_clock(-5), "0:00");
    }
}
