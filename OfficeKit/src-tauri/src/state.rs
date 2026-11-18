use std::{
    collections::HashMap,
    path::PathBuf,
    sync::{atomic::AtomicBool, Mutex},
};

use crate::{
    files::IndexedFile,
    sched::{Reminder, Timer},
};

pub type Res<T> = Result<T, String>;

pub fn err<E: std::fmt::Display>(e: E) -> String {
    e.to_string()
}

pub struct AppState {
    pub data_dir: Mutex<PathBuf>,
    pub reminders: Mutex<Vec<Reminder>>,
    pub timers: Mutex<Vec<Timer>>,
    pub index: Mutex<Vec<IndexedFile>>,
    pub indexing: AtomicBool,
    pub hotkey_errors: Mutex<HashMap<String, String>>,
    pub close_to_tray: AtomicBool,
}

impl AppState {
    pub fn new(data_dir: PathBuf) -> Self {
        Self {
            data_dir: Mutex::new(data_dir),
            reminders: Mutex::new(Vec::new()),
            timers: Mutex::new(Vec::new()),
            index: Mutex::new(Vec::new()),
            indexing: AtomicBool::new(false),
            hotkey_errors: Mutex::new(HashMap::new()),
            close_to_tray: AtomicBool::new(true),
        }
    }

    pub fn dir(&self) -> PathBuf {
        self.data_dir.lock().map(|d| d.clone()).unwrap_or_default()
    }
}

/// Lock a mutex, recovering the data if another thread panicked while holding it.
pub fn lock<T>(m: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|p| p.into_inner())
}
