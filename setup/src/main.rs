#![windows_subsystem = "windows"]

mod host;

use gpui_kit::component::{ActiveTheme, Icon, TitleBar, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use host::Host;

gpui_kit::assets::icon_assets!(ExtraIcons, [Power]);

struct AppAssets;

impl AssetSource for AppAssets {
    fn load(&self, path: &str) -> Result<Option<std::borrow::Cow<'static, [u8]>>> {
        match ExtraIcons.load(path)? {
            Some(bytes) => Ok(Some(bytes)),
            None => assets::Assets.load(path),
        }
    }

    fn list(&self, path: &str) -> Result<Vec<SharedString>> {
        let mut paths = ExtraIcons.list(path)?;
        paths.extend(assets::Assets.list(path)?);
        Ok(paths)
    }
}

struct PowerToggle {
    host: Host,
    on: bool,
    server_running: bool,
    busy: bool,
    error: Option<SharedString>,
}

impl PowerToggle {
    fn new(cx: &mut Context<Self>) -> Self {
        let host = Host::locate();
        let on = host.is_registered();
        let mut this = Self {
            host,
            on,
            server_running: Host::is_server_running(),
            busy: false,
            error: None,
        };
        if this.on && !this.server_running {
            this.apply(true, cx);
        }
        this
    }

    fn apply(&mut self, enable: bool, cx: &mut Context<Self>) {
        self.busy = true;
        self.error = None;
        cx.notify();

        let host = self.host.clone();
        cx.spawn(async move |this, cx| {
            let result = cx
                .background_spawn(async move {
                    if enable {
                        host.enable()
                    } else {
                        host.disable()
                    }
                    .map_err(|error| error.to_string())
                })
                .await;
            let _ = this.update(cx, |this, cx| {
                this.busy = false;
                this.error = result.err().map(Into::into);
                this.on = this.host.is_registered();
                this.server_running = Host::is_server_running();
                cx.notify();
            });
        })
        .detach();
    }
}

impl Render for PowerToggle {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = cx.theme();
        let (fill, fill_hover, foreground) = if self.on {
            (theme.success, theme.success_hover, theme.success_foreground)
        } else {
            (
                theme.secondary,
                theme.secondary_hover,
                theme.muted_foreground,
            )
        };
        let target = !self.on;

        let button = div()
            .id("power")
            .size(px(168.))
            .rounded_full()
            .flex()
            .items_center()
            .justify_center()
            .bg(fill)
            .text_color(foreground)
            .border_1()
            .border_color(if self.on { fill } else { theme.border })
            .shadow_lg()
            .child(Icon::new(assets::IconName::Power).size(px(72.)))
            .when(self.busy, |this| this.opacity(0.6))
            .when(!self.busy, |this| {
                this.cursor_pointer()
                    .hover(|style| style.bg(fill_hover))
                    .on_click(cx.listener(move |this, _, _, cx| this.apply(target, cx)))
            });

        let status =
            |label: &'static str, active: bool, on_text: &'static str, off_text: &'static str| {
                div()
                    .flex()
                    .gap_2()
                    .items_center()
                    .child(div().size(px(8.)).rounded_full().bg(if active {
                        theme.success
                    } else {
                        theme.muted_foreground
                    }))
                    .child(div().text_color(theme.muted_foreground).child(label))
                    .child(if active { on_text } else { off_text })
            };

        v_flex()
            .size_full()
            .bg(theme.background)
            .text_color(theme.foreground)
            .child(TitleBar::new().child(div().text_sm().child("chzzk-live")))
            .child(
                v_flex()
                    .flex_1()
                    .items_center()
                    .justify_center()
                    .gap_6()
                    .child(button)
                    .child(div().text_2xl().font_weight(FontWeight::SEMIBOLD).child(
                        match (self.busy, self.on) {
                            (true, _) => "…",
                            (false, true) => "ON",
                            (false, false) => "OFF",
                        },
                    ))
                    .child(
                        v_flex()
                            .gap_1()
                            .text_sm()
                            .child(status("Chrome · Edge · Whale", self.on, "등록됨", "미등록"))
                            .child(status(
                                "Firefox 서버",
                                self.server_running,
                                "실행 중",
                                "중지됨",
                            )),
                    )
                    .when_some(self.error.clone(), |this, error| {
                        this.child(
                            div()
                                .px_6()
                                .text_sm()
                                .text_center()
                                .text_color(theme.danger)
                                .child(error),
                        )
                    }),
            )
    }
}

fn main() {
    gpui_kit::application().with_assets(AppAssets).run(|cx| {
        gpui_kit::init(cx);
        cx.on_window_closed(|cx, _| {
            if cx.windows().is_empty() {
                cx.quit();
            }
        })
        .detach();

        let options = WindowOptions {
            window_bounds: Some(WindowBounds::centered(None, size(px(360.), px(440.)), cx)),
            is_resizable: false,
            ..TitleBar::window_options()
        };
        gpui_kit::open_window(options, cx, |window, cx| {
            window.set_window_title("chzzk-live");
            cx.new(PowerToggle::new)
        })
        .detach_and_log_err(cx);
    });
}
