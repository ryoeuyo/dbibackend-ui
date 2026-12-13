use crate::usb;
use gpui::{prelude::*, *};
use std::{
    path::PathBuf,
    sync::{
        atomic::{AtomicBool, Ordering},
        Arc, Mutex,
    },
    time::Duration,
};

struct Library {
    dir: Option<PathBuf>,
    names: Vec<String>,
    index: usize,
    angle: f32,
    status: String,
    loading: bool,
    stop: Option<Arc<AtomicBool>>,
}

// Rotate a case about its vertical axis, then project its faces into the canvas.
fn case(angle: f32, color: u32) -> impl IntoElement {
    canvas(
        |_, _, _| (),
        move |bounds, _, window, _| {
            let (s, c) = angle.sin_cos();
            let project = |x: f32, y: f32, z: f32| {
                let depth = z * c - x * s;
                let scale = 440. / (440. + depth);
                bounds.center() + point(px((x * c + z * s) * scale), px((y + depth * 0.18) * scale))
            };
            let mut face = |x: f32, y: f32, z: f32, w: f32, h: f32, d: f32, tint| {
                let mut p = PathBuilder::fill();
                p.move_to(project(x, y, z));
                p.line_to(project(x + w, y, z + d));
                p.line_to(project(x + w, y + h, z + d));
                p.line_to(project(x, y + h, z));
                p.line_to(project(x, y, z));
                if let Ok(path) = p.build() {
                    window.paint_path(path, rgb(tint))
                }
            };
            face(76., -104., -12., 0., 208., 24., 0x374662);
            face(-76., -104., -12., 152., 208., 0., 0x28354e);
            face(-70., -98., -12., 140., 196., 0., color);
            for i in 0..5 {
                face(
                    -55. + i as f32 * 22.,
                    -28. + i as f32 * 9.,
                    -12.,
                    13.,
                    55.,
                    0.,
                    0x11192c,
                );
            }
            face(-55., -82., -12., 44., 5., 0., 0xffffff);
            face(-55., 78., -12., 110., 3., 0., 0xffffff);
        },
    )
    .w_full()
    .h(px(260.))
}

impl Library {
    fn load(&mut self, path: PathBuf, cx: &mut Context<Self>) {
        if self.loading || self.stop.is_some() {
            return;
        }
        self.loading = true;
        self.names.clear();
        self.index = 0;
        self.dir = None;
        self.status = "Scanning folder…".into();
        cx.notify();
        cx.spawn(async move |this, cx| {
            let (path, result) = cx
                .background_executor()
                .spawn(async move {
                    let result = dbi3d::scan(&path);
                    (path, result)
                })
                .await;
            this.update(cx, |app, cx| {
                app.loading = false;
                match result {
                    Ok(files) => {
                        app.names = files.into_keys().collect();
                        app.dir = Some(path);
                        app.status = if app.names.is_empty() {
                            "No NSP, NSZ or XCI files found"
                        } else {
                            "Ready to connect"
                        }
                        .into();
                    }
                    Err(e) => app.status = e.to_string(),
                }
                cx.notify()
            })
            .ok();
        })
        .detach();
    }
    fn toggle(&mut self, cx: &mut Context<Self>) {
        if let Some(stop) = &self.stop {
            stop.store(true, Ordering::Relaxed);
            self.status = "Stopping…".into();
            cx.notify();
            return;
        }
        let Some(path) = self.dir.clone() else { return };
        if self.names.is_empty() {
            return;
        }
        let stop = Arc::new(AtomicBool::new(false));
        self.stop = Some(stop.clone());
        let status = Arc::new(Mutex::new(String::from("Starting…")));
        let output = status.clone();
        let worker = std::thread::spawn(move || {
            usb::run(&path, stop.clone(), |s| *output.lock().unwrap() = s).map_or_else(
                |e| {
                    if stop.load(Ordering::Relaxed) {
                        "Stopped".into()
                    } else {
                        e.to_string()
                    }
                },
                |_| "Session ended".into(),
            )
        });
        cx.spawn(async move |this, cx| {
            while !worker.is_finished() {
                if this
                    .update(cx, |app, cx| {
                        app.status = status.lock().unwrap().clone();
                        cx.notify()
                    })
                    .is_err()
                {
                    return;
                }
                Timer::after(Duration::from_millis(150)).await;
            }
            let result = worker
                .join()
                .unwrap_or_else(|_| "USB worker crashed".into());
            this.update(cx, |app, cx| {
                app.stop = None;
                app.status = result;
                cx.notify()
            })
            .ok();
        })
        .detach();
        cx.notify()
    }
}
impl Drop for Library {
    fn drop(&mut self) {
        if let Some(stop) = &self.stop {
            stop.store(true, Ordering::Relaxed)
        }
    }
}
impl Render for Library {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let n = self.names.len();
        let active = self.stop.is_some();
        let button = |id: &'static str, label: &'static str| {
            div()
                .id(id)
                .rounded_lg()
                .px_4()
                .py_2()
                .bg(rgb(0x263249))
                .cursor_pointer()
                .hover(|s| s.bg(rgb(0x394765)))
                .child(label)
        };
        let title = self
            .names
            .get(self.index)
            .cloned()
            .unwrap_or_else(|| "NSP  /  NSZ  /  XCI".into());
        let color = match title.to_ascii_lowercase().rsplit('.').next() {
            Some("xci") => 0xff986f,
            Some("nsz") => 0xb398ff,
            _ => 0x58dec8,
        };
        div()
            .size_full()
            .flex()
            .flex_col()
            .p_6()
            .gap_3()
            .bg(rgb(0x101727))
            .text_color(rgb(0xf4f7ff))
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .child(div().text_xl().child("DBI  /  3D"))
                    .child(
                        button("folder", "Выбрать папку")
                            .when(active, |s| s.opacity(0.4))
                            .on_click(cx.listener(|app, _, _, cx| {
                                if app.stop.is_some() {
                                    return;
                                }
                                let paths = cx.prompt_for_paths(PathPromptOptions {
                                    files: false,
                                    directories: true,
                                    multiple: false,
                                    prompt: None,
                                });
                                cx.spawn(async move |this, cx| {
                                    if let Ok(Ok(Some(mut paths))) = paths.await {
                                        if let Some(path) = paths.pop() {
                                            this.update(cx, |app, cx| app.load(path, cx)).ok();
                                        }
                                    }
                                })
                                .detach()
                            })),
                    ),
            )
            .child(
                div().text_sm().truncate().text_color(rgb(0xa6b6d2)).child(
                    self.dir
                        .as_ref()
                        .map(|p| p.display().to_string())
                        .unwrap_or_default(),
                ),
            )
            .child(
                div()
                    .rounded_xl()
                    .bg(rgb(0x192338))
                    .on_mouse_move(cx.listener(|app, event: &MouseMoveEvent, window, cx| {
                        let fraction =
                            f32::from(event.position.x) / f32::from(window.viewport_size().width);
                        app.angle = 0.23 + fraction.clamp(0., 1.) * 0.68;
                        cx.notify()
                    }))
                    .child(case(self.angle, color)),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap_3()
                    .child(button("prev", "←").on_click(cx.listener(|app, _, _, cx| {
                        let n = app.names.len();
                        if n > 0 {
                            app.index = (app.index + n - 1) % n;
                            cx.notify()
                        }
                    })))
                    .child(div().truncate().child(title))
                    .child(button("next", "→").on_click(cx.listener(|app, _, _, cx| {
                        let n = app.names.len();
                        if n > 0 {
                            app.index = (app.index + 1) % n;
                            cx.notify()
                        }
                    }))),
            )
            .child(div().text_center().text_sm().child(format!(
                "{} / {}",
                (self.index + 1).min(n),
                n
            )))
            .child(div().text_sm().truncate().child(self.status.clone()))
            .child(
                button(
                    "server",
                    if active {
                        "Остановить USB"
                    } else {
                        "Открыть всю папку по USB"
                    },
                )
                .text_center()
                .text_color(rgb(0x58dec8))
                .when(n == 0, |s| s.opacity(0.4))
                .on_click(cx.listener(|app, _, _, cx| app.toggle(cx))),
            )
    }
}

pub fn run() {
    Application::new().run(|cx| {
        cx.on_window_closed(|cx| cx.quit()).detach();
        let bounds = Bounds::centered(None, size(px(660.), px(620.)), cx);
        cx.open_window(
            WindowOptions {
                window_bounds: Some(WindowBounds::Windowed(bounds)),
                ..Default::default()
            },
            |_, cx| {
                cx.new(|cx| {
                    let mut app = Library {
                        dir: None,
                        names: vec![],
                        index: 0,
                        angle: 0.45,
                        status: "Select a folder to get started".into(),
                        stop: None,
                        loading: false,
                    };
                    if let Some(path) = std::env::args_os().nth(1) {
                        app.load(path.into(), cx)
                    }
                    app
                })
            },
        )
        .unwrap();
        cx.activate(true)
    });
}
