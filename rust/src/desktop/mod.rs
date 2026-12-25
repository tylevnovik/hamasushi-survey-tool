//! Native GPUI host. The web server is only started via explicit CLI options.
mod camera;
mod model;
#[cfg(feature = "capture")]
mod replay;
#[cfg(test)]
mod tests;
mod view;

use crate::solver::{SurveyResult, solve_with_progress};
use gpui_liquid_glass::{
    Notice, Settings, appearance,
    gpui::{
        self,
        component::{
            Root, TitleBar,
            input::{InputEvent, InputState},
        },
        prelude::*,
        *,
    },
};
use std::{path::PathBuf, sync::Arc, thread};

const TITLE: &str = "滨寿司小票助手";
const SIZE: (f32, f32) = (820., 600.);

pub fn run(file: Option<PathBuf>) {
    #[cfg(feature = "capture")]
    let snapshot = std::env::var_os("GLASS_SNAPSHOT").map(PathBuf::from);
    #[cfg(feature = "capture")]
    let hidden = snapshot.is_some();
    #[cfg(not(feature = "capture"))]
    let hidden = false;
    gpui::application()
        .with_assets(gpui::assets::AllAssets)
        .run(move |cx| {
            gpui::init(cx);
            #[cfg(feature = "capture")]
            if hidden {
                cx.set_global(gpui_liquid_glass::capture::Preview::default());
            }
            cx.on_window_closed(|cx, _| {
                if cx.windows().is_empty() {
                    cx.quit();
                }
            })
            .detach();
            let mut options = WindowOptions {
                show: !hidden,
                focus: !hidden,
                window_bounds: Some(WindowBounds::Windowed(Bounds::centered(
                    None,
                    size(px(SIZE.0), px(SIZE.1)),
                    cx,
                ))),
                window_min_size: Some(size(px(440.), px(488.))),
                ..TitleBar::window_options()
            };
            if let Some(bar) = &mut options.titlebar {
                bar.title = Some(TITLE.into());
            }
            let pending = cx.open_window(options, move |w, cx| {
                appearance::install(w, cx, Settings::default());
                let view = cx.new(|cx| Desktop::new(file, w, cx));
                cx.new(|cx| Root::new(view, w, cx).bg(rgba(0)))
            });
            cx.spawn(async move |cx| {
                let handle = match pending.await {
                    Ok(h) => h,
                    Err(error) => {
                        eprintln!("无法创建原生窗口：{error}");
                        if !hidden {
                            use windows::{
                                Win32::UI::WindowsAndMessaging::{MB_ICONERROR, MessageBoxW},
                                core::w,
                            };
                            unsafe {
                                MessageBoxW(
                                    None,
                                    w!("无法启动原生窗口。可使用 --web 打开网页界面。"),
                                    w!("滨寿司小票助手"),
                                    MB_ICONERROR,
                                );
                            }
                        }
                        std::process::exit(1);
                    }
                };
                #[cfg(feature = "capture")]
                if let Some(path) = snapshot {
                    replay::capture(handle, path, cx).await;
                    cx.update(|cx| cx.quit());
                    return;
                }
                let _ = handle;
                cx.update(|cx| cx.activate(true));
            })
            .detach();
        });
}

#[derive(Copy, Clone, PartialEq, Eq)]
enum Tab {
    Photo,
    Camera,
    Manual,
}

#[derive(Debug)]
enum Screen {
    Ready,
    Scanning,
    Reading,
    Solving(usize, String),
    Code {
        value: String,
        pages: usize,
        elapsed_ms: u128,
    },
    Error(String),
}

enum Job {
    Photo(PathBuf),
    Bytes(Vec<u8>),
    Camera,
    Survey(String),
}
enum Event {
    Preview(Arc<RenderImage>),
    Recognized(String),
    Page(usize, String),
    Finished(Box<SurveyResult>),
    Failed(String),
}

impl Job {
    fn run(self, sender: &async_channel::Sender<Event>) -> Result<Event, String> {
        let target = match self {
            Self::Photo(path) => model::photo(&path)?,
            Self::Bytes(bytes) => model::decode(&bytes)?,
            Self::Camera => camera::scan(sender)?,
            Self::Survey(url) => {
                let result = solve_with_progress(&url, None, 35, |page, percent| {
                    let _ = sender.send_blocking(Event::Page(page, percent.to_owned()));
                })?;
                return Ok(Event::Finished(Box::new(result)));
            }
        };
        Ok(Event::Recognized(target))
    }
}

struct Desktop {
    tab: Tab,
    screen: Screen,
    input: Entity<InputState>,
    focus: FocusHandle,
    notice: Notice,
    worker: Option<Task<()>>,
    preview: Option<Arc<RenderImage>>,
    art: view::Artwork,
}

impl Desktop {
    fn new(file: Option<PathBuf>, w: &mut Window, cx: &mut Context<Self>) -> Self {
        let input = cx.new(|cx| InputState::new(w, cx).placeholder("粘贴问卷链接或输入 RCN 编号"));
        cx.subscribe_in(&input, w, |this, _, event, w, cx| {
            if matches!(event, InputEvent::PressEnter { .. }) {
                this.submit(w, cx);
            }
        })
        .detach();
        let focus = cx.focus_handle();
        w.focus(&focus, cx);
        let mut view = Self {
            tab: Tab::Photo,
            screen: Screen::Ready,
            input,
            focus,
            notice: Notice::default(),
            worker: None,
            preview: None,
            art: view::Artwork::new(),
        };
        if let Some(path) = file {
            view.start(Job::Photo(path), cx);
        }
        view
    }

    fn busy(&self) -> bool {
        matches!(self.screen, Screen::Reading | Screen::Solving(..))
    }

    fn clear_preview(&mut self, cx: &mut App) {
        if let Some(prev) = self.preview.take() {
            cx.drop_image(prev, None);
        }
    }

    fn select(&mut self, tab: Tab, w: &mut Window, cx: &mut Context<Self>) {
        if self.busy() {
            return;
        }
        self.worker = None;
        self.clear_preview(cx);
        self.screen = Screen::Ready;
        self.tab = tab;
        self.notice.clear();
        if tab == Tab::Manual {
            w.focus(&self.input.focus_handle(cx), cx);
        } else {
            w.focus(&self.focus, cx);
        }
        cx.notify();
    }

    fn reset(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        if self.busy() {
            return;
        }
        self.input.update(cx, |s, cx| s.set_value("", w, cx));
        self.select(Tab::Photo, w, cx);
    }

    // One receiver per operation. Dropping it stops camera polling and discards
    // any pending recognition before it can trigger a survey for a stale tab.
    fn start(&mut self, job: Job, cx: &mut Context<Self>) {
        self.notice.clear();
        self.clear_preview(cx);
        self.screen = match job {
            Job::Camera => Screen::Scanning,
            Job::Survey(_) => Screen::Solving(0, String::new()),
            _ => Screen::Reading,
        };
        let (sender, receiver) = async_channel::bounded(1);
        thread::spawn(move || {
            let result = job.run(&sender).unwrap_or_else(Event::Failed);
            let _ = sender.send_blocking(result);
        });
        self.worker = Some(cx.spawn(async move |view, cx| {
            while let Ok(event) = receiver.recv().await {
                if view.update(cx, |this, cx| this.receive(event, cx)).is_err() {
                    break;
                }
            }
        }));
        cx.notify();
    }

    fn receive(&mut self, event: Event, cx: &mut Context<Self>) {
        self.clear_preview(cx);
        match event {
            Event::Preview(frame) => self.preview = Some(frame),
            Event::Recognized(url) => self.start(Job::Survey(url), cx),
            Event::Page(n, progress) => self.screen = Screen::Solving(n, progress),
            Event::Finished(result) => {
                self.screen = match &result.code {
                    Some(code) if result.success => Screen::Code {
                        value: code.clone(),
                        pages: result.pages_visited,
                        elapsed_ms: result.elapsed_ms,
                    },
                    _ => Screen::Error(model::result_message(&result).into()),
                }
            }
            Event::Failed(message) => self.screen = Screen::Error(message),
        }
        cx.notify();
    }

    fn submit(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        if !matches!(self.screen, Screen::Ready) {
            return;
        }
        if let Some(url) = model::survey_url(&self.input.read(cx).value()) {
            w.focus(&self.focus, cx);
            self.start(Job::Survey(url), cx);
        } else {
            self.notice.error(model::INVALID);
            cx.notify();
        }
    }

    fn choose(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        if self.busy() {
            return;
        }
        self.select(Tab::Photo, w, cx);
        let paths = cx.prompt_for_paths(PathPromptOptions {
            files: true,
            directories: false,
            multiple: false,
            prompt: Some("选择小票照片".into()),
        });
        cx.spawn(async move |view, cx| {
            let selected = paths.await;
            let _ = view.update(cx, |this, cx| match selected {
                Ok(Ok(Some(files))) => this.import(&files, cx),
                Ok(Ok(None)) => (),
                _ => {
                    this.notice.error("无法打开文件选择器，请直接拖入照片。");
                    cx.notify();
                }
            });
        })
        .detach();
    }

    fn import(&mut self, paths: &[PathBuf], cx: &mut Context<Self>) {
        if self.busy() {
            return;
        }
        if let [path] = paths {
            self.start(Job::Photo(path.clone()), cx);
        } else {
            self.notice.error("请一次放入一张小票照片。");
            cx.notify();
        }
    }

    fn paste(&mut self, item: Option<ClipboardItem>, w: &mut Window, cx: &mut Context<Self>) {
        if self.busy() {
            return;
        }
        if let Some(item) = item {
            let text = item.text();
            for entry in item.into_entries() {
                match entry {
                    ClipboardEntry::Image(img) => return self.start(Job::Bytes(img.bytes), cx),
                    ClipboardEntry::ExternalPaths(paths) => return self.import(paths.paths(), cx),
                    _ => {}
                }
            }
            if let Some(text) = text {
                self.select(Tab::Manual, w, cx);
                self.input.update(cx, |field, cx| {
                    field.set_value(text.trim().to_owned(), w, cx)
                });
                return;
            }
        }
        self.notice.error("剪贴板中没有图片、问卷链接或小票编号。");
        cx.notify();
    }

    fn copy(&mut self, cx: &mut Context<Self>) {
        if let Screen::Code { value, .. } = &self.screen {
            cx.write_to_clipboard(ClipboardItem::new_string(value.clone()));
            self.notice.done("已复制验证码");
            cx.notify();
        }
    }

    fn key(&mut self, e: &KeyDownEvent, w: &mut Window, cx: &mut Context<Self>) {
        let key = &e.keystroke;
        match key.key.as_str() {
            "v" if key.modifiers.control => self.paste(cx.read_from_clipboard(), w, cx),
            "o" if key.modifiers.control => self.choose(w, cx),
            "c" if key.modifiers.control && matches!(self.screen, Screen::Code { .. }) => {
                self.copy(cx)
            }
            "escape" if self.notice.dismissible() => {
                self.notice.clear();
                cx.notify();
            }
            "escape" => self.reset(w, cx),
            "enter" if self.focus.is_focused(w) && matches!(self.screen, Screen::Ready) => {
                match self.tab {
                    Tab::Photo => self.choose(w, cx),
                    Tab::Camera => self.start(Job::Camera, cx),
                    Tab::Manual => self.submit(w, cx),
                }
            }
            _ => return,
        }
        cx.stop_propagation();
        w.prevent_default();
    }
}
