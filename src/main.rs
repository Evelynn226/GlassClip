#![windows_subsystem = "windows"]
mod controls;
mod files;
mod input;
mod native;
mod paste;
mod store;
#[cfg(test)]
mod tests;
mod update;
mod view;
mod worker;

use anyhow::{Context, Result};
use gpui::{
    App, Bounds, Context as Cx, Div, FocusHandle, ImageFrame, KeyDownEvent, MouseButton,
    MouseDownEvent, MouseMoveEvent, MouseUpEvent, ObjectFit, RenderImage, Window,
    WindowBackgroundAppearance, WindowBounds, WindowOptions, div, img, prelude::*, px, rgb, rgba,
    size,
};
use raw_window_handle::{HasWindowHandle, RawWindowHandle};
use std::{
    path::Path,
    sync::{Arc, Mutex, mpsc},
    thread,
    time::{Duration, Instant},
};
use store::{Counts, Entry, Material, Query, Settings, Store};
use update::Status;
use view::*;
use windows_sys::Win32::UI::WindowsAndMessaging::*;
use worker::Job;

type Pic = Arc<RenderImage>;
fn picture(data: &[u8], max: u32) -> Result<Pic> {
    let mut src = image::load_from_memory(data)?;
    if src.width().max(src.height()) > max {
        src = src.thumbnail(max, max);
    }
    let (w, h) = (src.width(), src.height());
    let mut bytes = src.into_rgba8().into_raw();
    for p in bytes.as_chunks_mut::<4>().0 {
        p.swap(0, 2);
    }
    Ok(Arc::new(RenderImage::from_frames([ImageFrame::from_bgra(
        w,
        h,
        bytes,
        Duration::ZERO,
    )?])))
}

fn handle(w: &Window) -> isize {
    let RawWindowHandle::Win32(raw) = HasWindowHandle::window_handle(w).unwrap().as_raw() else {
        unreachable!()
    };
    raw.hwnd.get()
}

enum Action {
    Show(bool),
    Hide,
    Toggle,
    Quit,
    SaveSize,
    Capture(u32),
    Tick,
    Clock,
    Theme,
    Page(store::Page),
    Changed,
    Copied(Option<u64>, u32),
    Preview(Detail),
    Error(String),
    Update(Status),
}

#[derive(Default)]
struct Detail {
    id: i64,
    name: String,
    text: String,
    pic: Option<Pic>,
    wrap: usize,
    lines: Vec<std::ops::Range<usize>>,
}
#[derive(Clone, Copy)]
enum Confirm {
    Delete(i64),
    Prune,
}
struct Pending {
    id: i64,
    request: u64,
    seq: Option<u32>,
    paste: bool,
    until: Instant,
}
struct Panel {
    hwnd: isize,
    focus: FocusHandle,
    tx: async_channel::Sender<Action>,
    jobs: mpsc::Sender<Job>,
    worker: Option<thread::JoinHandle<()>>,
    store: Arc<Mutex<Store>>,
    prefs: Settings,
    backdrop: native::Backdrop,
    startup: bool,
    key: i32,
    recording: bool,
    pinned: bool,
    paused: bool,
    visible: bool,
    settings: bool,
    editor: input::Editor,
    limit: String,
    mb: String,
    ui: Ui,
    logo: Pic,
    items: Vec<Entry>,
    counts: Counts,
    more: bool,
    kind: String,
    search: String,
    token: u64,
    page_token: u64,
    copy_after_query: bool,
    debounce: Option<Instant>,
    selected: Option<usize>,
    detail: Option<Detail>,
    preview_id: Option<i64>,
    confirm: Option<Confirm>,
    pending: Option<Pending>,
    request: u64,
    update: Status,
    last_check: Option<Instant>,
    notice: Option<(String, Instant)>,
    warning: String,
}

impl Panel {
    fn note(&mut self, s: impl Into<String>) {
        self.notice = Some((s.into(), Instant::now() + Duration::from_millis(3500)));
    }
    fn schedule(&self) {
        let now = Instant::now();
        let deadline = [
            self.backdrop.next_check,
            self.debounce,
            self.pending
                .as_ref()
                .filter(|p| !p.paste && (p.until > now || p.seq.is_some()))
                .map(|p| p.until),
            self.notice.as_ref().map(|n| n.1),
            self.ui.tip_due,
        ]
        .into_iter()
        .flatten()
        .min();
        native::schedule(
            self.hwnd as _,
            deadline
                .filter(|_| self.visible)
                .map(|t| t.saturating_duration_since(now)),
        );
    }
    fn refresh_style(&mut self, w: &Window, reopen: bool) {
        self.backdrop.dark = native::dark(&self.backdrop.style.theme);
        if self.backdrop.apply(w, reopen) == "failed" {
            self.note("材质暂不可用，下次打开时重试")
        }
    }
    fn query(&mut self, more: bool) {
        self.debounce = None;
        if !more {
            self.selected = None;
            if !self.settings && self.detail.is_none() {
                self.ui.scroll = 0.;
            }
        }
        self.token += 1;
        self.more = false;
        let _ = self.jobs.send(Job::List(Query {
            kind: self.kind.clone(),
            search: self.search.clone(),
            offset: if more { self.items.len() } else { 0 },
            token: self.token,
        }));
    }
    fn check_updates(&mut self, manual: bool) {
        if matches!(self.update, Status::Checking)
            || (!manual
                && (!self.prefs.auto_update
                    || cfg!(feature = "preview")
                    || self
                        .last_check
                        .is_some_and(|t| t.elapsed() < Duration::from_secs(86400))))
        {
            return;
        }
        self.update = Status::Checking;
        self.last_check = Some(Instant::now());
        let tx = self.tx.clone();
        thread::spawn(move || {
            let result = update::check().unwrap_or_else(|e| Status::Failed(e.to_string()));
            let _ = tx.try_send(Action::Update(result));
        });
    }
    fn show(&mut self, settings: bool, w: &mut Window, cx: &mut Cx<Self>) {
        let reopening = !self.visible;
        let hwnd = self.hwnd as _;
        paste::before_activation(hwnd);
        self.pending = None;
        self.copy_after_query = false;
        self.visible = true;
        unsafe {
            ShowWindow(hwnd, SW_SHOW);
            SetForegroundWindow(hwnd);
        }
        w.focus(&self.focus, cx);
        self.refresh_style(w, reopening);
        if settings {
            self.open_settings(w);
        }
        if !self.settings && self.detail.is_none() && self.confirm.is_none() {
            self.edit("query");
            self.editor.anchor = 0;
            self.query(false);
        }
        if !self.warning.is_empty() {
            let note = std::mem::take(&mut self.warning);
            self.note(note);
        }
        w.refresh();
    }
    fn clear_items(&mut self, w: &mut Window) {
        for item in self.items.drain(..) {
            if let Some(pic) = item.pic {
                let _ = w.drop_image(pic);
            }
        }
    }
    fn clear_detail(&mut self, w: &mut Window) {
        if let Some(pic) = self.detail.take().and_then(|d| d.pic) {
            let _ = w.drop_image(pic);
        }
    }
    fn hide(&mut self, w: &mut Window) {
        self.pending = None;
        self.copy_after_query = false;
        self.preview_id = None;
        self.debounce = None;
        self.recording = false;
        self.visible = false;
        self.ui.drag = None;
        self.ui.tip_due = None;
        self.notice = None;
        paste::reset();
        unsafe {
            ShowWindow(self.hwnd as _, SW_HIDE);
        }
        self.backdrop.hide();
        self.token += 1;
        self.clear_items(w);
        self.clear_detail(w);
        self.confirm = None;
    }
    fn save_size(&self, w: &Window) {
        if self.visible && !w.is_maximized() && unsafe { IsIconic(self.hwnd as _) == 0 } {
            let v = w.viewport_size();
            let _ = self.jobs.send(Job::Size([
                f32::from(v.width) as f64,
                f32::from(v.height) as f64,
            ]));
        }
    }
    fn receive(&mut self, msg: Action, w: &mut Window, cx: &mut Cx<Self>) {
        let mut redraw = true;
        match msg {
            Action::Quit => {
                self.save_size(w);
                self.backdrop.clear(w);
                native::detach(self.hwnd as _, self.key);
                let _ = self.jobs.send(Job::Stop);
                if let Some(worker) = self.worker.take() {
                    let _ = worker.join();
                }
                w.remove_window();
                cx.quit();
                return;
            }
            Action::Hide => self.hide(w),
            Action::Show(settings) => self.show(settings, w, cx),
            Action::Toggle => {
                if self.visible && unsafe { GetForegroundWindow() as isize } == self.hwnd {
                    self.hide(w)
                } else {
                    self.show(false, w, cx)
                }
            }
            Action::SaveSize => self.save_size(w),
            Action::Capture(seq) => {
                if !self.paused {
                    let _ = self.jobs.send(Job::Capture(seq));
                }
                return;
            }
            Action::Theme => {
                if self.backdrop.style.theme == "system" {
                    self.refresh_style(w, false)
                }
            }
            Action::Clock => self.check_updates(false),
            Action::Tick => {
                let now = Instant::now();
                redraw = self.backdrop.poll(w).is_some();
                if self.notice.as_ref().is_some_and(|n| n.1 <= now) {
                    self.notice = None;
                    redraw = true
                }
                if self.ui.tip_due.is_some_and(|t| t <= now) {
                    self.ui.tip_due = None;
                    redraw = true;
                }
                if self.debounce.is_some_and(|t| t <= now) {
                    self.query(false)
                }
                if self
                    .pending
                    .as_ref()
                    .is_some_and(|p| p.until <= now && p.seq.is_some())
                {
                    self.finish_copy(w);
                    redraw = true;
                }
            }
            Action::Page(page) if page.token == self.token && self.visible => {
                self.counts = page.counts;
                if page.offset == 0 {
                    self.clear_items(w);
                }
                self.items.extend(page.items);
                self.more = page.more;
                self.page_token = page.token;
                if std::mem::take(&mut self.copy_after_query)
                    && !self.settings
                    && self.detail.is_none()
                    && self.confirm.is_none()
                    && w.is_window_active()
                    && let Some(entry) = self.items.first()
                    && let Err(err) = self.copy(entry.id, false)
                {
                    self.note(err.to_string());
                }
            }
            Action::Changed if self.visible => {
                self.copy_after_query = false;
                self.query(false)
            }
            Action::Preview(detail) if self.preview_id == Some(detail.id) && self.visible => {
                self.preview_id = None;
                self.detail = Some(detail);
                self.edit("");
                self.ui.scroll = 0.;
            }
            Action::Copied(request, seq) if self.visible => {
                if let Some(p) = self.pending.as_mut()
                    && Some(p.request) == request
                {
                    p.seq = Some(seq);
                    self.finish_copy(w);
                }
            }
            Action::Update(s) => {
                if let Status::Available(v) = &s
                    && self.visible
                {
                    self.note(format!("发现新版本 {v} · 请前往设置查看"))
                }
                self.update = s;
            }
            Action::Error(e) => {
                self.copy_after_query = false;
                if self.visible {
                    self.note(e)
                } else {
                    self.warning = e
                }
            }
            _ => return,
        }
        self.schedule();
        if redraw && self.visible {
            cx.notify()
        }
    }
}

#[cfg(feature = "preview")]
fn database(_: &Path) -> Result<Store> {
    use store::{Clip, now};
    let mut db = if std::env::args_os().any(|a| a == "--preview-persist") {
        Store::open(&std::env::temp_dir().join("GlassClip-ui-preview-2.0.db"))?
    } else {
        Store::open(Path::new(":memory:"))?
    };
    if db
        .page(&store::Query {
            kind: "all".into(),
            ..Default::default()
        })?
        .counts
        .all
        != 0
    {
        return Ok(db);
    }
    let s = Settings::default();
    for (i, sample) in [
        "Meet at the west entrance at 10:30.",
        "https://www.rust-lang.org/zh-CN/",
        "浅雾蓝  #BBD8F5    ·    鸢尾紫  #7771E7",
        "img",
        "周末散步路线\n从植物园北门出发，沿着湖边木栈道走到白色灯塔。",
    ]
    .into_iter()
    .enumerate()
    {
        let clip = if sample == "img" {
            let img = image::RgbaImage::from_fn(1280, 720, |x, y| {
                let a = x as f64 / 1280.;
                let b = y as f64 / 720.;
                image::Rgba(if b > 0.72 + 0.09 * (a * 7.).sin() {
                    [27, 70, 113, 255]
                } else if b > 0.58 + 0.11 * (a * 8. + 2.).sin() {
                    [60, 129, 171, 255]
                } else if (a - 0.68).powi(2) * 3.16 + (b - 0.38).powi(2) < 0.017 {
                    [255, 246, 208, 255]
                } else {
                    [
                        (107. + b * 210.) as u8,
                        (170. + b * 65.) as u8,
                        (248. - b * 60.) as u8,
                        255,
                    ]
                })
            });
            Clip::Image(img)
        } else {
            Clip::Text(sample.into())
        };
        let stamp = now() - [7800, 4600, 1600, 510, 60][i];
        match i {
            3 => db.insert_file(clip, &s, stamp, Path::new("湖畔日落.avif"))?,
            2 => db.insert_file(clip, &s, stamp, Path::new("配色方案.txt"))?,
            _ => db.insert(clip, &s, stamp)?,
        }
    }
    db.change(3, true)?;
    Ok(db)
}
#[cfg(not(feature = "preview"))]
fn database(dir: &Path) -> Result<Store> {
    std::fs::create_dir_all(dir).context("无法创建 data 文件夹，请移至可写目录")?;
    Store::open(&dir.join("history.db"))
}
fn main() {
    if let Err(e) = run() {
        native::alert(&format!("GlassClip 启动失败\n{e:#}"))
    }
}

fn run() -> Result<()> {
    let silent = std::env::args_os().any(|a| a == "--silent");
    if !native::first_instance(silent)? {
        return Ok(());
    }
    let db = database(&std::env::current_exe()?.with_file_name("data"))?;
    let prefs = db.settings()?;
    db.cleanup(&prefs)?;
    let [width, height] = db.window_size()?;
    let logo = picture(include_bytes!("../assets/logo.png"), 96)?;
    gpui_platform::application().run(move |cx: &mut App| {
        let mut dimensions = size(px(width as f32), px(height as f32));
        if let Some(d) = cx.primary_display() {
            let max = d.bounds().size;
            dimensions.width = dimensions.width.min(max.width);
            dimensions.height = dimensions.height.min(max.height - px(48.));
        }
        let bounds = Bounds::centered(None, dimensions, cx);
        let opts = WindowOptions {
            window_bounds: Some(WindowBounds::Windowed(bounds)),
            window_min_size: Some(size(px(390.), px(440.))),
            titlebar: None,
            show: false,
            focus: false,
            window_background: WindowBackgroundAppearance::Transparent,
            ..Default::default()
        };
        let result = cx.open_window(opts, move |w, cx| {
            w.set_window_title(if cfg!(feature = "preview") {
                "GlassClip Preview"
            } else {
                "GlassClip"
            });
            let hwnd = handle(w);
            native::restore_client(
                hwnd as _,
                dimensions.width.into(),
                dimensions.height.into(),
                w.scale_factor(),
            );
            let (tx, rx) = async_channel::unbounded();
            let mut warning = String::new();
            match native::attach(hwnd as _, tx.clone()) {
                Ok(false) => warning = "托盘不可用，双击程序可再次呼出".into(),
                Err(e) => {
                    native::alert(&e.to_string());
                    std::process::exit(1)
                }
                _ => {}
            }
            let key = if cfg!(feature = "preview") {
                0
            } else {
                match native::register(hwnd as _, 1, &prefs.hotkey) {
                    Ok(()) => 1,
                    Err(e) => {
                        warning = e.to_string();
                        0
                    }
                }
            };
            let store = Arc::new(Mutex::new(db));
            let (jobs, requests) = mpsc::channel();
            let bg = store.clone();
            let sender = tx.clone();
            let worker = Some(thread::spawn(move || worker::run(bg, requests, sender)));
            cx.new(|cx: &mut Cx<Panel>| {
                let focus = cx.focus_handle();
                w.focus(&focus, cx);
                cx.observe_window_activation(w, |a, w, cx| {
                    if !w.is_window_active() {
                        a.pending = None;
                        a.copy_after_query = false;
                        a.recording = false;
                        a.ui.drag = None;
                        cx.notify()
                    }
                })
                .detach();
                cx.spawn_in(w, async move |this, cx| {
                    while let Ok(msg) = rx.recv().await {
                        if this
                            .update_in(cx, |a, w, cx| a.receive(msg, w, cx))
                            .is_err()
                        {
                            break;
                        }
                    }
                })
                .detach();
                if !silent {
                    let _ = tx.try_send(Action::Show(false));
                }
                let _ = tx.try_send(Action::Clock);
                Panel {
                    hwnd,
                    focus,
                    tx,
                    jobs,
                    worker,
                    store,
                    backdrop: native::Backdrop::new(&prefs),
                    prefs,
                    startup: native::startup(),
                    key,
                    recording: false,
                    pinned: false,
                    paused: false,
                    visible: false,
                    settings: false,
                    editor: Default::default(),
                    limit: String::new(),
                    mb: String::new(),
                    ui: Ui::default(),
                    logo,
                    items: vec![],
                    counts: Counts::default(),
                    more: false,
                    kind: "all".into(),
                    search: String::new(),
                    token: 0,
                    page_token: 0,
                    copy_after_query: false,
                    debounce: None,
                    selected: None,
                    detail: None,
                    preview_id: None,
                    confirm: None,
                    pending: None,
                    request: 0,
                    update: Status::Idle,
                    last_check: None,
                    notice: None,
                    warning,
                }
            })
        });
        cx.spawn(async move |_| {
            if let Err(e) = result.await {
                native::alert(&format!("GPUI 窗口初始化失败\n{e:#}"));
                std::process::exit(1);
            }
        })
        .detach();
    });
    Ok(())
}
