use super::*;
use windows_sys::Win32::UI::Input::KeyboardAndMouse::GetDoubleClickTime;
impl Pending {
    fn ready(&self, now: Instant) -> Option<u32> {
        self.seq.filter(|_| self.paste || now >= self.until)
    }
}
impl Panel {
    pub fn open_settings(&mut self, w: &mut Window) {
        if self.settings {
            return;
        }
        self.clear_detail(w);
        self.preview_id = None;
        self.confirm = None;
        self.settings = true;
        self.edit("");
        self.ui.scroll = 0.;
        self.notice = None;
        self.startup = native::startup();
        self.limit = self.prefs.limit.to_string();
        self.mb = self.prefs.text_mb.to_string();
        self.backdrop.style = self.prefs.clone();
    }
    fn home(&mut self, w: &mut Window) {
        self.recording = false;
        self.clear_detail(w);
        self.confirm = None;
        self.preview_id = None;
        if self.settings {
            self.settings = false;
            self.backdrop.style = self.prefs.clone();
            self.refresh_style(w, false);
        }
        self.edit("query");
        self.query(false);
    }
    fn save(&mut self, w: &mut Window, confirmed: bool) -> Result<()> {
        let mut new = self.backdrop.style.clone();
        new.limit = self.limit.parse().context("请输入保留条数或天数")?;
        if new.import_text {
            new.text_mb = self.mb.parse().context("请输入文档上限")?;
        }
        new.validate()?;
        if !confirmed && (new.mode != self.prefs.mode || new.limit < self.prefs.limit) {
            self.edit("");
            self.confirm = Some(Confirm::Prune);
            return Ok(());
        }
        let hwnd = self.hwnd as _;
        let old = native::startup();
        let replace =
            !cfg!(feature = "preview") && (new.hotkey != self.prefs.hotkey || self.key == 0);
        let next = if self.key == 1 { 2 } else { 1 };
        if replace {
            native::register(hwnd, next, &new.hotkey)?
        }
        let save = (|| -> Result<()> {
            if old != self.startup {
                native::set_startup(self.startup)?
            }
            self.store
                .lock()
                .map_err(|_| anyhow::anyhow!("数据库不可用"))?
                .configure(&new)
        })();
        if let Err(e) = save {
            if replace {
                native::unregister(hwnd, next)
            }
            if old != native::startup() {
                let _ = native::set_startup(old);
            }
            return Err(e);
        }
        if replace {
            native::unregister(hwnd, self.key);
            self.key = next
        }
        let enabled = !self.prefs.auto_update && new.auto_update;
        self.prefs = new;
        if enabled {
            self.check_updates(false)
        }
        self.home(w);
        self.note("设置已保存");
        Ok(())
    }
    pub fn copy(&mut self, id: i64, card: bool) -> Result<()> {
        self.request += 1;
        let request = self.request;
        let ms = if card {
            unsafe { GetDoubleClickTime() }
        } else {
            0
        };
        self.pending = Some(Pending {
            id,
            request,
            seq: None,
            paste: false,
            until: Instant::now() + Duration::from_millis(ms.into()),
        });
        paste::begin(card.then_some(request));
        self.jobs.send(Job::Copy {
            id,
            request: Some(request),
        })?;
        Ok(())
    }
    pub fn finish_copy(&mut self, w: &mut Window) {
        let Some(seq) = self.pending.as_ref().and_then(|p| p.ready(Instant::now())) else {
            return;
        };
        let p = self.pending.take().unwrap();
        if cfg!(feature = "preview") {
            self.note(if p.paste {
                "预览模式 · 双击粘贴"
            } else {
                "预览模式 · 单击复制"
            });
            return;
        }
        if p.paste {
            if self.key != 0 && self.prefs.hotkey == "Ctrl+V" {
                self.note("已复制，呼出键与粘贴键冲突");
                return;
            }
            if let Err(e) = paste::perform(self.hwnd as _, p.request, seq) {
                self.note(e.to_string());
                return;
            }
        }
        self.clear_detail(w);
        if self.pinned {
            self.edit("query");
            self.note(if p.paste {
                "已粘贴"
            } else {
                "已复制到剪贴板"
            });
        } else {
            self.kind = "all".into();
            self.search.clear();
            self.edit("");
            self.hide(w);
        }
    }
    fn act(&mut self, id: &str, w: &mut Window) -> Result<()> {
        let (op, arg) = id.split_once(':').unwrap_or((id, ""));
        let item = || arg.parse::<i64>();
        match op {
            "hide" => self.hide(w),
            "quit" => {
                let _ = self.tx.try_send(Action::Quit);
            }
            "pin" => {
                native::pin(self.hwnd as _, !self.pinned)?;
                self.pinned = !self.pinned;
                self.note(if self.pinned {
                    "窗口已置顶，复制后保持打开"
                } else {
                    "已取消置顶"
                });
            }
            "pause" => self.paused = !self.paused,
            "settings" => self.open_settings(w),
            "back" => self.home(w),
            "clear" => {
                self.search.clear();
                self.edit("query");
                self.query(false)
            }
            "tab" => {
                self.kind = arg.into();
                self.query(false);
            }
            "more" => self.query(true),
            "card" => self.copy(item()?, true)?,
            "copy" => self.copy(item()?, false)?,
            "star" => self.jobs.send(Job::Item(op.into(), item()?))?,
            "preview" => {
                self.preview_id = Some(item()?);
                self.jobs.send(Job::Item(op.into(), item()?))?;
            }
            "delete" => {
                self.confirm = Some(Confirm::Delete(item()?));
                self.edit("");
            }
            "yes" => match self.confirm.take() {
                Some(Confirm::Delete(id)) => {
                    self.jobs.send(Job::Item("delete".into(), id))?;
                    self.home(w);
                }
                Some(Confirm::Prune) => self.save(w, true)?,
                _ => {}
            },
            "no" => {
                self.confirm = None;
                if !self.settings && self.detail.is_none() {
                    self.edit("query");
                }
            }
            "theme" | "material" | "reset" => {
                let s = &mut self.backdrop.style;
                match op {
                    "theme" => s.theme = arg.into(),
                    "material" => {
                        s.material = if arg == "hyper" {
                            Material::HyperGlass
                        } else {
                            Material::Acrylic
                        }
                    }
                    _ => {
                        let d = Settings::default();
                        if s.material == Material::HyperGlass {
                            s.frost = d.frost;
                            s.refraction = d.refraction;
                            s.saturation = d.saturation;
                        } else {
                            s.acrylic_hue = d.acrylic_hue;
                            s.acrylic_transparency = d.acrylic_transparency;
                            s.acrylic_saturation = d.acrylic_saturation;
                        }
                    }
                }
                self.refresh_style(w, false);
            }
            "mode" if self.backdrop.style.mode != arg => {
                self.backdrop.style.mode = arg.into();
                self.limit = if self.prefs.mode == arg {
                    self.prefs.limit
                } else if arg == "days" {
                    30
                } else {
                    200
                }
                .to_string();
            }
            "images" => self.backdrop.style.import_images ^= true,
            "text" => self.backdrop.style.import_text ^= true,
            "startup" => self.startup ^= true,
            "auto" => self.backdrop.style.auto_update ^= true,
            "check" => self.check_updates(true),
            "github" | "release" => update::open(op == "release")?,
            "record" => {
                self.edit("");
                self.recording ^= true;
            }
            "save" => self.save(w, false)?,
            _ => {}
        }
        Ok(())
    }
    fn action(&mut self, id: &str, w: &mut Window, cx: &mut Cx<Self>) {
        if let Err(e) = self.act(id, w) {
            self.note(format!("{e:#}"))
        }
        self.schedule();
        cx.notify();
    }
    fn drag(&mut self, hit: &Hit, [x, y]: [f32; 2]) {
        let [left, top, width, height] = hit.rect;
        let t = ((x - left) / width.max(1.)).clamp(0., 1.);
        let n = (t * 100.).round() as u8;
        let s = &mut self.backdrop.style;
        match hit.id.as_str() {
            "slide:frost" => s.frost = n,
            "slide:refraction" => s.refraction = n,
            "slide:saturation" => s.saturation = n,
            "slide:opacity" => s.acrylic_transparency = n,
            "slide:hue" => s.acrylic_hue = (t * 360.).round() as u16,
            "slide:color" => s.acrylic_saturation = n,
            "scroll" => {
                let len = (height * height / (height + self.ui.limit)).max(22.);
                self.ui.scroll =
                    ((y - top - len / 2.) / (height - len)).clamp(0., 1.) * self.ui.limit;
                return;
            }
            id if id.starts_with("input:") => {
                self.editor.cursor = self.editor.index(x - left - 10.);
                return;
            }
            _ => return,
        }
        if s.material == Material::HyperGlass {
            rf_glass::set_look(native::look(s));
        }
    }
    pub fn down(&mut self, e: &MouseDownEvent, w: &mut Window, cx: &mut Cx<Self>) {
        let pt = [e.position.x.into(), e.position.y.into()];
        let hit = self.ui.hit(pt);
        let id = hit.id.as_str();
        self.ui.drag = None;
        self.ui.tip_due = None;
        self.ui.hover.clear();
        if e.click_count == 2
            && let Some(p) = self.pending.as_mut()
            && id == format!("card:{}", p.id)
        {
            p.paste = true;
            self.finish_copy(w);
            self.schedule();
            cx.notify();
            return;
        }
        self.pending = None;
        self.copy_after_query = false;
        if id != "record" {
            self.recording = false;
        }
        if id == "move" {
            w.start_window_move();
            return;
        }
        if let Some(field) = id.strip_prefix("input:") {
            let same = self.editor.field == field;
            if !same {
                self.edit(field);
            }
            if e.click_count >= 2 || !same {
                self.editor.anchor = 0;
                self.editor.cursor = self.field(field).len();
            } else {
                self.drag(&hit, pt);
                self.editor.anchor = self.editor.cursor;
            }
            w.notify_text_selection_changed(&self.focus);
        } else {
            if self.settings {
                self.edit("");
            }
            self.drag(&hit, pt);
        }
        self.ui.drag = Some(hit);
        self.schedule();
        cx.notify();
    }
    pub fn up(&mut self, e: &MouseUpEvent, w: &mut Window, cx: &mut Cx<Self>) {
        let Some(hit) = self.ui.drag.take() else {
            return;
        };
        let pt = [e.position.x.into(), e.position.y.into()];
        if self.ui.hit(pt).id == hit.id {
            self.action(&hit.id, w, cx);
        }
    }
    pub fn motion(&mut self, e: &MouseMoveEvent, _: &mut Window, cx: &mut Cx<Self>) {
        let pt = [e.position.x.into(), e.position.y.into()];
        self.ui.point = pt;
        let hit = self.ui.hit(pt);
        if let Some(d) = self.ui.drag.clone()
            && e.pressed_button == Some(MouseButton::Left)
        {
            self.drag(&d, pt);
            cx.notify();
        }
        if self.ui.hover != hit.id {
            self.ui.hover = hit.id;
            self.ui.tip_due =
                (!hit.tip.is_empty()).then(|| Instant::now() + Duration::from_millis(600));
            self.schedule();
            cx.notify();
        }
    }
    pub fn wheel(&mut self, e: &gpui::ScrollEvent, _: &mut Window, cx: &mut Cx<Self>) {
        if self.confirm.is_some() {
            return;
        }
        let dy = f32::from(e.delta.pixel_delta(px(32.)).y);
        self.ui.scroll = (self.ui.scroll - dy).clamp(0., self.ui.limit);
        self.ui.hover.clear();
        self.pending = None;
        cx.notify();
    }
    pub fn key(&mut self, e: &KeyDownEvent, w: &mut Window, cx: &mut Cx<Self>) {
        let k = e.keystroke.key.as_str();
        let m = e.keystroke.modifiers;
        self.pending = None;
        self.copy_after_query = false;
        if self.recording {
            if k == "escape" {
                self.recording = false
            } else {
                let mut parts = Vec::new();
                if m.control {
                    parts.push("Ctrl")
                }
                if m.alt {
                    parts.push("Alt")
                }
                if m.shift {
                    parts.push("Shift")
                }
                if m.platform {
                    parts.push("Win")
                }
                let key = if k == "space" {
                    "Space".into()
                } else {
                    k.to_ascii_uppercase()
                };
                parts.push(&key);
                let hotkey = parts.join("+");
                match native::parse(&hotkey) {
                    Ok(_) => {
                        self.backdrop.style.hotkey = hotkey;
                        self.recording = false
                    }
                    Err(e) => self.note(e.to_string()),
                }
            }
        } else if self.confirm.is_some() {
            if k == "escape" {
                self.action("no", w, cx);
            }
        } else if self.editor.marked.is_some() {
            return;
        } else if k == "escape" {
            let id = if self.settings || self.detail.is_some() {
                "back"
            } else if !self.search.is_empty() {
                "clear"
            } else {
                "hide"
            };
            self.action(id, w, cx);
        } else if self.settings || self.detail.is_some() {
            if !self.editor.field.is_empty() {
                self.edit_key(e, w, cx);
                return;
            }
            match k {
                "pageup" => self.ui.scroll = (self.ui.scroll - 300.).max(0.),
                "pagedown" => self.ui.scroll = (self.ui.scroll + 300.).min(self.ui.limit),
                "home" => self.ui.scroll = 0.,
                "end" => self.ui.scroll = self.ui.limit,
                _ => return,
            }
        } else if m.control && k == "f" {
            self.edit("query");
            self.editor.anchor = 0;
        } else if matches!(k, "up" | "down") && !self.items.is_empty() {
            let n = self
                .selected
                .map_or(0, |i| {
                    if k == "down" {
                        i + 1
                    } else {
                        i.saturating_sub(1)
                    }
                })
                .min(self.items.len() - 1);
            self.selected = Some(n);
            let top = n as f32 * ROW;
            let h = self.ui.viewport(false, false)[3];
            self.ui.scroll = self
                .ui
                .scroll
                .clamp((top + ROW - h).max(0.), top)
                .min(self.ui.limit);
        } else if k == "enter" {
            if self.debounce.is_some() || self.page_token != self.token {
                self.copy_after_query = true;
                if self.debounce.is_some() {
                    self.query(false);
                }
            } else if let Some(item) = self.items.get(self.selected.unwrap_or(0)) {
                self.action(&format!("copy:{}", item.id), w, cx);
            }
        } else {
            self.edit_key(e, w, cx);
            return;
        }
        self.schedule();
        cx.stop_propagation();
        cx.notify();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn copy_and_double_click_can_arrive_in_either_order() {
        let now = Instant::now();
        let mut p = Pending {
            id: 5,
            request: 10,
            seq: None,
            paste: false,
            until: now + Duration::from_millis(500),
        };
        assert_eq!(p.ready(p.until), None);
        p.seq = Some(9);
        assert_eq!(p.ready(now), None);
        assert_eq!(p.ready(p.until), Some(9));
        p.paste = true;
        assert_eq!(p.ready(now), Some(9));
        p.seq = None;
        assert_eq!(p.ready(now), None);
    }
}
