use super::*;
use gpui_liquid_glass::{
    Palette, Placement, Tabs, button,
    components::{bold, captions, col, gap, icon, row, text, tint},
    gpui::{
        assets::IconName as Icon,
        component::{
            Sizable,
            input::{Input, Paste},
            spinner::Spinner,
        },
    },
    surfaces::panel,
    tool,
};

pub(super) struct Artwork {
    day: Arc<Image>,
    night: Arc<Image>,
    receipt: Arc<Image>,
    logo: Arc<Image>,
}

impl Artwork {
    pub(super) fn new() -> Self {
        let svg = |data: &[u8]| Arc::new(Image::from_bytes(ImageFormat::Svg, data.to_vec()));
        Self {
            day: Arc::new(Image::from_bytes(
                ImageFormat::Png,
                include_bytes!(concat!(env!("OUT_DIR"), "/day.png")).to_vec(),
            )),
            night: Arc::new(Image::from_bytes(
                ImageFormat::Png,
                include_bytes!(concat!(env!("OUT_DIR"), "/night.png")).to_vec(),
            )),
            receipt: svg(include_bytes!("../../assets/receipt.svg")),
            logo: svg(include_bytes!("../../assets/icon.svg")),
        }
    }
}

fn action(id: &'static str, glyph: Icon, label: &str, primary: bool, cx: &App) -> Stateful<Div> {
    button(id, glyph, label, primary, cx)
        .h(px(40.))
        .px(px(19.))
        .gap(px(8.))
        .justify_center()
}

fn center() -> Div {
    col()
        .w_full()
        .flex_1()
        .items_center()
        .justify_center()
        .gap(px(12.))
}

fn description(value: impl Into<SharedString>, p: Palette) -> Div {
    text(value, 13.5, p.muted)
        .text_center()
        .line_height(px(22.))
}

impl Desktop {
    fn header(&self, p: Palette, w: &Window, cx: &App) -> impl IntoElement {
        TitleBar::new()
            .window_controls(false)
            .h(px(56.))
            .pl_0()
            .pr_0()
            .bg(rgba(0))
            .border_color(rgba(0))
            .child(
                row()
                    .size_full()
                    .pl(px(18.))
                    .gap(px(10.))
                    .child(img(self.art.logo.clone()).size(px(30.)))
                    .child(bold(TITLE, 16., p.ink))
                    .child(gap())
                    .child(
                        tool(
                            "theme",
                            if p.dark { Icon::Sun } else { Icon::Moon },
                            if p.dark {
                                "切换至浅色"
                            } else {
                                "切换至深色"
                            },
                            false,
                            cx,
                        )
                        .occlude()
                        .on_click(|_, w, cx| appearance::flip(w, cx)),
                    )
                    .child(captions(w.is_maximized(), p)),
            )
    }

    fn tabs(&self, p: Palette, cx: &Context<Self>) -> Tabs {
        let mut tabs = Tabs::new(
            "input-tabs",
            row()
                .w_full()
                .p(px(4.))
                .rounded(p.radius(9., 24.))
                .bg(p.shade(if p.dark { 26 } else { 16 })),
        );
        for (index, (tab, glyph, label)) in [
            (Tab::Photo, Icon::Image, "小票照片"),
            (Tab::Camera, Icon::ScanLine, "相机扫码"),
            (Tab::Manual, Icon::Keyboard, "手动输入"),
        ]
        .into_iter()
        .enumerate()
        {
            let selected = self.tab == tab;
            let color = if selected { p.ink } else { p.muted };
            tabs.item(
                selected,
                row()
                    .id(("input-tab", index))
                    .aria_label(label)
                    .h(px(35.))
                    .flex_1()
                    .justify_center()
                    .gap(px(7.))
                    .child(icon(glyph, 16., if selected { p.blue } else { color }))
                    .child(
                        text(label, 13.5, color)
                            .whitespace_nowrap()
                            .font_weight(FontWeight::MEDIUM),
                    ),
                cx.listener(move |this, _, w, cx| {
                    if this.tab != tab {
                        this.select(tab, w, cx);
                    }
                }),
            );
        }
        tabs
    }

    fn photo(&self, p: Palette, cx: &Context<Self>) -> Div {
        center()
            .gap(px(16.))
            .child(
                col()
                    .id("choose-area")
                    .w_full()
                    .items_center()
                    .gap(px(6.))
                    .rounded(px(20.))
                    .cursor_pointer()
                    .hover(|s| s.bg(tint(0xffffff, 28)))
                    .on_click(cx.listener(|this, _, w, cx| this.choose(w, cx)))
                    .child(img(self.art.receipt.clone()).w(px(173.)).h(px(129.)))
                    .child(bold("拖入小票照片", 25., p.ink))
                    .child(description("也可以按 Ctrl + V 粘贴截图或问卷链接", p)),
            )
            .child(
                row()
                    .gap(px(12.))
                    .mt(px(6.))
                    .child(
                        action("open", Icon::FolderOpen, "选择照片", true, cx)
                            .on_click(cx.listener(|this, _, w, cx| this.choose(w, cx))),
                    )
                    .child(
                        action("paste", Icon::ClipboardPaste, "粘贴", false, cx).on_click(
                            cx.listener(|this, _, w, cx| {
                                this.paste(cx.read_from_clipboard(), w, cx)
                            }),
                        ),
                    ),
            )
    }

    fn camera(&self, p: Palette, cx: &Context<Self>) -> Div {
        let scanning = matches!(self.screen, Screen::Scanning);
        let mut content = center();
        if let Some(frame) = &self.preview {
            content = content
                .child(
                    img(frame.clone())
                        .w_full()
                        .h(px(166.))
                        .rounded(px(12.))
                        .object_fit(ObjectFit::Contain),
                )
                .child(description("请将小票底部的二维码对准镜头", p));
        } else {
            content = content
                .child(icon(Icon::Camera, 52., p.blue))
                .child(bold(
                    if scanning {
                        "正在打开相机…"
                    } else {
                        "扫描小票二维码"
                    },
                    22.,
                    p.ink,
                ))
                .child(description("请将小票底部的完整二维码放入画面中", p));
        }
        content.child(if scanning {
            action("stop", Icon::X, "关闭相机", false, cx)
                .on_click(cx.listener(|this, _, w, cx| this.select(Tab::Camera, w, cx)))
        } else {
            action("scan", Icon::ScanLine, "打开相机", true, cx)
                .on_click(cx.listener(|this, _, _, cx| this.start(Job::Camera, cx)))
        })
    }

    fn manual(&self, p: Palette, cx: &Context<Self>) -> Div {
        center()
            .gap(px(16.))
            .px(px(8.))
            .child(icon(Icon::ReceiptText, 44., p.blue))
            .child(bold("输入问卷信息", 22., p.ink))
            .child(
                Input::new(&self.input)
                    .cleanable(true)
                    .h(px(44.))
                    .text_size(px(14.))
                    .prefix(icon(Icon::Link, 16., p.muted)),
            )
            .child(
                action("submit", Icon::ArrowRight, "开始填答", true, cx)
                    .on_click(cx.listener(|this, _, w, cx| this.submit(w, cx))),
            )
    }

    fn body(&self, p: Palette, cx: &Context<Self>) -> Div {
        match &self.screen {
            Screen::Ready | Screen::Scanning => {
                let body = match self.tab {
                    Tab::Photo => self.photo(p, cx),
                    Tab::Camera => self.camera(p, cx),
                    Tab::Manual => self.manual(p, cx),
                };
                col()
                    .size_full()
                    .items_center()
                    .child(self.tabs(p, cx))
                    .child(body)
                    .child(
                        row()
                            .gap(px(6.))
                            .child(icon(Icon::ShieldCheck, 14., p.muted))
                            .child(text(
                                if self.tab == Tab::Manual {
                                    "仅支持滨寿司中国顾客满意度问卷"
                                } else {
                                    "照片仅在本机识别，识别成功后自动填答"
                                },
                                12.,
                                p.muted,
                            )),
                    )
            }
            Screen::Reading | Screen::Solving(..) => {
                let title = match &self.screen {
                    Screen::Reading => "正在识别二维码".to_string(),
                    Screen::Solving(0, _) => "正在打开问卷".to_string(),
                    Screen::Solving(n, _) => format!("正在填答第 {n} 页"),
                    _ => unreachable!(),
                };
                let mut content = center();
                if cx.reduce_motion() {
                    content = content.child(icon(Icon::RefreshCw, 36., p.blue));
                } else {
                    content =
                        content.child(Spinner::new().with_size(px(36.)).color(rgb(p.blue).into()));
                }
                content = content.child(bold(title, 22., p.ink));
                if let Screen::Solving(_, progress) = &self.screen
                    && let Some(percent) = progress
                        .trim()
                        .strip_suffix('%')
                        .and_then(|s| s.trim().parse::<u8>().ok())
                        .filter(|&n| n <= 100)
                {
                    content = content
                        .child(
                            div()
                                .h(px(6.))
                                .w(px(230.))
                                .bg(p.shade(20))
                                .rounded_full()
                                .child(
                                    div()
                                        .h_full()
                                        .w(relative(percent as f32 / 100.))
                                        .bg(rgb(p.blue))
                                        .rounded_full(),
                                ),
                        )
                        .child(description(format!("{percent}%"), p));
                }
                content
            }
            Screen::Code {
                value,
                pages,
                elapsed_ms,
            } => {
                let size = (500. / value.len().max(1) as f32).clamp(19., 52.);
                center()
                    .child(icon(Icon::CircleCheck, 36., p.plus))
                    .child(bold("问卷已完成", 20., p.ink))
                    .child(bold(value.clone(), size, p.ink).font_family("Consolas"))
                    .child(description("请将验证码写在对应的小票上", p))
                    .child(
                        row()
                            .gap(px(10.))
                            .my(px(8.))
                            .child(
                                action("copy", Icon::Copy, "复制验证码", true, cx)
                                    .on_click(cx.listener(|this, _, _, cx| this.copy(cx))),
                            )
                            .child(
                                action("again", Icon::RotateCcw, "下一张", false, cx)
                                    .on_click(cx.listener(|this, _, w, cx| this.reset(w, cx))),
                            ),
                    )
                    .child(description(
                        format!(
                            "共 {pages} 页  ·  耗时 {:.1} 秒",
                            *elapsed_ms as f64 / 1000.
                        ),
                        p,
                    ))
            }
            Screen::Error(message) => center()
                .px(px(12.))
                .child(icon(Icon::CircleAlert, 42., p.minus))
                .child(bold("未取得验证码", 22., p.ink))
                .child(description(
                    message.chars().take(115).collect::<String>(),
                    p,
                ))
                .child(
                    action("back", Icon::ArrowLeft, "返回", false, cx)
                        .mt(px(10.))
                        .on_click(cx.listener(|this, _, w, cx| this.select(this.tab, w, cx))),
                ),
        }
    }
}

impl Render for Desktop {
    fn render(&mut self, w: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let p = Palette::get(cx);
        let narrow = w.viewport_size().width < px(520.);
        let height = (f32::from(w.viewport_size().height) - 78.).clamp(390., 422.);
        let notice = self
            .notice
            .layer(Placement::Bottom, w, cx, |this| &mut this.notice);
        col()
            .relative()
            .size_full()
            .overflow_hidden()
            .bg(p.base())
            .font_family("Microsoft YaHei UI")
            .track_focus(&self.focus)
            .on_key_down(cx.listener(Self::key))
            .capture_action(cx.listener(|this, _: &Paste, w, cx| {
                let item = cx.read_from_clipboard();
                if item.as_ref().is_some_and(|clip| {
                    clip.entries()
                        .iter()
                        .any(|entry| !matches!(entry, ClipboardEntry::String(_)))
                }) {
                    this.paste(item, w, cx);
                    cx.stop_propagation();
                }
            }))
            // GPUI 0.3 translates FileDrop to mouse events after choosing the
            // input modality. A keyboard action would suppress hover and drop
            // until an ordinary mouse move arrived.
            .on_drag_move::<ExternalPaths>(|drag, w, cx| {
                if w.last_input_was_keyboard() {
                    let event = drag.event.clone();
                    w.defer(cx, move |w, cx| {
                        if cx.has_active_drag() && w.last_input_was_keyboard() {
                            w.dispatch_event(PlatformInput::MouseMove(event), cx);
                        }
                    });
                }
            })
            .on_drop(
                cx.listener(|this, paths: &ExternalPaths, _, cx| this.import(paths.paths(), cx)),
            )
            .child(
                img(if p.dark {
                    self.art.night.clone()
                } else {
                    self.art.day.clone()
                })
                .absolute()
                .inset_0()
                .size_full()
                .object_fit(ObjectFit::Cover),
            )
            .child(self.header(p, w, cx))
            .child(
                center()
                    .px(px(if narrow { 14. } else { 24. }))
                    .pb(px(if height < 422. { 8. } else { 30. }))
                    .child(
                        panel(p)
                            .w_full()
                            .max_w(px(444.))
                            .h(px(height))
                            .flex_shrink_0()
                            .p(px(if narrow { 18. } else { 24. }))
                            .drag_over::<ExternalPaths>(move |s, _, _, _| {
                                s.bg(rgb(p.selected)).border_2().border_color(rgb(p.blue))
                            })
                            .child(self.body(p, cx)),
                    ),
            )
            .children(notice)
    }
}
