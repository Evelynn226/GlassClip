use super::*;
pub type Rect = [f32; 4];
pub fn inside([x, y, w, h]: Rect, p: [f32; 2]) -> bool {
    p[0] >= x && p[1] >= y && p[0] < x + w && p[1] < y + h
}
#[derive(Clone, Default)]
pub struct Hit {
    pub rect: Rect,
    pub id: String,
    pub tip: String,
}
pub fn alpha(color: u32, a: u32) -> u32 {
    color << 8 | a.min(255)
}
pub fn div_at([x, y, w, h]: Rect) -> Div {
    div()
        .absolute()
        .left(px(x))
        .top(px(y))
        .w(px(w.max(0.)))
        .h(px(h.max(0.)))
}
pub struct Paint<'a> {
    pub root: Div,
    pub hits: Vec<Hit>,
    pub clip: Rect,
    pub hot: &'a str,

    pub dark: bool,
    pub fg: u32,
    pub soft: u32,
    pub accent: u32,
    pub base: u32,
    pub rail: u32,
    pub hover: u32,
    pub active: u32,
    pub fs: f32,
}
pub const MINT: u32 = 0x78e1b7;
impl<'a> Paint<'a> {
    fn new(a: &'a Panel) -> Self {
        let s = &a.ui;
        let dark = a.backdrop.dark;
        Self {
            root: div().relative().size_full(),
            hits: vec![],
            clip: [0., 0., s.w, s.h],
            hot: &s.hover,

            dark,
            fg: if dark { 0xf3f5f4 } else { 0x16251f },
            soft: if dark { 0xbec7c3 } else { 0x52615b },
            accent: if dark { MINT } else { 0x057d68 },
            base: if dark { 0x171717 } else { 0xf4f8f6 },
            rail: if dark { 0xffffff23 } else { 0x22487a29 },
            hover: if dark { 0xffffff13 } else { 0x13375910 },
            active: if dark { 0x38e8a424 } else { 0x0087701c },
            fs: 15.,
        }
    }
    pub fn add(&mut self, element: impl IntoElement) {
        self.root = std::mem::replace(&mut self.root, div()).child(element)
    }
    pub fn region(&mut self, r: Rect, f: impl FnOnce(&mut Self)) {
        let old = self.clip;
        let outer = std::mem::replace(
            &mut self.root,
            div_at([r[0] - old[0], r[1] - old[1], r[2], r[3]]).overflow_hidden(),
        );
        self.clip = r;
        f(self);
        self.clip = old;
        let inner = std::mem::replace(&mut self.root, outer);
        self.add(inner)
    }
    fn local(&self, [x, y, w, h]: Rect) -> Rect {
        [x - self.clip[0], y - self.clip[1], w, h]
    }
    pub fn zone(&mut self, r: Rect, id: &str, tip: &str) {
        let [x, y, w, h] = r;
        let [l, t, c, d] = self.clip;
        let a = x.max(l);
        let b = y.max(t);
        let width = (x + w).min(l + c) - a;
        let height = (y + h).min(t + d) - b;
        if width <= 0. || height <= 0. {
            return;
        }
        let rect = [a, b, width, height];
        self.hits.push(Hit {
            rect,
            id: id.into(),
            tip: tip.into(),
        });
        if id.starts_with("input:") {
            self.add(div_at(self.local(rect)).cursor(gpui::CursorStyle::IBeam))
        } else if !matches!(id, "" | "block" | "box" | "move" | "pan") {
            self.add(div_at(self.local(rect)).cursor_pointer())
        }
    }
    pub fn bg(&mut self, r: Rect, color: u32, radius: f32) {
        self.add(div_at(self.local(r)).bg(rgba(color)).rounded(px(radius)))
    }
    pub fn pic(&mut self, r: Rect, pic: &Pic, radius: f32, cover: bool) {
        self.add(
            div_at(self.local(r)).child(
                img(pic.clone())
                    .absolute()
                    .size_full()
                    .object_fit(if cover {
                        ObjectFit::Cover
                    } else {
                        ObjectFit::Fill
                    })
                    .rounded(px(radius)),
            ),
        )
    }
    pub fn text(
        &mut self,
        r: Rect,
        s: impl Into<String>,
        size: f32,
        c: u32,
        align: i32,
        bold: bool,
    ) {
        if r[2] <= 0. {
            return;
        }
        let mut d = div_at(self.local(r))
            .flex()
            .items_center()
            .overflow_hidden()
            .text_size(px(size))
            .line_height(px((size * 1.45).round()))
            .text_color(rgb(c))
            .whitespace_nowrap();
        if align == 0 {
            d = d.justify_center()
        } else if align > 0 {
            d = d.justify_end()
        }
        if bold {
            d = d.font_weight(if size >= 18. {
                gpui::FontWeight::BOLD
            } else {
                gpui::FontWeight::SEMIBOLD
            })
        }
        self.add(d.child(div().min_w(px(0.)).text_ellipsis().child(s.into())))
    }
    pub fn btn(&mut self, r: Rect, id: &str, t: impl Into<String>, on: bool) {
        self.bg(
            r,
            if on {
                self.active
            } else if self.hot == id {
                self.rail
            } else {
                self.hover
            },
            7.,
        );
        self.text(
            [r[0] + 3., r[1], r[2] - 6., r[3]],
            t,
            (self.fs - 1.).clamp(12., 16.),
            if on { self.accent } else { self.fg },
            0,
            on,
        );
        self.zone(r, id, "")
    }
    pub fn slider(&mut self, [x, y, w, h]: Rect, id: &str, value: f32) {
        let v = w * value.clamp(0., 1.);
        let cy = y + h / 2.;
        self.bg([x, cy - 1.8, w, 3.6], self.rail, 2.);
        self.bg([x, cy - 1.8, v, 3.6], alpha(self.accent, 255), 2.);
        {
            let radius = if self.hot == id { 6. } else { 5. };
            self.bg(
                [x + v - radius, cy - radius, radius * 2., radius * 2.],
                alpha(self.accent, 255),
                radius,
            )
        }
        self.zone([x, y, w, h], id, "")
    }
}

impl Paint<'_> {
    pub fn outline(&mut self, r: Rect, color: u32, radius: f32) {
        self.add(
            div_at(self.local(r))
                .border_1()
                .border_color(rgba(color))
                .rounded(px(radius)),
        )
    }
    pub fn card(&mut self, r: Rect, opacity: u32, radius: f32) {
        self.bg(
            r,
            alpha(if self.dark { 0x282828 } else { 0xffffff }, opacity),
            radius,
        );
        self.outline(r, self.rail, radius)
    }
    pub fn glyph(&mut self, r: Rect, g: &str, c: u32, size: f32) {
        self.add(
            div_at(self.local(r))
                .flex()
                .justify_center()
                .items_center()
                .font_family("Segoe MDL2 Assets")
                .text_size(px(size))
                .line_height(px(size + 2.))
                .text_color(rgb(c))
                .child(g.to_string()),
        )
    }
    pub fn tool(&mut self, r: Rect, id: &str, g: &str, tip: &str, on: bool) {
        if self.hot == id || on {
            self.bg(
                r,
                if id == "quit" {
                    0xce3444ff
                } else if on {
                    self.active
                } else {
                    self.hover
                },
                8.,
            )
        }
        self.glyph(
            r,
            g,
            if on {
                self.accent
            } else if self.hot == id && id == "quit" {
                0xffffff
            } else {
                self.fg
            },
            if matches!(id, "min" | "max" | "quit") {
                12.
            } else {
                15.
            },
        );
        self.zone(r, id, tip)
    }
    pub fn primary(&mut self, r: Rect, id: &str, t: &str) {
        self.bg(
            r,
            alpha(self.accent, if self.hot == id { 222 } else { 255 }),
            9.,
        );
        self.text(
            r,
            t,
            self.fs.min(16.),
            if self.dark { 0x08221a } else { 0xffffff },
            0,
            true,
        );
        self.zone(r, id, "")
    }
    pub fn small(&mut self, r: Rect, t: impl Into<String>) {
        self.text(r, t, (self.fs - 2.).clamp(12., 15.), self.soft, -1, false)
    }
    pub fn label(&mut self, r: Rect, t: impl Into<String>) {
        self.text(r, t, self.fs.min(17.), self.fg, -1, false)
    }
    pub fn scroll(&mut self, [x, y, w, h]: Rect, offset: f32, limit: f32, id: &str) {
        if limit <= 0. {
            return;
        }
        let len = (h * h / (h + limit)).max(22.);
        self.bg(
            [x + w - 7., y + (h - len) * offset / limit, 4., len],
            alpha(self.soft, 135),
            2.,
        );
        self.zone([x + w - 12., y, 12., h], id, "")
    }
    pub fn input(&mut self, a: &Panel, r: Rect, key: &str, placeholder: &str) {
        let [x, y, w, h] = r;
        let active = a.editor.field == key;
        let e = &a.editor;
        self.bg(r, if self.dark { 0x04080989 } else { 0xffffffcc }, 9.);
        self.outline(
            r,
            if active {
                alpha(self.accent, 230)
            } else {
                self.rail
            },
            9.,
        );
        let value = a.field(key);
        let text = value.to_owned();
        let offset = if active { e.shift } else { 0. };
        let clip = self.clip;
        let top = y.max(clip[1]);
        let bottom = (y + h).min(clip[1] + clip[3]);
        if top >= bottom {
            return;
        }
        let query = key == "query";
        let inset = if query { 30. } else { 0. };
        if query {
            self.glyph([x + 6., y, 29., h], "\u{e721}", self.soft, 15.);
        }
        let x = x + inset;
        let w = w - if query { 66. } else { 0. };
        self.region([x + 9., top, w - 18., bottom - top], |b| {
            if active {
                let sel = e.range();
                let start = e.x(sel.start);
                let end = e.x(sel.end);
                if !sel.is_empty() {
                    b.bg(
                        [x + 10. + start, y + 5., end - start, h - 10.],
                        alpha(b.accent, 88),
                        2.,
                    )
                }
            }
            if text.is_empty() {
                b.small([x + 12., y, w - 22., h], placeholder)
            } else {
                b.text(
                    [
                        x + 10. - offset,
                        y,
                        (text.len() as f32 * 24. + 40.).max(w),
                        h,
                    ],
                    text,
                    b.fs - 1.,
                    b.fg,
                    -1,
                    false,
                )
            }
            if active {
                b.bg(
                    [x + 10. + e.x(e.cursor), y + 7., 1.5, h - 14.],
                    alpha(b.accent, 255),
                    0.,
                )
            }
        });
        self.zone([x, y, w, h], &format!("input:{key}"), "")
    }
}

pub const FONT: &str = "Microsoft YaHei UI";
#[derive(Default)]
pub struct Ui {
    pub w: f32,
    pub h: f32,
    pub hits: Vec<Hit>,
    pub hover: String,
    pub point: [f32; 2],
    pub drag: Option<Hit>,
    pub scroll: f32,
    pub limit: f32,
    pub tip_due: Option<Instant>,
}
impl Ui {
    pub fn hit(&self, p: [f32; 2]) -> Hit {
        self.hits
            .iter()
            .rev()
            .find(|h| inside(h.rect, p))
            .cloned()
            .unwrap_or_default()
    }
    pub fn viewport(&self, settings: bool, detail: bool) -> Rect {
        if settings || detail {
            [0., 60., self.w, self.h - 124.]
        } else {
            [0., 150., self.w, self.h - 198.]
        }
    }
}
pub const ROW: f32 = 118.;

fn age(stamp: i64) -> String {
    match (store::now() - stamp).max(0) {
        0..60 => "刚刚".into(),
        n @ 60..3600 => format!("{} 分钟前", n / 60),
        n @ 3600..86400 => format!("{} 小时前", n / 3600),
        n => format!("{} 天前", n / 86400),
    }
}

impl Paint<'_> {
    fn header(&mut self, a: &Panel) {
        let w = a.ui.w;
        self.zone([0., 0., w, 56.], "move", "");
        if a.settings || a.detail.is_some() {
            self.tool([14., 12., 34., 34.], "back", "\u{e72b}", "返回", false);
            self.text(
                [58., 9., w - 120., 40.],
                a.detail.as_ref().map_or("设置", |d| d.name.as_str()),
                17.,
                self.fg,
                -1,
                true,
            );
        } else {
            self.pic([18., 13., 30., 30.], &a.logo, 6., false);
            self.text([58., 8., 138., 40.], "GlassClip", 19., self.fg, -1, true);
            self.tool(
                [w - 126., 11., 34., 34.],
                "pin",
                if a.pinned { "\u{e77a}" } else { "\u{e718}" },
                "窗口置顶",
                a.pinned,
            );
            self.tool(
                [w - 88., 11., 34., 34.],
                "settings",
                "\u{e713}",
                "设置",
                false,
            );
            if matches!(a.update, Status::Available(_)) {
                self.bg([w - 64., 14., 7., 7.], alpha(self.accent, 255), 4.);
            }
        }
        self.tool(
            [w - 50., 11., 34., 34.],
            "hide",
            "\u{e8bb}",
            "隐藏到托盘 · Esc",
            false,
        );
    }
    fn history(&mut self, a: &Panel, area: Rect) -> f32 {
        let (w, h) = (a.ui.w, a.ui.h);
        self.input(
            a,
            [16., 59., w - 32., 40.],
            "query",
            "搜索文本、图片或文件名",
        );
        if a.search.is_empty() {
            self.bg([w - 80., 68., 53., 22.], self.hover, 5.);
            self.text(
                [w - 80., 68., 53., 22.],
                "Ctrl  F",
                12.,
                self.soft,
                0,
                false,
            );
        } else {
            self.tool(
                [w - 54., 62., 34., 34.],
                "clear",
                "\u{e711}",
                "清除搜索",
                false,
            );
        }
        let tw = (w - 32.) / 4.;
        let c = &a.counts;
        for (i, (k, name, n)) in [
            ("all", "全部", c.all),
            ("text", "文本", c.text),
            ("image", "图片", c.image),
            ("star", "收藏", c.star),
        ]
        .into_iter()
        .enumerate()
        {
            let x = 16. + i as f32 * tw;
            let id = format!("tab:{k}");
            let on = a.kind == k;
            let r = [x, 109., tw - 2., 32.];
            if on || self.hot == id {
                self.bg(r, if on { self.active } else { self.hover }, 9.)
            }
            let count = if n > 999 {
                "999+".into()
            } else {
                n.to_string()
            };
            let color = if on { self.accent } else { self.soft };
            let off = x + (tw - 36. - count.len() as f32 * 7.) / 2.;
            self.text([off, 109., 33., 32.], name, 14., color, -1, on);
            self.text([off + 35., 110., 36., 31.], count, 12., color, -1, false);
            self.zone(r, &id, "");
        }
        let off = a.ui.scroll;
        let n = a.items.len();
        let limit = (ROW * n as f32 + if a.more { 50. } else { 0. } - area[3]).max(0.);
        self.region(area, |b| {
            let first = (off / ROW) as usize;
            for i in first..n.min(first + 2 + (area[3] / ROW) as usize) {
                b.entry(
                    &a.items[i],
                    a.selected == Some(i),
                    [16., area[1] + i as f32 * ROW - off + 1., w - 32., 108.],
                );
            }
            if a.more {
                b.btn(
                    [w / 2. - 65., area[1] + n as f32 * ROW - off, 130., 34.],
                    "more",
                    "加载更多",
                    false,
                )
            }
            if n == 0 {
                let y = area[1] + area[3] / 2.;
                let (title, note) = if !a.search.is_empty() {
                    ("没有匹配的记录", "换个关键词或切换分类试试")
                } else if a.paused {
                    ("已暂停记录", "点击左下角恢复记录")
                } else {
                    match a.kind.as_str() {
                        "star" => ("还没有收藏", "点击记录旁的星标，方便下次查找"),
                        "image" => ("还没有图片", "复制图片或截图后，会出现在这里"),
                        "text" => ("还没有文本", "复制的文字会出现在这里"),
                        _ => ("从一次复制开始", "复制文字或截图后，就能在这里找回"),
                    }
                };
                b.glyph([0., y - 61., w, 46.], "\u{e77f}", b.accent, 34.);
                b.text([0., y - 6., w, 30.], title, 17., b.fg, 0, true);
                b.text([0., y + 26., w, 24.], note, 13., b.soft, 0, false);
            }
        });
        self.scroll(area, off, limit, "scroll");
        self.bg([16., h - 47., w - 32., 1.], self.rail, 0.);
        let color = if a.paused { self.soft } else { self.accent };
        let r = [14., h - 41., 106., 34.];
        if self.hot == "pause" {
            self.bg(r, self.hover, 8.);
        }
        self.glyph(
            [17., h - 41., 26., 34.],
            if a.paused { "\u{e768}" } else { "\u{e769}" },
            color,
            14.,
        );
        self.text(
            [46., h - 41., 76., 34.],
            if a.paused {
                "已暂停"
            } else {
                "正在记录"
            },
            13.,
            color,
            -1,
            true,
        );
        self.zone(
            r,
            "pause",
            if a.paused {
                "继续记录"
            } else {
                "暂停记录"
            },
        );
        let hot = if a.key == 0 && !cfg!(feature = "preview") {
            "快捷键冲突 · 点击修改".into()
        } else {
            format!("呼出   {}", a.prefs.hotkey.replace('+', " + "))
        };
        self.text(
            [127., h - 41., w - 148., 34.],
            hot,
            13.,
            if self.hot == "settings" {
                self.accent
            } else {
                self.soft
            },
            1,
            false,
        );
        self.zone([w - 236., h - 41., 220., 34.], "settings", "更改全局快捷键");
        limit
    }
    fn entry(&mut self, e: &Entry, selected: bool, [x, y, w, h]: Rect) {
        let id = e.id;
        let key = format!("card:{id}");
        let r = [x, y, w, h];
        let hover = self.hot == key;
        self.card(
            r,
            if hover {
                224
            } else if self.dark {
                186
            } else {
                196
            },
            14.,
        );
        if hover || selected {
            self.outline(r, alpha(self.accent, if selected { 220 } else { 110 }), 14.);
        }
        self.zone(r, &key, "单击复制，双击粘贴到原窗口");
        let name = e.name.as_deref().unwrap_or("");
        if e.w > 0 {
            if let Some(pic) = &e.pic {
                self.pic([x + 14., y + 12., 86., 52.], pic, 7., true);
            }
            self.text(
                [x + 114., y + 12., w - 130., 25.],
                if name.is_empty() { "图片" } else { name },
                15.,
                self.fg,
                -1,
                true,
            );
            self.small(
                [x + 114., y + 38., w - 130., 23.],
                format!("{} × {} 像素", e.w, e.h),
            );
        } else {
            let mut lines = e.label.trim().lines();
            let first = lines.next().unwrap_or("（空白文本）");
            if name.is_empty() {
                let r = [x + 15., y + 11., w - 30., 51.];
                self.add(
                    div_at(self.local(r))
                        .overflow_hidden()
                        .text_size(px(15.))
                        .line_height(px(24.))
                        .text_color(rgb(self.fg))
                        .child(if first == "（空白文本）" {
                            first.to_owned()
                        } else {
                            e.label.trim().to_owned()
                        }),
                );
            } else {
                self.text(
                    [x + 15., y + 10., w - 30., 26.],
                    name,
                    15.,
                    self.fg,
                    -1,
                    true,
                );
                self.text(
                    [x + 15., y + 37., w - 30., 23.],
                    first,
                    14.,
                    self.soft,
                    -1,
                    false,
                );
            }
        }
        let y = y + h - 38.;
        let tag = name
            .rsplit_once('.')
            .map(|(_, ext)| ext.to_ascii_uppercase())
            .unwrap_or_else(|| if e.w > 0 { "PNG" } else { "文本" }.into());
        let tag_color = if e.w == 0 {
            self.accent
        } else if self.dark {
            0xaac5ff
        } else {
            0x315eaa
        };
        let tw = (tag.chars().count() as f32 * 8. + 34.).clamp(58., 82.);
        self.bg([x + 13., y + 4., tw, 23.], alpha(tag_color, 30), 6.);
        self.glyph(
            [x + 16., y + 4., 21., 23.],
            if e.w > 0 { "\u{eb9f}" } else { "\u{e8a5}" },
            tag_color,
            12.,
        );
        self.text(
            [x + 38., y + 4., tw - 28., 23.],
            tag,
            11.5,
            tag_color,
            0,
            true,
        );
        let stamp = age(e.stamp);
        let meta = if e.w == 0 && w >= 393. {
            format!("{} 字  ·  {stamp}", e.h)
        } else {
            stamp
        };
        self.small([x + tw + 22., y, w - tw - 164., 31.], meta);
        for (i, (cmd, g, tip)) in [
            ("delete", "\u{e74d}", "删除"),
            (
                "star",
                if e.star { "\u{e735}" } else { "\u{e734}" },
                "收藏 / 取消收藏",
            ),
            ("preview", "\u{e890}", "预览"),
            ("copy", "\u{e8c8}", "复制"),
        ]
        .into_iter()
        .enumerate()
        {
            self.tool(
                [x + w - 137. + i as f32 * 32., y, 30., 30.],
                &format!("{cmd}:{id}"),
                g,
                tip,
                e.star && cmd == "star",
            );
        }
    }
    fn toggle(&mut self, x: f32, y: f32, width: f32, id: &str, name: &str, on: bool) {
        self.label([x, y, width - 50., 36.], name);
        let x2 = x + width - 38.;
        self.bg(
            [x2, y + 8., 38., 20.],
            if on {
                alpha(self.accent, 244)
            } else {
                alpha(self.soft, 98)
            },
            10.,
        );
        self.bg(
            [x2 + if on { 21. } else { 3. }, y + 11., 14., 14.],
            if on && self.dark {
                0x143d30ff
            } else {
                0xffffffff
            },
            7.,
        );
        self.zone([x, y, width, 36.], id, "");
    }
    fn options(&mut self, x: f32, y: f32, w: f32, options: &[(&str, &str)], selected: &str) {
        let width = (w + 4.) / options.len() as f32;
        for (i, (id, t)) in options.iter().enumerate() {
            self.btn(
                [x + width * i as f32, y, width - 4., 32.],
                id,
                *t,
                *id == selected,
            );
        }
    }
    fn settings(&mut self, a: &Panel, area: Rect) -> f32 {
        let (w, h) = (a.ui.w, a.ui.h);
        let s = &a.backdrop.style;
        let hyper = s.material == Material::HyperGlass;
        let v = w - 64.;
        let x = 32.;
        let y0 = area[1] - a.ui.scroll;
        let extra = if s.import_text { 42. } else { 0. };
        let limit = (924. + extra - area[3]).max(0.);
        self.region(area, |b| {
            let mut y = y0;
            let group = |b: &mut Self, y: f32, height: f32, name: &str| {
                b.card([16., y, w - 32., height], 210, 14.);
                b.text([x, y + 9., v, 26.], name, 15., b.accent, -1, true);
            };
            group(b, y, 302., "外观");
            b.label([x, y + 41., 84., 34.], "主题");
            b.options(
                x + 80.,
                y + 42.,
                v - 80.,
                &[
                    ("theme:dark", "炭黑"),
                    ("theme:light", "浅色"),
                    ("theme:system", "跟随系统"),
                ],
                &format!("theme:{}", s.theme),
            );
            b.label([x, y + 85., 84., 34.], "窗口材质");
            b.options(
                x + 80.,
                y + 86.,
                v - 80.,
                &[
                    ("material:hyper", "HyperGlass"),
                    ("material:acrylic", "亚克力"),
                ],
                if hyper {
                    "material:hyper"
                } else {
                    "material:acrylic"
                },
            );
            let status = match a.backdrop.status {
                "running" => "实时桌面折射 · 运行中",
                "acrylic" => "Windows 系统模糊 · 已启用",
                "failed" => "材质暂不可用",
                _ => "正在启动…",
            };
            b.small([x, y + 126., v - 86., 28.], status);
            b.btn(
                [x + v - 82., y + 126., 82., 27.],
                "reset",
                "恢复默认",
                false,
            );
            let values = if hyper {
                [
                    ("frost", "磨砂度", s.frost as u16),
                    ("refraction", "折射度", s.refraction as u16),
                    ("saturation", "饱和度", s.saturation as u16),
                ]
            } else {
                [
                    ("opacity", "透明度", s.acrylic_transparency as u16),
                    ("hue", "色调", s.acrylic_hue),
                    ("color", "饱和度", s.acrylic_saturation as u16),
                ]
            };
            for (i, (id, name, n)) in values.into_iter().enumerate() {
                let yy = y + 161. + 43. * i as f32;
                b.label([x, yy, 74., 38.], name);
                b.slider(
                    [x + 82., yy, v - 140., 38.],
                    &format!("slide:{id}"),
                    n as f32 / if id == "hue" { 360. } else { 100. },
                );
                b.text(
                    [x + v - 52., yy, 52., 38.],
                    format!("{n}{}", if id == "hue" { "°" } else { "%" }),
                    13.,
                    b.soft,
                    1,
                    false,
                );
            }
            y += 314.;
            group(b, y, 121. + extra, "本地文件");
            b.toggle(x, y + 36., v, "images", "记录图片内容", s.import_images);
            b.toggle(x, y + 73., v, "text", "记录文档文本", s.import_text);
            if s.import_text {
                b.label([x, y + 115., 140., 34.], "单个文档上限");
                b.input(a, [x + v - 128., y + 115., 91., 34.], "mb", "0.1–16");
                b.small([x + v - 29., y + 115., 32., 34.], "MB");
            }
            y += 133. + extra;
            group(b, y, 165., "历史记录");
            let days = s.mode == "days";
            b.options(
                x,
                y + 42.,
                v,
                &[("mode:count", "按条数"), ("mode:days", "按天数")],
                if days { "mode:days" } else { "mode:count" },
            );
            b.label([x, y + 84., 120., 34.], "保留最近");
            b.input(a, [x + v - 128., y + 84., 91., 34.], "limit", "");
            b.small(
                [x + v - 27., y + 84., 28., 34.],
                if days { "天" } else { "条" },
            );
            b.small(
                [x, y + 124., v, 28.],
                if days {
                    "可设 1–3650 天，超期自动删除，包含收藏。"
                } else {
                    "可设 1–10000 条，超出自动删除，包含收藏。"
                },
            );
            y += 177.;
            group(b, y, 130., "系统");
            b.label([x, y + 40., 100., 34.], "呼出快捷键");
            b.btn(
                [x + v - 190., y + 40., 190., 34.],
                "record",
                if a.recording {
                    "请按组合键…"
                } else {
                    &s.hotkey
                },
                a.recording,
            );
            b.toggle(x, y + 81., v, "startup", "开机静默启动", a.startup);
            y += 142.;
            group(
                b,
                y,
                145.,
                concat!("GlassClip   ", env!("CARGO_PKG_VERSION")),
            );
            b.btn(
                [x + v - 105., y + 9., 105., 29.],
                "github",
                "GitHub 主页",
                false,
            );
            b.toggle(x, y + 43., v, "auto", "自动检查更新", s.auto_update);
            let available = matches!(a.update, Status::Available(_));
            b.text(
                [x, y + 87., v - 110., 38.],
                a.update.label(),
                13.,
                if available { b.accent } else { b.soft },
                -1,
                false,
            );
            b.btn(
                [x + v - 105., y + 89., 105., 34.],
                "check",
                "检查更新",
                false,
            );
            if available {
                b.zone(
                    [x, y + 87., v - 110., 38.],
                    "release",
                    "前往 GitHub 下载新版",
                );
            }
        });
        self.scroll(area, a.ui.scroll, limit, "scroll");
        self.btn([16., h - 51., 94., 38.], "quit", "退出程序", false);
        self.btn([w - 204., h - 51., 80., 38.], "back", "取消", false);
        self.primary([w - 114., h - 51., 98., 38.], "save", "保存设置");
        limit
    }
}

impl Detail {
    // Keep only line boundaries. Even a large imported document paints just the visible lines.
    fn layout(&mut self, w: f32) {
        let cols = ((w - 72.) / 8.5).floor().max(8.) as usize;
        if cols == self.wrap || self.pic.is_some() {
            return;
        }
        self.wrap = cols;
        self.lines.clear();
        let (mut start, mut used) = (0, 0);
        for (i, c) in self.text.char_indices() {
            let cw = match c {
                '\t' => 5,
                '\r' => 0,
                'i' | 'l' | ' ' | '.' | ',' => 1,
                'A'..='Z' | 'm' | 'w' | '@' | '%' => 2,
                c if c.is_ascii() => 1,
                _ => 2,
            };
            if c == '\n' || used + cw > cols {
                self.lines.push(start..i);
                start = i;
                used = 0;
                if c == '\n' {
                    start += 1;
                    continue;
                }
            }
            used += cw;
        }
        self.lines.push(start..self.text.len());
    }
}
impl Paint<'_> {
    fn preview(&mut self, a: &Panel, d: &Detail, area: Rect) -> f32 {
        let (w, h) = (a.ui.w, a.ui.h);
        let inner = [16., area[1], w - 32., area[3]];
        self.card(inner, 213, 14.);
        let top = area[1] + 12.;
        let height = area[3] - 24.;
        let limit = (d.lines.len() as f32 * 24. - height).max(0.);
        if let Some(pic) = &d.pic {
            self.add(
                div_at([28., top, w - 56., height])
                    .child(img(pic.clone()).size_full().object_fit(ObjectFit::Contain)),
            );
        } else {
            self.region([28., top, w - 56., height], |b| {
                let first = (a.ui.scroll / 24.) as usize;
                for i in first..d.lines.len().min(first + (height / 24.) as usize + 2) {
                    let line = d.text[d.lines[i].clone()]
                        .replace('\r', "")
                        .replace('\t', "    ");
                    b.text(
                        [30., top + i as f32 * 24. - a.ui.scroll, w - 60., 24.],
                        line,
                        14.,
                        b.fg,
                        -1,
                        false,
                    );
                }
            });
        }
        self.scroll(area, a.ui.scroll, limit, "scroll");
        self.btn(
            [16., h - 50., 85., 36.],
            &format!("delete:{}", d.id),
            "删除",
            false,
        );
        self.primary(
            [w - 138., h - 50., 122., 36.],
            &format!("copy:{}", d.id),
            "复制内容",
        );
        limit
    }
    fn overlay(&mut self, a: &Panel) {
        let (w, h) = (a.ui.w, a.ui.h);
        if let Some(c) = a.confirm {
            self.hits.clear();
            self.bg([0., 0., w, h], 0x00000079, 0.);
            let x = (w - 346.) / 2.;
            let y = (h - 190.) / 2.;
            self.card([x, y, 346., 190.], 255, 16.);
            let (title, line, warning, ok) = match c {
                Confirm::Delete(_) => (
                    "删除这条记录？",
                    "此操作将永久删除这条本地记录。".into(),
                    "系统剪贴板不会改变。",
                    "删除",
                ),
                Confirm::Prune => (
                    "应用新的清理规则？",
                    format!(
                        "只保留最近 {} {}。",
                        a.limit,
                        if a.backdrop.style.mode == "days" {
                            "天"
                        } else {
                            "条"
                        }
                    ),
                    "超出的记录和收藏将立即删除，无法撤销。",
                    "应用规则",
                ),
            };
            self.text([x + 20., y + 18., 306., 32.], title, 18., self.fg, -1, true);
            self.label([x + 20., y + 59., 306., 26.], line);
            self.label([x + 20., y + 86., 306., 26.], warning);
            self.btn([x + 131., y + 133., 88., 36.], "no", "取消", false);
            self.primary([x + 228., y + 133., 98., 36.], "yes", ok);
        }
        let (msg, r) = if let Some((s, _)) = &a.notice {
            let width = (s.chars().count() as f32 * 14. + 40.).min(w - 32.);
            (s.clone(), [(w - width) / 2., h - 106., width, 36.])
        } else if a.ui.tip_due.is_none() && a.ui.drag.is_none() && !a.ui.hover.is_empty() {
            let hit = a.ui.hit(a.ui.point);
            if hit.tip.is_empty() || hit.id != a.ui.hover {
                return;
            }
            let [x, y] = a.ui.point;
            let width = (hit.tip.chars().count() as f32 * 13. + 24.).min(w - 24.);
            (
                hit.tip,
                [
                    (x - width / 2.).clamp(8., w - width - 8.),
                    if y < 50. { y + 25. } else { y - 40. },
                    width,
                    30.,
                ],
            )
        } else {
            return;
        };
        self.bg(r, 0x10251ffb, 9.);
        self.outline(r, 0xffffff2e, 9.);
        self.text(r, msg, 13., 0xf2fffa, 0, false);
    }
}
impl Render for Panel {
    fn render(&mut self, w: &mut Window, cx: &mut Cx<Self>) -> impl IntoElement {
        let width = f32::from(w.viewport_size().width);
        let height = f32::from(w.viewport_size().height);
        self.ui.w = width;
        self.ui.h = height;
        if let Some(d) = &mut self.detail {
            d.layout(width)
        }
        self.shape_editor(w);
        let mut b = Paint::new(self);
        let r = [0., 0., width, height];
        match self.backdrop.status {
            "running" => {
                b.bg(r, alpha(b.base, if b.dark { 94 } else { 74 }), 0.);
                b.bg(
                    [7., 7., width - 14., height - 14.],
                    alpha(b.base, if b.dark { 76 } else { 48 }),
                    9.,
                );
            }
            "acrylic" => {
                let s = &self.backdrop.style;
                b.add(div_at(r).bg(gpui::hsla(
                    s.acrylic_hue as f32 / 360.,
                    s.acrylic_saturation as f32 / 100.,
                    if b.dark { 0.15 } else { 0.88 },
                    1. - s.acrylic_transparency as f32 / 100.,
                )));
            }
            _ => b.bg(r, alpha(b.base, 255), 0.),
        }
        b.header(self);
        let area = self.ui.viewport(self.settings, self.detail.is_some());
        let limit = if self.settings {
            b.settings(self, area)
        } else if let Some(d) = &self.detail {
            b.preview(self, d, area)
        } else {
            b.history(self, area)
        };
        b.overlay(self);
        b.outline(r, b.rail, 9.);
        let body = b.root;
        self.ui.hits = b.hits;
        self.ui.limit = limit;
        if self.ui.scroll > limit {
            self.ui.scroll = limit;
            cx.notify()
        }
        div()
            .id("glassclip")
            .relative()
            .size_full()
            .overflow_hidden()
            .track_focus(&self.focus)
            .font_family(FONT)
            .on_key_down(cx.listener(Self::key))
            .on_mouse_down(MouseButton::Left, cx.listener(Self::down))
            .on_mouse_up(MouseButton::Left, cx.listener(Self::up))
            .on_mouse_up_out(MouseButton::Left, cx.listener(Self::up))
            .on_mouse_move(cx.listener(Self::motion))
            .on_scroll(cx.listener(Self::wheel))
            .child(body)
            .child(self.input_layer(cx))
    }
}
