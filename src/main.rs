#![windows_subsystem = "windows"]
mod desktop;
mod memory;
mod motion;
mod release;
mod style;
mod theme;
mod tray;
mod ui;
mod update;
use egui::*;
use memory::{Meter, bytes};
use motion::Animated;
use std::{
    path::PathBuf,
    sync::mpsc,
    time::{Duration, Instant},
};
use theme::{Colors, symbol};
use winit::{
    raw_window_handle::{HasWindowHandle, RawWindowHandle},
    window::Window,
};

const URL: &str = "https://github.com/MEzombiOfficial1/Sift";
fn main() -> Result<(), Box<dyn std::error::Error>> {
    let command = match std::env::args().nth(1).as_deref() {
        Some("--clean") => 2,
        Some("--settings") => 3,
        _ => 0,
    };
    if !(memory::admin() && std::env::args().any(|a| a == "--elevated"))
        && !std::env::args().any(|a| a == "--relaunch")
        && tray::restore_existing(command)
    {
        return Ok(());
    }
    desktop::run()
}

#[derive(Clone, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(default)]
struct Prefs {
    updates: bool,
    light: bool,
    reduce: bool,
    tempo: f32,
    top: bool,
    close_tray: bool,
    min_tray: bool,
    confirm: bool,
    regions: [bool; 5],
    threshold: bool,
    limit: u32,
    timed: bool,
    minutes: u32,
    notify: bool,
    warn: u32,
    danger: u32,
    colors: [[u8; 3]; 3],
    shortcut: u8,
    interval: u32,
}
impl Default for Prefs {
    fn default() -> Self {
        Self {
            updates: true,
            light: false,
            reduce: false,
            tempo: 1.,
            top: false,
            close_tray: true,
            min_tray: true,
            confirm: true,
            regions: memory::DEFAULT,
            threshold: false,
            limit: 90,
            timed: false,
            minutes: 30,
            notify: true,
            warn: 75,
            danger: 90,
            colors: [[115, 226, 189], [251, 199, 101], [255, 129, 139]],
            shortcut: 0,
            interval: 1,
        }
    }
}
impl Prefs {
    fn file() -> PathBuf {
        PathBuf::from(std::env::var_os("LOCALAPPDATA").unwrap_or_default())
            .join("Sift/settings.json")
    }
    fn load() -> Self {
        let mut p: Self = std::fs::read(Self::file())
            .ok()
            .and_then(|b| serde_json::from_slice(&b).ok())
            .unwrap_or_default();
        p.limit = p.limit.clamp(50, 99);
        p.minutes = p.minutes.clamp(5, 1440);
        p.interval = p.interval.clamp(1, 10);
        p.tempo = p.tempo.clamp(0.5, 2.);
        p.warn = p.warn.clamp(1, 98);
        p.danger = p.danger.clamp(p.warn + 1, 100);
        if !p.shortcut.is_ascii_uppercase() {
            p.shortcut = 0
        }
        if p.regions[3] {
            p.regions[2] = false
        }
        p
    }
    fn save(&self) -> std::io::Result<()> {
        let f = Self::file();
        std::fs::create_dir_all(f.parent().unwrap())?;
        std::fs::write(f, serde_json::to_vec_pretty(self)?)
    }
    fn due(&self, load: f32, elapsed: Duration, armed: bool) -> bool {
        elapsed.as_secs() >= 300
            && ((self.threshold && armed && load >= self.limit as f32)
                || (self.timed && elapsed.as_secs() >= self.minutes as u64 * 60))
    }
}
enum Reply {
    Sample(Option<[Meter; 3]>),
    Done(String),
}
struct App {
    updater: update::Updater,
    p: Prefs,
    meters: [Meter; 3],
    tray: tray::Tray,
    next: Instant,
    rx: mpsc::Receiver<Reply>,
    tx: mpsc::Sender<Reply>,
    last: Instant,
    armed: bool,
    busy: bool,
    sample: mpsc::SyncSender<()>,
    admin: bool,
    startup: bool,
    hidden: bool,
    page: usize,
    confirm: bool,
    report: String,
    log: std::collections::VecDeque<String>,
    exit: bool,
}
impl App {
    fn new(ctx: &Context, w: &Window) -> Self {
        theme::fonts(ctx);
        let hwnd = match w.window_handle().map(|h| h.as_raw()) {
            Ok(RawWindowHandle::Win32(h)) => h.hwnd.get() as *mut _,
            _ => std::ptr::null_mut(),
        };
        let (tx, rx) = mpsc::channel();
        let (sample, requests) = mpsc::sync_channel(1);
        let publisher = tx.clone();
        let wake = ctx.clone();
        let _worker = std::thread::Builder::new()
            .name("counters".into())
            .spawn(move || {
                while requests.recv().is_ok() {
                    if publisher.send(Reply::Sample(memory::read())).is_err() {
                        break;
                    }
                    wake.request_repaint();
                }
            });
        let p = Prefs::load();
        let mut tray = tray::Tray::new(hwnd);
        let report = if !tray.shortcut(p.shortcut) {
            "Shortcut unavailable".into()
        } else {
            String::new()
        };
        if p.top {
            w.set_window_level(winit::window::WindowLevel::AlwaysOnTop)
        }
        let mut app = Self {
            updater: Default::default(),
            p,
            meters: [Meter::default(); 3],
            tray,
            rx,
            tx,
            next: Instant::now(),
            last: Instant::now(),
            armed: true,
            busy: false,
            sample,
            admin: memory::admin(),
            startup: tray::startup(),
            hidden: std::env::args().any(|a| a == "--tray"),
            page: if std::env::args().any(|a| a == "--settings") {
                1
            } else {
                0
            },
            confirm: false,
            report,
            log: Default::default(),
            exit: false,
        };
        if std::env::args().nth(1).as_deref() == Some("--clean") {
            app.request(ctx)
        }
        app
    }
    fn show(w: &Window) {
        w.set_visible(true);
        w.set_minimized(false);
        w.focus_window();
        w.request_redraw();
    }
    fn start(&mut self, ctx: &Context, auto: bool) {
        self.confirm = false;
        if self.busy {
            return;
        }
        let mut regions = if auto {
            memory::DEFAULT
        } else {
            self.p.regions
        };
        if !self.admin {
            regions[1..].fill(false)
        }
        if !regions.contains(&true) {
            self.report = "Select a region in Settings".into();
            return;
        }
        let send = self.tx.clone();
        let ctx = ctx.clone();
        self.busy = true;
        self.last = Instant::now();
        self.armed = false;
        if std::thread::Builder::new()
            .name("trim".into())
            .spawn(move || {
                let report = std::panic::catch_unwind(|| memory::clean(regions))
                    .unwrap_or_else(|_| "Cleanup interrupted".into());
                let _ = send.send(Reply::Done(report));
                ctx.request_repaint()
            })
            .is_err()
        {
            self.busy = false;
            self.report = "Could not start cleanup".into()
        }
    }
    fn request(&mut self, ctx: &Context) {
        if self.busy {
            return;
        }
        if !self.p.regions[0] && (!self.admin || !self.p.regions[1..].contains(&true)) {
            self.report = "Select a region in Settings".into();
            self.page = 1;
            return;
        }
        if self.p.confirm || (self.admin && self.p.regions[1..].contains(&true)) {
            self.confirm = true
        } else {
            self.start(ctx, false)
        }
    }
    fn tick(&mut self, ctx: &Context, w: &Window) -> bool {
        match tray::event() {
            1 => {
                if w.is_visible() == Some(true) && w.is_minimized() != Some(true) {
                    w.set_visible(false)
                } else {
                    Self::show(w)
                }
            }
            2 => {
                self.request(ctx);
                if self.confirm {
                    Self::show(w)
                }
            }
            3 => {
                self.page = 1;
                Self::show(w)
            }
            4 => {
                if let Some(root) = std::env::var_os("WINDIR") {
                    tray::launch(
                        &PathBuf::from(root)
                            .join("System32/taskmgr.exe")
                            .to_string_lossy(),
                        false,
                    );
                }
            }
            5 => return true,
            7 => Self::show(w),
            6 => {
                self.tray.added = false;
                self.next = Instant::now()
            }
            _ => {}
        }
        while let Ok(reply) = self.rx.try_recv() {
            match reply {
                Reply::Done(s) => {
                    self.busy = false;
                    if self.p.notify {
                        self.tray.notify(&s)
                    }
                    self.log.push_front(s.clone());
                    self.log.truncate(20);
                    self.report = s;
                    self.next = Instant::now()
                }
                Reply::Sample(result) => {
                    if let Some(meters) = result {
                        self.meters = meters;
                        self.tray.show(meters, &self.p);
                        if self.hidden && self.tray.added {
                            w.set_visible(false);
                            self.hidden = false
                        }
                        if !self.tray.added && w.is_visible() == Some(false) {
                            Self::show(w)
                        }
                        let load = meters[0].percent();
                        if load < self.p.limit as f32 - 3. {
                            self.armed = true
                        }
                        if !self.confirm && self.p.due(load, self.last.elapsed(), self.armed) {
                            self.start(ctx, true)
                        }
                    } else {
                        self.report = "Windows counters unavailable".into()
                    }
                }
            }
        }
        if Instant::now() >= self.next {
            self.next = Instant::now() + Duration::from_secs(self.p.interval as u64);
            if let Err(mpsc::TrySendError::Disconnected(_)) = self.sample.try_send(()) {
                self.report = "Counters unavailable".into()
            }
        }
        self.exit
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn opt_in() {
        assert!(!Prefs::default().due(100., Duration::from_secs(99999), true))
    }
    #[test]
    fn threshold_cooldown() {
        let p = Prefs {
            threshold: true,
            ..Default::default()
        };
        assert!(!p.due(96., Duration::from_secs(299), true));
        assert!(p.due(90., Duration::from_secs(300), true));
        assert!(!p.due(99., Duration::from_secs(600), false));
    }
    #[test]
    fn interval() {
        let p = Prefs {
            timed: true,
            ..Default::default()
        };
        assert!(!p.due(0., Duration::from_secs(1799), false));
        assert!(p.due(0., Duration::from_secs(1800), false));
    }
}
