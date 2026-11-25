//! The scheduler: reminders that fire on time even when the module that set them isn't open, the main window is
//! closed to the tray, or the module was unloaded for being idle.
//!
//! * Jobs belong to ONE module (they are keyed by the caller's id, never by anything the module sends) and are saved in
//!   `data/<id>/.core/schedule.json`, outside the folder `ok.files` can reach.
//! * One ticker thread sleeps until the next due time (and wakes at most every 30 s to notice a PC that slept). It never
//!   polls every second.
//! * When a job is due the core shows ITS OWN alert window. The text is plain text only (see `clean_text`).
//! * Snooze is handled here; action buttons wake the module (its open page, or a hidden one) with `schedule.action`.
//! * Jobs that came due while OfficeKit wasn't running (or the PC slept) are shown once, grouped.

use std::{
    collections::{HashMap, HashSet},
    fs,
    path::{Path, PathBuf},
    time::{Duration as StdDuration, SystemTime, UNIX_EPOCH},
};

use chrono::{Datelike, Duration, Local, Months, NaiveDateTime, TimeZone, Weekday};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use tauri::{AppHandle, Emitter, LogicalSize, Manager, PhysicalPosition, WebviewUrl, WebviewWindowBuilder};

use crate::{
    host,
    state::{lock, Core},
    store::{self, cerr, CallRes},
};

pub fn now_ms() -> i64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_millis() as i64).unwrap_or(0)
}

/// A job that came due more than this long ago is "missed" (the PC slept, or OfficeKit wasn't running).
pub const MISSED_GRACE_MS: i64 = 60_000;
pub const MAX_JOBS_PER_MODULE: usize = 500;
/// The longest the ticker sleeps. It only exists to notice a PC that slept; it is NOT a per-second poll.
const MAX_SLEEP_MS: i64 = 30_000;
const MAX_ALERTS: usize = 30;

// ---------------------------------------------------------------- repeat maths (calendar maths in local time)

/// Turns instants into local calendar time and back. The real one uses Windows' time zone; tests use a fake one with a DST gap.
pub trait Clock {
    fn naive(&self, ms: i64) -> Option<NaiveDateTime>;
    fn instant(&self, n: NaiveDateTime) -> Option<i64>;
}

pub struct LocalClock;
impl Clock for LocalClock {
    fn naive(&self, ms: i64) -> Option<NaiveDateTime> {
        Local.timestamp_millis_opt(ms).single().map(|d| d.naive_local())
    }
    fn instant(&self, n: NaiveDateTime) -> Option<i64> {
        // a time that doesn't exist (clocks went forward) happens an hour later instead of being skipped
        Local
            .from_local_datetime(&n)
            .earliest()
            .or_else(|| Local.from_local_datetime(&(n + Duration::hours(1))).earliest())
            .map(|l| l.timestamp_millis())
    }
}

pub const REPEATS: [&str; 6] = ["none", "daily", "weekdays", "weekly", "monthly", "yearly"];

/// The first occurrence strictly after `now` of a repeating job that started at `anchor` (ms since 1970).
/// Always counted from the ORIGINAL time, so "monthly on the 31st" is the 28th in February and the 31st again in March,
/// and "daily at 02:30" comes back to 02:30 after a clock change. Returns None for `none` or when the date can't be worked out.
pub fn advance_with(clock: &dyn Clock, anchor: i64, repeat: &str, now: i64) -> Option<i64> {
    if !["daily", "weekdays", "weekly", "monthly", "yearly"].contains(&repeat) {
        return None;
    }
    let base = clock.naive(anchor)?;
    let now_n = clock.naive(now).unwrap_or(base);
    let days = (now_n - base).num_days().max(0);
    for step in 0..6000i64 {
        let cand = match repeat {
            "daily" | "weekdays" => {
                let d = (days - 1).max(1) + step;
                let c = base + Duration::days(d);
                if repeat == "weekdays" && matches!(c.weekday(), Weekday::Sat | Weekday::Sun) {
                    continue;
                }
                c
            }
            "weekly" => base + Duration::days(7 * (((days / 7) - 1).max(1) + step)),
            "monthly" => {
                let k = ((days / 31) - 1).max(1) + step;
                base.checked_add_months(Months::new(u32::try_from(k).ok()?))?
            }
            _ => {
                let k = ((days / 366) - 1).max(1) + step;
                base.checked_add_months(Months::new(u32::try_from(k * 12).ok()?))?
            }
        };
        if let Some(t) = clock.instant(cand) {
            if t > now {
                return Some(t);
            }
        }
    }
    None
}

#[cfg(test)]
pub fn advance(anchor: i64, repeat: &str, now: i64) -> i64 {
    advance_with(&LocalClock, anchor, repeat, now).unwrap_or(now + 86_400_000)
}

// ---------------------------------------------------------------- jobs

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct Action {
    pub id: String,
    pub label: String,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Job {
    pub id: String,
    /// The current occurrence, ms since 1970.
    pub at: i64,
    /// The first time it was set (repeats are counted from here).
    #[serde(default)]
    pub anchor: i64,
    #[serde(default = "none")]
    pub repeat: String,
    pub title: String,
    #[serde(default)]
    pub body: String,
    #[serde(default)]
    pub actions: Vec<Action>,
    #[serde(default)]
    pub snooze: Vec<u32>,
    /// Set while the user has snoozed the alert: the job is next due then (the repeat is untouched).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub snoozed: Option<i64>,
}

fn none() -> String {
    "none".into()
}

impl Job {
    pub fn due(&self) -> i64 {
        self.snoozed.unwrap_or(self.at)
    }
}

/// Plain text only. Control characters (except a newline), HTML-looking tags aren't removed (they are shown as the
/// characters they are, because the alert window draws text, never HTML), and text that would reorder what you read
/// (right-to-left overrides) is dropped. Cut to `max` characters.
pub fn clean_text(s: &str, max: usize, keep_newlines: bool) -> String {
    let mut out: String = s
        .chars()
        .map(|c| if c == '\t' || (c == '\n' && !keep_newlines) { ' ' } else { c })
        .filter(|c| {
            let bidi = matches!(*c, '\u{202A}'..='\u{202E}' | '\u{2066}'..='\u{2069}' | '\u{200E}' | '\u{200F}' | '\u{061C}');
            !bidi && (!c.is_control() || (keep_newlines && *c == '\n'))
        })
        .take(max)
        .collect();
    if !keep_newlines {
        out = out.split_whitespace().collect::<Vec<_>>().join(" ");
    }
    out.trim().to_string()
}

fn valid_ident(s: &str, max: usize) -> bool {
    (1..=max).contains(&s.len()) && s.bytes().all(|b| b.is_ascii_alphanumeric() || b"._:-".contains(&b))
}

/// Check what a module asked for and turn it into a job (or a plain-English error).
pub fn job_from_args(args: &Value, now: i64) -> CallRes<Job> {
    let bad = |m: &str| cerr("bad-args", m.to_string());
    let id = args.get("id").and_then(|v| v.as_str()).ok_or_else(|| bad("A job needs an id (text)."))?;
    if !valid_ident(id, 64) {
        return Err(bad("A job id is 1 to 64 letters, digits, “.”, “-”, “_” or “:”."));
    }
    let at = args.get("at").and_then(|v| v.as_f64()).filter(|t| t.is_finite()).ok_or_else(|| bad("“at” must be a time in milliseconds since 1970."))?;
    if !(0.0..=4_102_444_800_000.0).contains(&at) {
        return Err(bad("“at” is outside the years OfficeKit can schedule."));
    }
    let at = at as i64;
    let repeat = args.get("repeat").and_then(|v| v.as_str()).unwrap_or("none");
    if !REPEATS.contains(&repeat) {
        return Err(bad("“repeat” must be none, daily, weekdays, weekly, monthly or yearly."));
    }
    let title = clean_text(args.get("title").and_then(|v| v.as_str()).unwrap_or(""), 200, false);
    if title.is_empty() {
        return Err(bad("An alert needs a title."));
    }
    let body = clean_text(args.get("body").and_then(|v| v.as_str()).unwrap_or(""), 1000, true);
    let mut actions = vec![];
    if let Some(a) = args.get("actions") {
        let arr = a.as_array().ok_or_else(|| bad("“actions” must be a list."))?;
        if arr.len() > 3 {
            return Err(bad("An alert can have at most 3 action buttons."));
        }
        for x in arr {
            let aid = x.get("id").and_then(|v| v.as_str()).unwrap_or("");
            let label = clean_text(x.get("label").and_then(|v| v.as_str()).unwrap_or(""), 24, false);
            if !valid_ident(aid, 32) || label.is_empty() || ["snooze", "dismiss"].contains(&aid) || actions.iter().any(|y: &Action| y.id == aid) {
                return Err(bad("Each action needs its own id and a short label."));
            }
            actions.push(Action { id: aid.to_string(), label });
        }
    }
    let mut snooze = vec![];
    if let Some(a) = args.get("snooze") {
        let arr = a.as_array().ok_or_else(|| bad("“snooze” must be a list of minutes."))?;
        if arr.len() > 4 {
            return Err(bad("An alert can offer at most 4 snooze times."));
        }
        for x in arr {
            let m = x.as_u64().filter(|m| (1..=1440).contains(m)).ok_or_else(|| bad("Snooze times are whole minutes from 1 to 1440."))?;
            snooze.push(m as u32);
        }
    }
    let _ = now;
    // an optional "anchor": the original time repeats are counted from (a module that moves a repeating job on by hand keeps it)
    let anchor = match args.get("anchor") {
        None | Some(Value::Null) => at,
        Some(v) => {
            let a = v.as_f64().filter(|a| a.is_finite() && (0.0..=4_102_444_800_000.0).contains(a)).ok_or_else(|| bad("“anchor” must be a time in milliseconds since 1970."))?;
            a as i64
        }
    };
    Ok(Job { id: id.to_string(), at, anchor, repeat: repeat.to_string(), title, body, actions, snooze, snoozed: None })
}

// ---------------------------------------------------------------- state

#[derive(Serialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct MissedRow {
    pub module_name: String,
    pub title: String,
    pub at: i64,
}

#[derive(Serialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct AlertView {
    pub id: u64,
    pub module: String,
    pub module_name: String,
    pub icon: Option<String>,
    pub title: String,
    pub body: String,
    pub at: i64,
    pub actions: Vec<Action>,
    pub snooze: Vec<u32>,
    /// A grouped "you missed N" alert lists what was missed here.
    pub missed: Vec<MissedRow>,
}

#[derive(Clone, Debug)]
pub struct AlertEntry {
    pub view: AlertView,
    /// (module, job id) of every job this alert stands for
    pub members: Vec<(String, String)>,
}

#[derive(Default)]
pub struct Sched {
    pub jobs: HashMap<String, Vec<Job>>,
    pub alerts: Vec<AlertEntry>,
    pub next_id: u64,
    /// bumped on every change so the ticker never sleeps through one
    pub gen: u64,
    /// bumped each time the alert window is hidden, so a stale "close it in a minute" timer does nothing
    pub window_gen: u64,
}

pub fn jobs_file(root: &Path, module: &str) -> PathBuf {
    root.join("data").join(module).join(".core").join("schedule.json")
}

pub fn load_all(core: &Core) {
    let data = core.root.join("data");
    let Ok(rd) = fs::read_dir(&data) else { return };
    let mut s = lock(&core.sched);
    for e in rd.flatten() {
        let id = e.file_name().to_string_lossy().to_string();
        if !crate::manifest::valid_id(&id) {
            continue;
        }
        if let Some(text) = store::read_text(&jobs_file(&core.root, &id)) {
            if let Ok(mut jobs) = serde_json::from_str::<Vec<Job>>(&text) {
                for j in &mut jobs {
                    if j.anchor == 0 {
                        j.anchor = j.at;
                    }
                }
                jobs.truncate(MAX_JOBS_PER_MODULE);
                if !jobs.is_empty() {
                    s.jobs.insert(id, jobs);
                }
            }
        }
    }
    s.gen += 1;
}

fn persist(core: &Core, s: &Sched, module: &str) {
    let path = jobs_file(&core.root, module);
    match s.jobs.get(module) {
        Some(j) if !j.is_empty() => {
            if let Ok(b) = serde_json::to_vec_pretty(j) {
                let _ = store::atomic_write(&path, &b);
            }
        }
        _ => {
            let _ = fs::remove_file(&path);
        }
    }
}

fn bump(core: &Core, s: &mut Sched) {
    s.gen += 1;
    core.sched_cv.notify_all();
}

/// Wake the ticker (for example a module was switched on or off).
pub fn poke(core: &Core) {
    let mut s = lock(&core.sched);
    bump(core, &mut s);
}

// ---------------------------------------------------------------- the calls (`ok.schedule.*`)

pub fn set(app: &AppHandle, core: &Core, module: &str, job: Job) -> CallRes<()> {
    {
        let mut s = lock(&core.sched);
        let list = s.jobs.entry(module.to_string()).or_default();
        match list.iter_mut().find(|j| j.id == job.id) {
            Some(x) => *x = job.clone(),
            None => {
                if list.len() >= MAX_JOBS_PER_MODULE {
                    return Err(cerr("too-many", format!("A module can have at most {MAX_JOBS_PER_MODULE} scheduled alerts.")));
                }
                list.push(job.clone());
            }
        }
        // replacing a job also withdraws an alert that is showing for the old version of it
        s.alerts.retain(|a| !(a.members.len() == 1 && a.members[0] == (module.to_string(), job.id.clone())));
        persist(core, &s, module);
        bump(core, &mut s);
    }
    alerts_changed(app);
    Ok(())
}

pub fn cancel(app: &AppHandle, core: &Core, module: &str, id: &str) {
    {
        let mut s = lock(&core.sched);
        if let Some(l) = s.jobs.get_mut(module) {
            l.retain(|j| j.id != id);
        }
        s.alerts.retain(|a| !(a.members.len() == 1 && a.members[0] == (module.to_string(), id.to_string())));
        persist(core, &s, module);
        bump(core, &mut s);
    }
    alerts_changed(app);
}

pub fn list(core: &Core, module: &str) -> Vec<Job> {
    lock(&core.sched).jobs.get(module).cloned().unwrap_or_default()
}

// ---------------------------------------------------------------- deciding what is due (pure, so it can be tested)

pub type Key = (String, String);

/// Which jobs to show now, which to show grouped as missed, and when to look again (ms since 1970).
pub fn plan(jobs: &HashMap<String, Vec<Job>>, active: &HashSet<String>, showing: &HashSet<Key>, now: i64) -> (Vec<Key>, Vec<Key>, Option<i64>) {
    let (mut fire, mut missed, mut next) = (vec![], vec![], None::<i64>);
    let mut mods: Vec<&String> = jobs.keys().collect();
    mods.sort();
    for m in mods {
        if !active.contains(m) {
            continue; // disabled or unapproved modules don't fire; their jobs wait
        }
        for j in &jobs[m] {
            let key = (m.clone(), j.id.clone());
            if showing.contains(&key) {
                continue;
            }
            let due = j.due();
            if due <= now {
                if now - due > MISSED_GRACE_MS {
                    missed.push(key);
                } else {
                    fire.push(key);
                }
            } else {
                next = Some(next.map_or(due, |n: i64| n.min(due)));
            }
        }
    }
    (fire, missed, next)
}

pub fn missed_title(n: usize) -> String {
    if n == 1 { "You missed 1 reminder".into() } else { format!("You missed {n} reminders") }
}

/// What happens to a job once its alert has been answered (an action or Dismiss). Returns false when the job is finished.
pub fn after_answer(j: &mut Job, now: i64) -> bool {
    j.snoozed = None;
    if j.repeat == "none" {
        return false;
    }
    match advance_with(&LocalClock, j.anchor, &j.repeat, now) {
        Some(t) => {
            j.at = t;
            true
        }
        None => false,
    }
}

// ---------------------------------------------------------------- the ticker

fn active_modules(core: &Core) -> HashSet<String> {
    let ids: Vec<String> = lock(&core.mods).iter().map(|m| m.id.clone()).collect();
    ids.into_iter().filter(|id| core.active_manifest(id).is_some()).collect()
}

fn module_face(core: &Core, id: &str) -> (String, Option<String>) {
    match core.module(id).and_then(|r| r.manifest.clone().map(|m| (r.dir.clone(), m))) {
        Some((dir, m)) => (m.name.clone(), m.icon.as_ref().and_then(|i| core.icon_data(&dir, i))),
        None => (id.to_string(), None),
    }
}

/// One pass: show what is due. Returns how long to sleep (ms) and the change counter seen before looking.
fn tick(app: &AppHandle) -> (i64, u64) {
    let core = app.state::<Core>();
    let active = active_modules(&core);
    let now = now_ms();
    let (gen_seen, fire, missed, next) = {
        let s = lock(&core.sched);
        // alerts of modules that were switched off disappear with them
        let showing: HashSet<Key> = s.alerts.iter().flat_map(|a| a.members.iter().cloned()).collect();
        let (f, m, n) = plan(&s.jobs, &active, &showing, now);
        (s.gen, f, m, n)
    };
    let mut new_alerts: Vec<AlertEntry> = vec![];
    {
        let s = lock(&core.sched);
        for (module, id) in &fire {
            let Some(job) = s.jobs.get(module).and_then(|l| l.iter().find(|j| &j.id == id)) else { continue };
            let (name, icon) = module_face(&core, module);
            new_alerts.push(AlertEntry {
                view: AlertView { id: 0, module: module.clone(), module_name: name, icon, title: job.title.clone(), body: job.body.clone(), at: job.due(), actions: job.actions.clone(), snooze: job.snooze.clone(), missed: vec![] },
                members: vec![(module.clone(), id.clone())],
            });
        }
        if !missed.is_empty() {
            let rows: Vec<MissedRow> = missed
                .iter()
                .filter_map(|(m, id)| {
                    let j = s.jobs.get(m)?.iter().find(|j| &j.id == id)?;
                    Some(MissedRow { module_name: module_face(&core, m).0, title: j.title.clone(), at: j.due() })
                })
                .collect();
            new_alerts.push(AlertEntry {
                view: AlertView { id: 0, module: String::new(), module_name: "OfficeKit".into(), icon: None, title: missed_title(rows.len()), body: String::new(), at: now, actions: vec![], snooze: vec![], missed: rows },
                members: missed.clone(),
            });
        }
    }
    if !new_alerts.is_empty() {
        {
            let mut s = lock(&core.sched);
            for mut a in new_alerts.clone() {
                // it may have been answered or replaced while we were looking
                if a.members.iter().any(|k| s.alerts.iter().any(|x| x.members.contains(k))) {
                    continue;
                }
                s.next_id += 1;
                a.view.id = s.next_id;
                s.alerts.push(a);
            }
            let over = s.alerts.len().saturating_sub(MAX_ALERTS);
            s.alerts.drain(..over);
        }
        core.log(&format!("ALERT-FIRE {} alerts at epoch {}", new_alerts.len(), now_ms()));
        show_alerts(app);
        for a in &new_alerts {
            for (m, id) in a.members.iter().filter(|_| a.view.missed.is_empty()) {
                host::send_to_module(app, m, "schedule.fired", json!({ "jobId": id }));
            }
            if !core.autotest {
                use tauri_plugin_notification::NotificationExt;
                let (t, b) = if a.view.missed.is_empty() { (a.view.title.clone(), if a.view.body.is_empty() { a.view.module_name.clone() } else { a.view.body.clone() }) } else { (a.view.title.clone(), a.view.missed.iter().take(3).map(|r| r.title.clone()).collect::<Vec<_>>().join(", ")) };
                let _ = app.notification().builder().title(t).body(b.chars().take(200).collect::<String>()).show();
            }
        }
    }
    // when to look again
    let wait = match next {
        Some(t) => {
            let until = t - now_ms();
            if until <= 4000 {
                // get the alert window ready a moment before it is needed, so it appears at once
                let a = app.clone();
                std::thread::spawn(move || {
                    let _ = ensure_alert_window(&a);
                });
                until.max(1)
            } else {
                (until - 3500).min(MAX_SLEEP_MS)
            }
        }
        None => MAX_SLEEP_MS,
    };
    (wait.clamp(1, MAX_SLEEP_MS), gen_seen)
}

pub fn start(app: AppHandle) {
    std::thread::spawn(move || loop {
        let (wait, gen) = tick(&app);
        let core = app.state::<Core>();
        let g = lock(&core.sched);
        if g.gen != gen {
            continue;
        }
        let _ = core.sched_cv.wait_timeout(g, StdDuration::from_millis(wait as u64));
    });
}

// ---------------------------------------------------------------- answering an alert

/// The user pressed a button on an alert: `kind` is "action" (arg = action id), "snooze" (arg = minutes) or "dismiss".
pub fn answer(app: &AppHandle, alert_id: u64, kind: &str, arg: &str) -> Result<(), String> {
    let core = app.state::<Core>();
    let now = now_ms();
    let entry = {
        let mut s = lock(&core.sched);
        let Some(pos) = s.alerts.iter().position(|a| a.view.id == alert_id) else { return Ok(()) };
        s.alerts.remove(pos)
    };
    let single = entry.view.missed.is_empty();
    let mut deliver: Option<(String, String, String)> = None;
    {
        let mut s = lock(&core.sched);
        for (module, id) in &entry.members {
            let Some(list) = s.jobs.get_mut(module) else { continue };
            let Some(pos) = list.iter().position(|j| &j.id == id) else { continue };
            if single && kind == "snooze" {
                let mins = arg.parse::<i64>().unwrap_or(10).clamp(1, 1440);
                if list[pos].snooze.contains(&(mins as u32)) {
                    list[pos].snoozed = Some(now + mins * 60_000);
                    continue;
                }
            }
            if single && kind == "action" && list[pos].actions.iter().any(|a| a.id == arg) {
                deliver = Some((module.clone(), id.clone(), arg.to_string()));
            }
            if !after_answer(&mut list[pos], now) {
                list.remove(pos);
            }
        }
        let mods: HashSet<&String> = entry.members.iter().map(|(m, _)| m).collect();
        for m in mods {
            persist(&core, &s, m);
        }
        bump(&core, &mut s);
    }
    core.log(&format!("ALERT-ANSWER {kind} {arg} {:.1} epoch {}", core.start.elapsed().as_secs_f64() * 1000.0, now_ms()));
    if let Some((module, job, action)) = deliver {
        deliver_action(app, &module, &job, &action);
    } else if !single {
        for (m, id) in &entry.members {
            let next = list(&core, m).iter().find(|j| &j.id == id).map(|j| j.at);
            host::send_to_module(app, m, "schedule.fired", json!({ "jobId": id, "missed": true, "next": next }));
        }
    }
    alerts_changed(app);
    Ok(())
}

/// Tell a module its action button was pressed. If the module has a page open it goes there; otherwise a hidden page starts.
pub fn deliver_action(app: &AppHandle, module: &str, job_id: &str, action_id: &str) {
    let core = app.state::<Core>();
    let payload = json!({ "jobId": job_id, "actionId": action_id });
    let open_page = lock(&core.host).views.iter().any(|(_, v)| v.module == module && v.kind == host::Kind::Page);
    if open_page {
        host::send_to_module_pages(app, module, "schedule.action", payload);
    } else if let Err(e) = host::run_headless_event(app, module, "schedule.action", payload) {
        core.log(&format!("schedule.action for {module} failed: {e}"));
    }
}

// ---------------------------------------------------------------- the alert window (drawn by the core, never by a module)

pub fn alert_views(core: &Core) -> Vec<AlertView> {
    lock(&core.sched).alerts.iter().map(|a| a.view.clone()).collect()
}

pub fn ensure_alert_window(app: &AppHandle) -> Result<(), String> {
    if app.get_window("alert").is_some() {
        return Ok(());
    }
    let w = WebviewWindowBuilder::new(app, "alert", WebviewUrl::App("index.html?view=alert".into()))
        .title("OfficeKit reminder")
        .inner_size(380.0, 140.0)
        .decorations(false)
        .always_on_top(true)
        .skip_taskbar(true)
        .resizable(false)
        .visible(false)
        .focused(false)
        .focusable(false)
        .build()
        .map_err(|e| format!("Couldn't create the alert window: {e}"))?;
    let _ = w;
    Ok(())
}

/// Put the alert window in the corner nearest the tray (bottom right of the usable screen area), sized to its content.
pub fn place_alert(app: &AppHandle, height: f64) {
    let Some(win) = app.get_window("alert") else { return };
    let h = height.clamp(80.0, 620.0);
    let w = 380.0;
    let _ = win.set_size(LogicalSize::new(w, h));
    let mon = app.primary_monitor().ok().flatten();
    if let Some(m) = mon {
        let s = m.scale_factor();
        let wa = m.work_area();
        let (pw, ph) = ((w * s) as i32, (h * s) as i32);
        let x = wa.position.x + wa.size.width as i32 - pw - (16.0 * s) as i32;
        let y = wa.position.y + wa.size.height as i32 - ph - (16.0 * s) as i32;
        let _ = win.set_position(PhysicalPosition::new(x, y));
    }
}

fn show_alerts(app: &AppHandle) {
    let a = app.clone();
    std::thread::spawn(move || {
        let core = a.state::<Core>();
        if ensure_alert_window(&a).is_err() {
            return;
        }
        place_alert(&a, 140.0 + 80.0 * alert_views(&core).len().min(4) as f64);
        if let Some(w) = a.get_window("alert") {
            let _ = w.show();
        }
        core.log(&format!("ALERT-SHOWN {:.1} epoch {}", core.start.elapsed().as_secs_f64() * 1000.0, now_ms()));
        alerts_changed(&a);
    });
}

/// Send the current list to the alert window; hide it (and free it a minute later) when there is nothing left to answer.
pub fn alerts_changed(app: &AppHandle) {
    let core = app.state::<Core>();
    let views = alert_views(&core);
    let _ = app.emit_to("alert", "alerts-changed", &views);
    if views.is_empty() {
        if let Some(w) = app.get_window("alert") {
            let _ = w.hide();
            let gen = {
                let mut s = lock(&core.sched);
                s.window_gen += 1;
                s.window_gen
            };
            let a = app.clone();
            std::thread::spawn(move || {
                std::thread::sleep(StdDuration::from_secs(60));
                let core = a.state::<Core>();
                let (still, soon) = {
                    let s = lock(&core.sched);
                    (s.window_gen == gen && s.alerts.is_empty(), s.jobs.values().flatten().any(|j| j.due() - now_ms() < 15_000))
                };
                if still && !soon {
                    if let Some(w) = a.get_window("alert") {
                        let _ = w.destroy();
                    }
                }
            });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::NaiveDate;

    fn ms(y: i32, m: u32, d: u32, h: u32, mi: u32) -> i64 {
        let n = NaiveDate::from_ymd_opt(y, m, d).unwrap().and_hms_opt(h, mi, 0).unwrap();
        LocalClock.instant(n).unwrap()
    }

    /// A made-up zone for testing clock changes: UTC+1 normally, UTC+2 in summer, switching at 02:00 on 2027-03-28
    /// (02:00-02:59 doesn't exist) and back at 03:00 on 2027-10-31 (02:00-02:59 happens twice).
    struct Dst;
    impl Dst {
        fn spring() -> NaiveDateTime {
            NaiveDate::from_ymd_opt(2027, 3, 28).unwrap().and_hms_opt(2, 0, 0).unwrap()
        }
    }
    impl Clock for Dst {
        fn naive(&self, t: i64) -> Option<NaiveDateTime> {
            let utc = chrono::DateTime::from_timestamp_millis(t)?.naive_utc();
            let switch_utc = Self::spring() - Duration::hours(1);
            let back_utc = NaiveDate::from_ymd_opt(2027, 10, 31).unwrap().and_hms_opt(1, 0, 0).unwrap();
            Some(if utc >= switch_utc && utc < back_utc { utc + Duration::hours(2) } else { utc + Duration::hours(1) })
        }
        fn instant(&self, n: NaiveDateTime) -> Option<i64> {
            let gap_end = Self::spring() + Duration::hours(1);
            let shifted = if n >= Self::spring() && n < gap_end { n + Duration::hours(1) } else { n };
            let summer = shifted >= gap_end && shifted < NaiveDate::from_ymd_opt(2027, 10, 31).unwrap().and_hms_opt(3, 0, 0).unwrap();
            let off = if summer { 2 } else { 1 };
            Some((shifted - Duration::hours(off)).and_utc().timestamp_millis())
        }
    }

    #[test]
    fn daily_goes_to_the_next_future_time() {
        let at = ms(2026, 11, 10, 9, 0);
        assert_eq!(advance(at, "daily", ms(2026, 11, 16, 10, 0)), ms(2026, 11, 17, 9, 0));
        assert_eq!(advance(at, "daily", ms(2026, 11, 16, 8, 59)), ms(2026, 11, 16, 9, 0));
        // exactly at the time counts as "already happened"
        assert_eq!(advance(at, "daily", ms(2026, 11, 16, 9, 0)), ms(2026, 11, 17, 9, 0));
    }

    #[test]
    fn weekdays_skip_the_weekend() {
        let fri = ms(2026, 11, 20, 9, 0);
        assert_eq!(advance(fri, "weekdays", ms(2026, 11, 20, 9, 30)), ms(2026, 11, 23, 9, 0));
        assert_eq!(advance(fri, "weekdays", ms(2026, 11, 21, 12, 0)), ms(2026, 11, 23, 9, 0));
        assert_eq!(advance(fri, "weekdays", ms(2026, 11, 23, 9, 1)), ms(2026, 11, 24, 9, 0));
    }

    #[test]
    fn weekly_monthly_yearly() {
        let mon = ms(2026, 11, 16, 9, 0);
        assert_eq!(advance(mon, "weekly", mon + 1000), ms(2026, 11, 23, 9, 0));
        assert_eq!(advance(mon, "weekly", ms(2026, 12, 1, 0, 0)), ms(2026, 12, 7, 9, 0));
        let jan31 = ms(2027, 1, 31, 9, 0);
        assert_eq!(advance(jan31, "monthly", jan31 + 1000), ms(2027, 2, 28, 9, 0));
        // counted from the original day: March is back on the 31st, April is the 30th
        assert_eq!(advance(jan31, "monthly", ms(2027, 3, 1, 0, 0)), ms(2027, 3, 31, 9, 0));
        assert_eq!(advance(jan31, "monthly", ms(2027, 4, 1, 0, 0)), ms(2027, 4, 30, 9, 0));
        let y = ms(2026, 6, 15, 8, 30);
        assert_eq!(advance(y, "yearly", y + 1000), ms(2027, 6, 15, 8, 30));
    }

    #[test]
    fn leap_day_yearly_and_month_ends() {
        let feb29 = ms(2028, 2, 29, 12, 0);
        assert_eq!(advance(feb29, "yearly", feb29 + 1000), ms(2029, 2, 28, 12, 0));
        assert_eq!(advance(feb29, "yearly", ms(2029, 3, 1, 0, 0)), ms(2030, 2, 28, 12, 0));
        assert_eq!(advance(feb29, "yearly", ms(2031, 3, 1, 0, 0)), ms(2032, 2, 29, 12, 0));
        let dec31 = ms(2026, 12, 31, 23, 30);
        assert_eq!(advance(dec31, "daily", dec31 + 1000), ms(2027, 1, 1, 23, 30));
        assert_eq!(advance(dec31, "monthly", dec31 + 1000), ms(2027, 1, 31, 23, 30));
    }

    #[test]
    fn a_long_gap_is_skipped_in_one_go() {
        let at = ms(2016, 1, 5, 9, 0);
        let now = ms(2026, 11, 25, 12, 0);
        assert_eq!(advance(at, "daily", now), ms(2026, 11, 26, 9, 0));
        assert_eq!(advance(at, "weekly", now), ms(2026, 12, 1, 9, 0)); // 5 Jan 2016 was a Tuesday
        assert_eq!(advance(at, "monthly", now), ms(2026, 12, 5, 9, 0));
        assert_eq!(advance(at, "yearly", now), ms(2027, 1, 5, 9, 0));
    }

    #[test]
    fn none_does_not_repeat() {
        assert_eq!(advance_with(&LocalClock, 1000, "none", 5000), None);
        assert_eq!(advance_with(&LocalClock, 1000, "fortnightly", 5000), None);
    }

    #[test]
    fn clock_change_in_a_zone_with_daylight_saving() {
        let c = Dst;
        let at = c.instant(NaiveDate::from_ymd_opt(2027, 3, 26).unwrap().and_hms_opt(2, 30, 0).unwrap()).unwrap();
        // 27 March 02:30 is normal; 28 March 02:30 doesn't exist, so it happens at 03:30 that day, not skipped
        let d27 = advance_with(&c, at, "daily", at + 1000).unwrap();
        assert_eq!(c.naive(d27).unwrap(), NaiveDate::from_ymd_opt(2027, 3, 27).unwrap().and_hms_opt(2, 30, 0).unwrap());
        let d28 = advance_with(&c, at, "daily", d27 + 1000).unwrap();
        assert_eq!(c.naive(d28).unwrap(), NaiveDate::from_ymd_opt(2027, 3, 28).unwrap().and_hms_opt(3, 30, 0).unwrap());
        // the day after, it is back to 02:30 (counted from the original time, not from the shifted one)
        let d29 = advance_with(&c, at, "daily", d28 + 1000).unwrap();
        assert_eq!(c.naive(d29).unwrap(), NaiveDate::from_ymd_opt(2027, 3, 29).unwrap().and_hms_opt(2, 30, 0).unwrap());
        // and the gap between 28 and 29 March is 23 hours of real time, which is right
        assert_eq!(d29 - d28, 23 * 3_600_000);
        // a 09:00 job keeps its wall-clock time across the change (23 hours of real time on the way into summer)
        let nine = c.instant(NaiveDate::from_ymd_opt(2027, 3, 27).unwrap().and_hms_opt(9, 0, 0).unwrap()).unwrap();
        let next = advance_with(&c, nine, "daily", nine + 1000).unwrap();
        assert_eq!(next - nine, 23 * 3_600_000);
        assert_eq!(c.naive(next).unwrap().time(), chrono::NaiveTime::from_hms_opt(9, 0, 0).unwrap());
    }

    fn job(id: &str, at: i64, repeat: &str) -> Job {
        Job { id: id.into(), at, anchor: at, repeat: repeat.into(), title: id.into(), body: String::new(), actions: vec![], snooze: vec![], snoozed: None }
    }

    #[test]
    fn plan_fires_the_recent_groups_the_old_and_finds_the_next() {
        let now = 10_000_000;
        let mut jobs: HashMap<String, Vec<Job>> = HashMap::new();
        jobs.insert("rem".into(), vec![job("fresh", now - 5_000, "none"), job("old1", now - 600_000, "none"), job("old2", now - 3_600_000, "daily"), job("later", now + 90_000, "none"), job("sooner", now + 20_000, "none")]);
        jobs.insert("off".into(), vec![job("x", now - 1000, "none")]);
        let active: HashSet<String> = ["rem".to_string()].into();
        let (fire, missed, next) = plan(&jobs, &active, &HashSet::new(), now);
        assert_eq!(fire, vec![("rem".to_string(), "fresh".to_string())]);
        assert_eq!(missed.len(), 2);
        assert_eq!(next, Some(now + 20_000));
        // a job whose alert is already showing is not shown again
        let showing: HashSet<Key> = [("rem".to_string(), "fresh".to_string())].into();
        assert!(plan(&jobs, &active, &showing, now).0.is_empty());
        // switching the module on lets its waiting job through
        let all: HashSet<String> = ["rem".to_string(), "off".to_string()].into();
        assert_eq!(plan(&jobs, &all, &HashSet::new(), now).0.len(), 2);
        assert_eq!(missed_title(3), "You missed 3 reminders");
        assert_eq!(missed_title(1), "You missed 1 reminder");
    }

    #[test]
    fn a_snoozed_job_is_due_at_the_snooze_time_and_keeps_its_repeat() {
        let mut j = job("a", 1_000_000, "daily");
        j.snoozed = Some(1_600_000);
        assert_eq!(j.due(), 1_600_000);
        let mut jobs = HashMap::new();
        jobs.insert("m".to_string(), vec![j.clone()]);
        let active: HashSet<String> = ["m".to_string()].into();
        assert_eq!(plan(&jobs, &active, &HashSet::new(), 1_500_000).2, Some(1_600_000));
        assert!(after_answer(&mut j, 1_650_000));
        assert!(j.snoozed.is_none() && j.at > 1_650_000);
    }

    #[test]
    fn answering_finishes_one_shot_jobs_and_moves_repeating_ones() {
        let at = ms(2026, 11, 25, 9, 0);
        let mut once = job("once", at, "none");
        assert!(!after_answer(&mut once, at + 1000));
        let mut daily = job("daily", at, "daily");
        assert!(after_answer(&mut daily, at + 1000));
        assert_eq!(daily.at, ms(2026, 11, 26, 9, 0));
        assert_eq!(daily.anchor, at, "the original time is kept for later calculations");
    }

    #[test]
    fn jobs_survive_a_restart_and_stay_with_their_module() {
        let root = std::env::temp_dir().join(format!("ok2-sched-{}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        let core = Core::new(root.clone(), false, vec![]);
        {
            let mut s = lock(&core.sched);
            // the same id in two modules is two different jobs
            s.jobs.entry("reminders".into()).or_default().push(job("r1", 5000, "none"));
            s.jobs.entry("todo".into()).or_default().push(job("r1", 9000, "weekly"));
            persist(&core, &s, "reminders");
            persist(&core, &s, "todo");
        }
        assert!(jobs_file(&root, "reminders").is_file());
        assert!(!root.join("data").join("reminders").join("files").join(".core").exists(), "the schedule is not inside ok.files' folder");
        let again = Core::new(root.clone(), false, vec![]);
        load_all(&again);
        let s = lock(&again.sched);
        assert_eq!(s.jobs["reminders"][0].at, 5000);
        assert_eq!(s.jobs["todo"][0].at, 9000);
        assert_eq!(s.jobs["todo"][0].repeat, "weekly");
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn job_arguments_are_checked() {
        let ok = job_from_args(&json!({"id":"r-1","at":1_800_000_000_000i64,"title":"Call Ahmad","repeat":"weekly","actions":[{"id":"done","label":"Done"}],"snooze":[10,60]}), 0).unwrap();
        assert_eq!(ok.repeat, "weekly");
        assert_eq!(ok.snooze, vec![10, 60]);
        let err = |v: Value| job_from_args(&v, 0).is_err();
        assert!(err(json!({"id":"","at":1,"title":"x"})));
        assert!(err(json!({"id":"a b","at":1,"title":"x"})));
        assert!(err(json!({"id":"a","at":"soon","title":"x"})));
        assert!(err(json!({"id":"a","at":-5,"title":"x"})));
        assert!(err(json!({"id":"a","at":1,"title":"   "})));
        assert!(err(json!({"id":"a","at":1,"title":"x","repeat":"hourly"})));
        assert!(err(json!({"id":"a","at":1,"title":"x","actions":[{"id":"a","label":"1"},{"id":"b","label":"2"},{"id":"c","label":"3"},{"id":"d","label":"4"}]})));
        assert!(err(json!({"id":"a","at":1,"title":"x","actions":[{"id":"snooze","label":"Sneaky"}]})), "the core's own button ids are reserved");
        assert!(err(json!({"id":"a","at":1,"title":"x","snooze":[0]})));
        assert!(err(json!({"id":"a","at":1,"title":"x","snooze":[5,5,5,5,5]})));
    }

    #[test]
    fn alert_text_is_plain_and_limited() {
        let t = clean_text("<script>alert(1)</script>\u{202E}evil\u{0007}  \n x", 200, false);
        assert_eq!(t, "<script>alert(1)</script>evil x", "tags stay as visible characters (the window draws text only); control and direction characters go");
        assert_eq!(clean_text(&"a".repeat(500), 200, false).chars().count(), 200);
        assert_eq!(clean_text("line1\nline2\u{0000}", 100, true), "line1\nline2");
        assert_eq!(clean_text("line1\nline2", 100, false), "line1 line2");
    }
}
