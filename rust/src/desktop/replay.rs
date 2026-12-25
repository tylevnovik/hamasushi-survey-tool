//! Optional hidden-window rendering and input checks. No camera or network.
use super::*;
use gpui_liquid_glass::{Mode, Motion, Surface, capture};

pub(super) async fn capture(handle: WindowHandle<Root>, path: PathBuf, cx: &mut AsyncApp) {
    let window: AnyWindowHandle = handle.into();
    let view = cx
        .update(|cx| {
            handle.update(cx, |root, _, _| {
                root.view().clone().downcast::<Desktop>().unwrap()
            })
        })
        .unwrap();
    let set = |mode, surface, motion, cx: &mut AsyncApp| {
        cx.update(|cx| {
            window.update(cx, |_, w, cx| {
                appearance::set_mode(mode, w, cx);
                appearance::set_material(surface, w, cx);
                appearance::set_motion(motion, w, cx);
            })
        })
        .unwrap();
    };
    set(Mode::Light, Surface::Glass, Motion::Full, cx);
    capture::save_window_at(window, path.clone(), SIZE, cx)
        .await
        .unwrap();
    if std::env::var_os("GLASS_VERIFY").is_none() {
        return;
    }
    let click = |index, cx: &mut AsyncApp| {
        cx.update(|cx| window.update(cx, |_, w, cx| capture::click("input-tabs", index, w, cx)))
            .unwrap()
            .unwrap();
    };
    let key = |key, cx: &mut AsyncApp| {
        cx.update(|cx| window.update(cx, |_, w, cx| capture::key(key, w, cx)))
            .unwrap()
            .unwrap();
    };
    click(1, cx);
    assert!(cx.update(|cx| view.read(cx).tab == Tab::Camera));
    capture::save_window_at(window, path.with_extension("camera.png"), (440., 488.), cx)
        .await
        .unwrap();
    set(Mode::Dark, Surface::Glass, Motion::Reduced, cx);
    click(2, cx);
    assert!(cx.update(|cx| view.read(cx).tab == Tab::Manual));
    cx.update(|cx| {
        window.update(cx, |_, w, cx| {
            view.update(cx, |this, cx| {
                this.paste(Some(ClipboardItem::new_string("RCN123".into())), w, cx);
                assert_eq!(this.input.read(cx).value().as_str(), "RCN123");
            })
        })
    })
    .unwrap();
    capture::save_window_at(window, path.with_extension("manual.png"), SIZE, cx)
        .await
        .unwrap();
    key("enter", cx);
    assert!(cx.update(|cx| view.read(cx).notice.failure().is_some()));
    key("escape", cx);
    key("escape", cx);
    assert!(cx.update(|cx| view.read(cx).tab == Tab::Photo));
    capture::save_window_at(window, path.with_extension("dark.png"), (1050., 640.), cx)
        .await
        .unwrap();
    set(Mode::Light, Surface::Solid, Motion::Reduced, cx);
    capture::save_window_at(window, path.with_extension("compact.png"), (440., 488.), cx)
        .await
        .unwrap();
    // Deliver a directory through the platform drop path. It must be rejected
    // before decoding or sending anything, including when dropped on the card.
    let position = point(px(210.), px(220.));
    let paths = ExternalPaths(vec![path.parent().unwrap().to_owned()].into());
    for event in [
        FileDropEvent::Entered { position, paths },
        FileDropEvent::Pending { position },
        FileDropEvent::Submit { position },
    ] {
        cx.update(|cx| {
            window.update(cx, |_, w, cx| {
                w.dispatch_event(PlatformInput::FileDrop(event), cx);
                w.draw(cx).clear(cx);
            })
        })
        .unwrap();
    }
    for _ in 0..100 {
        if cx.update(|cx| matches!(view.read(cx).screen, Screen::Error(_))) {
            break;
        }
        cx.background_executor()
            .timer(std::time::Duration::from_millis(20))
            .await;
    }
    cx.update(|cx| {
        let state = &view.read(cx).screen;
        assert!(
            matches!(state, Screen::Error(e) if e.contains("照片")),
            "after drop: {state:?}"
        );
    });
    capture::save_window_at(window, path.with_extension("error.png"), (440., 488.), cx)
        .await
        .unwrap();
    set(Mode::Light, Surface::Glass, Motion::Reduced, cx);
    cx.update(|cx| {
        view.update(cx, |this, cx| {
            this.receive(Event::Page(10, "50%".into()), cx)
        })
    });
    capture::save_window_at(window, path.with_extension("working.png"), SIZE, cx)
        .await
        .unwrap();
    cx.update(|cx| {
        view.update(cx, |this, cx| {
            this.screen = Screen::Code {
                value: "DEMO-123".into(),
                pages: 20,
                elapsed_ms: 4530,
            };
            cx.notify();
        })
    });
    capture::save_window_at(window, path.with_extension("code.png"), SIZE, cx)
        .await
        .unwrap();
    key("escape", cx);
    assert!(cx.update(|cx| matches!(view.read(cx).screen, Screen::Ready)));
}
