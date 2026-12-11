use std::cell::RefCell;

use windows::Win32::Foundation::{
    COLORREF, D2DERR_RECREATE_TARGET, HINSTANCE, HWND, LPARAM, LRESULT, RECT, WPARAM,
};
use windows::Win32::Graphics::Direct2D::Common::{
    D2D_RECT_F, D2D_SIZE_F, D2D_SIZE_U, D2D1_COLOR_F, D2D1_FIGURE_BEGIN_HOLLOW,
    D2D1_FIGURE_END_OPEN, D2D1_GRADIENT_STOP,
};
use windows::Win32::Graphics::Direct2D::{
    D2D1_ARC_SEGMENT, D2D1_ARC_SIZE_LARGE, D2D1_CAP_STYLE_ROUND, D2D1_DASH_STYLE_SOLID,
    D2D1_DRAW_TEXT_OPTIONS_NONE, D2D1_ELLIPSE, D2D1_EXTEND_MODE_CLAMP,
    D2D1_FACTORY_TYPE_SINGLE_THREADED, D2D1_GAMMA_2_2, D2D1_HWND_RENDER_TARGET_PROPERTIES,
    D2D1_LINE_JOIN_ROUND, D2D1_PRESENT_OPTIONS_NONE, D2D1_RADIAL_GRADIENT_BRUSH_PROPERTIES,
    D2D1_RENDER_TARGET_PROPERTIES, D2D1_STROKE_STYLE_PROPERTIES, D2D1_SWEEP_DIRECTION_CLOCKWISE,
    D2D1CreateFactory, ID2D1Factory, ID2D1HwndRenderTarget, ID2D1PathGeometry,
    ID2D1RadialGradientBrush, ID2D1SolidColorBrush, ID2D1StrokeStyle,
};
use windows::Win32::Graphics::DirectWrite::{
    DWRITE_FACTORY_TYPE_SHARED, DWRITE_FONT_STRETCH_NORMAL, DWRITE_FONT_STYLE_NORMAL,
    DWRITE_FONT_WEIGHT, DWRITE_FONT_WEIGHT_NORMAL, DWRITE_FONT_WEIGHT_SEMI_BOLD,
    DWRITE_MEASURING_MODE_NATURAL, DWRITE_PARAGRAPH_ALIGNMENT_CENTER, DWRITE_TEXT_ALIGNMENT_CENTER,
    DWRITE_TEXT_METRICS, DWriteCreateFactory, IDWriteFactory, IDWriteTextFormat, IDWriteTextLayout,
};
use windows::Win32::Graphics::Dwm::{
    DWMWA_CAPTION_COLOR, DWMWA_USE_IMMERSIVE_DARK_MODE, DwmSetWindowAttribute,
};
use windows::Win32::Graphics::Gdi::{
    BeginPaint, EndPaint, GetMonitorInfoW, InvalidateRect, MONITOR_DEFAULTTONEAREST, MONITORINFO,
    MonitorFromWindow, PAINTSTRUCT,
};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::HiDpi::{
    AdjustWindowRectExForDpi, DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2, GetDpiForWindow,
    SetProcessDpiAwarenessContext,
};
use windows::Win32::UI::Input::KeyboardAndMouse::{
    TME_LEAVE, TRACKMOUSEEVENT, TrackMouseEvent, VK_RETURN, VK_SPACE,
};
use windows::Win32::UI::WindowsAndMessaging::{
    CS_HREDRAW, CS_VREDRAW, CW_USEDEFAULT, CreateWindowExW, DefWindowProcW, DispatchMessageW,
    GetClientRect, GetMessageW, HTCLIENT, IDC_ARROW, IDC_HAND, LoadCursorW, MSG, PostMessageW,
    PostQuitMessage, RegisterClassExW, SW_SHOW, SWP_NOACTIVATE, SWP_NOZORDER, SetCursor,
    SetWindowPos, ShowWindow, TranslateMessage, WINDOW_EX_STYLE, WM_APP, WM_DESTROY, WM_DPICHANGED,
    WM_ERASEBKGND, WM_KEYDOWN, WM_LBUTTONUP, WM_MOUSEMOVE, WM_PAINT, WM_SETCURSOR,
    WM_SETTINGCHANGE, WM_SIZE, WNDCLASSEXW, WS_CAPTION, WS_MINIMIZEBOX, WS_OVERLAPPED, WS_SYSMENU,
};
use windows::core::{BOOL, Result, w};
use windows_numerics::Vector2;
use windows_registry::CURRENT_USER;

use crate::host::Host;

const WIDTH: f32 = 360.0;
const HEIGHT: f32 = 440.0;
const CENTER: Vector2 = Vector2 { x: 180.0, y: 170.0 };
const RADIUS: f32 = 84.0;
const ICON_RADIUS: f32 = 30.0;
const ICON_STROKE: f32 = 7.0;
const WM_APPLY_DONE: u32 = WM_APP + 1;
const WM_MOUSELEAVE: u32 = 0x02A3;

#[derive(Clone, Copy)]
struct Palette {
    background: u32,
    text: u32,
    muted: u32,
    off: u32,
    off_hover: u32,
    off_icon: u32,
    on: u32,
    on_hover: u32,
    on_icon: u32,
    dot_off: u32,
    danger: u32,
    shadow: f32,
}

const LIGHT: Palette = Palette {
    background: 0xFFFFFF,
    text: 0x111827,
    muted: 0x6B7280,
    off: 0xE5E7EB,
    off_hover: 0xD1D5DB,
    off_icon: 0x6B7280,
    on: 0x22C55E,
    on_hover: 0x16A34A,
    on_icon: 0xFFFFFF,
    dot_off: 0x9CA3AF,
    danger: 0xDC2626,
    shadow: 0.16,
};

const DARK: Palette = Palette {
    background: 0x18181B,
    text: 0xF4F4F5,
    muted: 0xA1A1AA,
    off: 0x27272A,
    off_hover: 0x3F3F46,
    off_icon: 0xA1A1AA,
    on: 0x22C55E,
    on_hover: 0x16A34A,
    on_icon: 0xFFFFFF,
    dot_off: 0x52525B,
    danger: 0xF87171,
    shadow: 0.5,
};

fn color(hex: u32, alpha: f32) -> D2D1_COLOR_F {
    D2D1_COLOR_F {
        r: ((hex >> 16) & 0xFF) as f32 / 255.0,
        g: ((hex >> 8) & 0xFF) as f32 / 255.0,
        b: (hex & 0xFF) as f32 / 255.0,
        a: alpha,
    }
}

fn circle(center: Vector2, radius: f32) -> D2D1_ELLIPSE {
    D2D1_ELLIPSE {
        point: center,
        radiusX: radius,
        radiusY: radius,
    }
}

fn wide(text: &str) -> Vec<u16> {
    text.encode_utf16().collect()
}

fn system_dark() -> bool {
    CURRENT_USER
        .open(r"Software\Microsoft\Windows\CurrentVersion\Themes\Personalize")
        .and_then(|key| key.get_u32("AppsUseLightTheme"))
        .is_ok_and(|light| light == 0)
}

struct Target {
    rt: ID2D1HwndRenderTarget,
    brush: ID2D1SolidColorBrush,
    shadow: ID2D1RadialGradientBrush,
}

struct App {
    hwnd: HWND,
    factory: ID2D1Factory,
    dwrite: IDWriteFactory,
    label_format: IDWriteTextFormat,
    status_format: IDWriteTextFormat,
    error_format: IDWriteTextFormat,
    icon_arc: ID2D1PathGeometry,
    round_stroke: ID2D1StrokeStyle,
    target: Option<Target>,
    host: Host,
    on: bool,
    server_running: bool,
    busy: bool,
    hover: bool,
    tracking_leave: bool,
    error: Option<String>,
    dark: bool,
}

thread_local! {
    static APP: RefCell<Option<App>> = const { RefCell::new(None) };
}

fn with_app<R>(f: impl FnOnce(&mut App) -> R) -> Option<R> {
    APP.with(|cell| {
        let mut app = cell.try_borrow_mut().ok()?;
        app.as_mut().map(f)
    })
}

impl App {
    fn new(hwnd: HWND) -> Result<Self> {
        unsafe {
            let factory: ID2D1Factory = D2D1CreateFactory(D2D1_FACTORY_TYPE_SINGLE_THREADED, None)?;
            let dwrite: IDWriteFactory = DWriteCreateFactory(DWRITE_FACTORY_TYPE_SHARED)?;
            let format = |weight: DWRITE_FONT_WEIGHT, size: f32| {
                dwrite.CreateTextFormat(
                    w!("Segoe UI"),
                    None,
                    weight,
                    DWRITE_FONT_STYLE_NORMAL,
                    DWRITE_FONT_STRETCH_NORMAL,
                    size,
                    w!("ko-kr"),
                )
            };
            let label_format = format(DWRITE_FONT_WEIGHT_SEMI_BOLD, 26.0)?;
            label_format.SetTextAlignment(DWRITE_TEXT_ALIGNMENT_CENTER)?;
            label_format.SetParagraphAlignment(DWRITE_PARAGRAPH_ALIGNMENT_CENTER)?;
            let status_format = format(DWRITE_FONT_WEIGHT_NORMAL, 13.0)?;
            let error_format = format(DWRITE_FONT_WEIGHT_NORMAL, 12.0)?;
            error_format.SetTextAlignment(DWRITE_TEXT_ALIGNMENT_CENTER)?;

            let icon_center = Vector2 {
                x: CENTER.x,
                y: CENTER.y + 4.0,
            };
            let gap = 40f32.to_radians();
            let point = |sign: f32| Vector2 {
                x: icon_center.x + sign * ICON_RADIUS * gap.sin(),
                y: icon_center.y - ICON_RADIUS * gap.cos(),
            };
            let icon_arc = factory.CreatePathGeometry()?;
            let sink = icon_arc.Open()?;
            sink.BeginFigure(point(1.0), D2D1_FIGURE_BEGIN_HOLLOW);
            sink.AddArc(&D2D1_ARC_SEGMENT {
                point: point(-1.0),
                size: D2D_SIZE_F {
                    width: ICON_RADIUS,
                    height: ICON_RADIUS,
                },
                rotationAngle: 0.0,
                sweepDirection: D2D1_SWEEP_DIRECTION_CLOCKWISE,
                arcSize: D2D1_ARC_SIZE_LARGE,
            });
            sink.EndFigure(D2D1_FIGURE_END_OPEN);
            sink.Close()?;

            let round_stroke = factory.CreateStrokeStyle(
                &D2D1_STROKE_STYLE_PROPERTIES {
                    startCap: D2D1_CAP_STYLE_ROUND,
                    endCap: D2D1_CAP_STYLE_ROUND,
                    dashCap: D2D1_CAP_STYLE_ROUND,
                    lineJoin: D2D1_LINE_JOIN_ROUND,
                    miterLimit: 10.0,
                    dashStyle: D2D1_DASH_STYLE_SOLID,
                    dashOffset: 0.0,
                },
                None,
            )?;

            let host = Host::locate();
            Ok(Self {
                hwnd,
                factory,
                dwrite,
                label_format,
                status_format,
                error_format,
                icon_arc,
                round_stroke,
                target: None,
                on: host.is_registered(),
                server_running: Host::is_server_running(),
                host,
                busy: false,
                hover: false,
                tracking_leave: false,
                error: None,
                dark: system_dark(),
            })
        }
    }

    fn palette(&self) -> Palette {
        if self.dark { DARK } else { LIGHT }
    }

    fn dpi(&self) -> f32 {
        unsafe { GetDpiForWindow(self.hwnd) as f32 }
    }

    fn create_target(&self) -> Result<Target> {
        unsafe {
            let mut rect = RECT::default();
            GetClientRect(self.hwnd, &mut rect)?;
            let dpi = self.dpi();
            let rt = self.factory.CreateHwndRenderTarget(
                &D2D1_RENDER_TARGET_PROPERTIES {
                    dpiX: dpi,
                    dpiY: dpi,
                    ..Default::default()
                },
                &D2D1_HWND_RENDER_TARGET_PROPERTIES {
                    hwnd: self.hwnd,
                    pixelSize: D2D_SIZE_U {
                        width: (rect.right - rect.left) as u32,
                        height: (rect.bottom - rect.top) as u32,
                    },
                    presentOptions: D2D1_PRESENT_OPTIONS_NONE,
                },
            )?;
            let brush = rt.CreateSolidColorBrush(&color(0, 1.0), None)?;

            let shadow = self.palette().shadow;
            let outer = RADIUS + 18.0;
            let stops = rt.CreateGradientStopCollection(
                &[
                    D2D1_GRADIENT_STOP {
                        position: RADIUS / outer,
                        color: color(0, shadow),
                    },
                    D2D1_GRADIENT_STOP {
                        position: 1.0,
                        color: color(0, 0.0),
                    },
                ],
                D2D1_GAMMA_2_2,
                D2D1_EXTEND_MODE_CLAMP,
            )?;
            let shadow = rt.CreateRadialGradientBrush(
                &D2D1_RADIAL_GRADIENT_BRUSH_PROPERTIES {
                    center: Vector2 {
                        x: CENTER.x,
                        y: CENTER.y + 6.0,
                    },
                    gradientOriginOffset: Vector2::default(),
                    radiusX: outer,
                    radiusY: outer,
                },
                None,
                &stops,
            )?;
            Ok(Target { rt, brush, shadow })
        }
    }

    fn paint(&mut self) {
        if self.target.is_none() {
            self.target = self.create_target().ok();
        }
        let Some(target) = &self.target else {
            return;
        };
        let palette = self.palette();
        let pressed_color = |base: u32, hover: u32| {
            if self.hover && !self.busy {
                hover
            } else {
                base
            }
        };
        let (fill, icon) = if self.on {
            (pressed_color(palette.on, palette.on_hover), palette.on_icon)
        } else {
            (
                pressed_color(palette.off, palette.off_hover),
                palette.off_icon,
            )
        };

        let rt = &target.rt;
        let brush = &target.brush;
        let result = unsafe {
            rt.BeginDraw();
            rt.Clear(Some(&color(palette.background, 1.0)));

            rt.FillEllipse(
                &circle(
                    Vector2 {
                        x: CENTER.x,
                        y: CENTER.y + 6.0,
                    },
                    RADIUS + 18.0,
                ),
                &target.shadow,
            );
            brush.SetOpacity(if self.busy { 0.6 } else { 1.0 });
            brush.SetColor(&color(fill, 1.0));
            rt.FillEllipse(&circle(CENTER, RADIUS), brush);
            brush.SetColor(&color(icon, 1.0));
            rt.DrawGeometry(&self.icon_arc, brush, ICON_STROKE, &self.round_stroke);
            rt.DrawLine(
                Vector2 {
                    x: CENTER.x,
                    y: CENTER.y - 34.0,
                },
                Vector2 {
                    x: CENTER.x,
                    y: CENTER.y - 4.0,
                },
                brush,
                ICON_STROKE,
                &self.round_stroke,
            );
            brush.SetOpacity(1.0);

            let label = match (self.busy, self.on) {
                (true, _) => "…",
                (false, true) => "ON",
                (false, false) => "OFF",
            };
            brush.SetColor(&color(palette.text, 1.0));
            rt.DrawText(
                &wide(label),
                &self.label_format,
                &D2D_RECT_F {
                    left: 0.0,
                    top: 272.0,
                    right: WIDTH,
                    bottom: 308.0,
                },
                brush,
                D2D1_DRAW_TEXT_OPTIONS_NONE,
                DWRITE_MEASURING_MODE_NATURAL,
            );

            self.draw_status(target, palette);

            if let Some(error) = &self.error {
                brush.SetColor(&color(palette.danger, 1.0));
                rt.DrawText(
                    &wide(error),
                    &self.error_format,
                    &D2D_RECT_F {
                        left: 24.0,
                        top: 388.0,
                        right: WIDTH - 24.0,
                        bottom: HEIGHT - 8.0,
                    },
                    brush,
                    D2D1_DRAW_TEXT_OPTIONS_NONE,
                    DWRITE_MEASURING_MODE_NATURAL,
                );
            }

            rt.EndDraw(None, None)
        };
        if result.is_err_and(|error| error.code() == D2DERR_RECREATE_TARGET) {
            self.target = None;
        }
    }

    fn draw_status(&self, target: &Target, palette: Palette) {
        const DOT: f32 = 8.0;
        const LINE_HEIGHT: f32 = 26.0;
        let lines = [
            ("Chrome · Edge · Whale", self.on, "등록됨", "미등록"),
            ("Firefox 서버", self.server_running, "실행 중", "중지됨"),
        ];
        let Ok(layouts) = lines
            .iter()
            .map(|&(label, active, on_text, off_text)| {
                let value = if active { on_text } else { off_text };
                Ok((self.layout(label)?, self.layout(value)?, active))
            })
            .collect::<Result<Vec<_>>>()
        else {
            return;
        };
        let width = |layout: &IDWriteTextLayout| {
            let mut metrics = DWRITE_TEXT_METRICS::default();
            let _ = unsafe { layout.GetMetrics(&mut metrics) };
            metrics.widthIncludingTrailingWhitespace
        };
        let block = layouts
            .iter()
            .map(|(label, value, _)| DOT + 8.0 + width(label) + 6.0 + width(value))
            .fold(0.0, f32::max);
        let left = (WIDTH - block) / 2.0;

        let rt = &target.rt;
        let brush = &target.brush;
        for (index, (label, value, active)) in layouts.iter().enumerate() {
            let top = 330.0 + index as f32 * LINE_HEIGHT;
            unsafe {
                brush.SetColor(&color(
                    if *active { palette.on } else { palette.dot_off },
                    1.0,
                ));
                rt.FillEllipse(
                    &circle(
                        Vector2 {
                            x: left + DOT / 2.0,
                            y: top + 9.5,
                        },
                        DOT / 2.0,
                    ),
                    brush,
                );
                let label_x = left + DOT + 8.0;
                brush.SetColor(&color(palette.muted, 1.0));
                rt.DrawTextLayout(
                    Vector2 { x: label_x, y: top },
                    label,
                    brush,
                    D2D1_DRAW_TEXT_OPTIONS_NONE,
                );
                brush.SetColor(&color(palette.text, 1.0));
                rt.DrawTextLayout(
                    Vector2 {
                        x: label_x + width(label) + 6.0,
                        y: top,
                    },
                    value,
                    brush,
                    D2D1_DRAW_TEXT_OPTIONS_NONE,
                );
            }
        }
    }

    fn layout(&self, text: &str) -> Result<IDWriteTextLayout> {
        unsafe {
            self.dwrite
                .CreateTextLayout(&wide(text), &self.status_format, WIDTH, 40.0)
        }
    }

    fn resize(&mut self) {
        let Some(target) = &self.target else {
            return;
        };
        let mut rect = RECT::default();
        unsafe {
            if GetClientRect(self.hwnd, &mut rect).is_ok() {
                let _ = target.rt.Resize(&D2D_SIZE_U {
                    width: (rect.right - rect.left) as u32,
                    height: (rect.bottom - rect.top) as u32,
                });
            }
        }
    }

    fn set_dpi(&mut self, dpi: f32) {
        if let Some(target) = &self.target {
            unsafe { target.rt.SetDpi(dpi, dpi) };
        }
    }

    fn invalidate(&self) {
        unsafe {
            let _ = InvalidateRect(Some(self.hwnd), None, false);
        }
    }

    fn mouse_move(&mut self, x: f32, y: f32) {
        let hover = self.hit(x, y);
        if hover != self.hover {
            self.hover = hover;
            self.invalidate();
        }
        if !self.tracking_leave {
            let mut event = TRACKMOUSEEVENT {
                cbSize: size_of::<TRACKMOUSEEVENT>() as u32,
                dwFlags: TME_LEAVE,
                hwndTrack: self.hwnd,
                dwHoverTime: 0,
            };
            self.tracking_leave = unsafe { TrackMouseEvent(&mut event) }.is_ok();
        }
    }

    fn mouse_leave(&mut self) {
        self.tracking_leave = false;
        if self.hover {
            self.hover = false;
            self.invalidate();
        }
    }

    fn hit(&self, x: f32, y: f32) -> bool {
        let scale = 96.0 / self.dpi();
        let (dx, dy) = (x * scale - CENTER.x, y * scale - CENTER.y);
        dx * dx + dy * dy <= RADIUS * RADIUS
    }

    fn apply(&mut self, enable: bool) {
        if self.busy {
            return;
        }
        self.busy = true;
        self.error = None;
        self.invalidate();

        let host = self.host.clone();
        let hwnd = self.hwnd.0 as isize;
        std::thread::spawn(move || {
            let result = if enable {
                host.enable()
            } else {
                host.disable()
            }
            .map_err(|error| error.to_string());
            let result = Box::into_raw(Box::new(result));
            let posted = unsafe {
                PostMessageW(
                    Some(HWND(hwnd as _)),
                    WM_APPLY_DONE,
                    WPARAM(0),
                    LPARAM(result as isize),
                )
            };
            if posted.is_err() {
                drop(unsafe { Box::from_raw(result) });
            }
        });
    }

    fn finish(&mut self, result: std::result::Result<(), String>) {
        self.busy = false;
        self.error = result.err();
        self.on = self.host.is_registered();
        self.server_running = Host::is_server_running();
        self.invalidate();
    }
}

fn apply_theme(hwnd: HWND, dark: bool) {
    let background = if dark { DARK } else { LIGHT }.background;
    let caption =
        COLORREF((background & 0xFF) << 16 | (background & 0xFF00) | (background >> 16) & 0xFF);
    unsafe {
        let _ = DwmSetWindowAttribute(
            hwnd,
            DWMWA_USE_IMMERSIVE_DARK_MODE,
            &BOOL::from(dark) as *const BOOL as _,
            size_of::<BOOL>() as u32,
        );
        let _ = DwmSetWindowAttribute(
            hwnd,
            DWMWA_CAPTION_COLOR,
            &caption as *const COLORREF as _,
            size_of::<COLORREF>() as u32,
        );
    }
}

fn place_window(hwnd: HWND) -> Result<()> {
    unsafe {
        let dpi = GetDpiForWindow(hwnd);
        let scale = dpi as f32 / 96.0;
        let mut rect = RECT {
            left: 0,
            top: 0,
            right: (WIDTH * scale).round() as i32,
            bottom: (HEIGHT * scale).round() as i32,
        };
        AdjustWindowRectExForDpi(
            &mut rect,
            window_style(),
            false,
            WINDOW_EX_STYLE::default(),
            dpi,
        )?;
        let (width, height) = (rect.right - rect.left, rect.bottom - rect.top);

        let mut monitor = MONITORINFO {
            cbSize: size_of::<MONITORINFO>() as u32,
            ..Default::default()
        };
        let _ = GetMonitorInfoW(
            MonitorFromWindow(hwnd, MONITOR_DEFAULTTONEAREST),
            &mut monitor,
        );
        let work = monitor.rcWork;
        SetWindowPos(
            hwnd,
            None,
            work.left + (work.right - work.left - width) / 2,
            work.top + (work.bottom - work.top - height) / 2,
            width,
            height,
            SWP_NOZORDER | SWP_NOACTIVATE,
        )
    }
}

fn window_style() -> windows::Win32::UI::WindowsAndMessaging::WINDOW_STYLE {
    WS_OVERLAPPED | WS_CAPTION | WS_SYSMENU | WS_MINIMIZEBOX
}

fn mouse_point(lparam: LPARAM) -> (f32, f32) {
    let x = (lparam.0 & 0xFFFF) as i16 as f32;
    let y = ((lparam.0 >> 16) & 0xFFFF) as i16 as f32;
    (x, y)
}

extern "system" fn wndproc(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    match msg {
        WM_PAINT => {
            let mut paint = PAINTSTRUCT::default();
            unsafe { BeginPaint(hwnd, &mut paint) };
            with_app(App::paint);
            let _ = unsafe { EndPaint(hwnd, &paint) };
            LRESULT(0)
        }
        WM_ERASEBKGND => LRESULT(1),
        WM_SIZE => {
            with_app(App::resize);
            LRESULT(0)
        }
        WM_DPICHANGED => {
            let dpi = (wparam.0 & 0xFFFF) as f32;
            with_app(|app| app.set_dpi(dpi));
            let rect = unsafe { &*(lparam.0 as *const RECT) };
            let _ = unsafe {
                SetWindowPos(
                    hwnd,
                    None,
                    rect.left,
                    rect.top,
                    rect.right - rect.left,
                    rect.bottom - rect.top,
                    SWP_NOZORDER | SWP_NOACTIVATE,
                )
            };
            LRESULT(0)
        }
        WM_MOUSEMOVE => {
            let (x, y) = mouse_point(lparam);
            with_app(|app| app.mouse_move(x, y));
            LRESULT(0)
        }
        WM_MOUSELEAVE => {
            with_app(App::mouse_leave);
            LRESULT(0)
        }
        WM_LBUTTONUP => {
            let (x, y) = mouse_point(lparam);
            with_app(|app| {
                if app.hit(x, y) {
                    app.apply(!app.on);
                }
            });
            LRESULT(0)
        }
        WM_KEYDOWN if wparam.0 == VK_SPACE.0 as usize || wparam.0 == VK_RETURN.0 as usize => {
            with_app(|app| app.apply(!app.on));
            LRESULT(0)
        }
        WM_SETCURSOR
            if (lparam.0 & 0xFFFF) as u32 == HTCLIENT
                && with_app(|app| app.hover && !app.busy).unwrap_or(false) =>
        {
            unsafe { SetCursor(LoadCursorW(None, IDC_HAND).ok()) };
            LRESULT(1)
        }
        WM_APPLY_DONE => {
            let result = unsafe { Box::from_raw(lparam.0 as *mut std::result::Result<(), String>) };
            with_app(|app| app.finish(*result));
            LRESULT(0)
        }
        WM_SETTINGCHANGE => {
            let dark = system_dark();
            let changed = with_app(|app| {
                let changed = app.dark != dark;
                if changed {
                    app.dark = dark;
                    app.target = None;
                    app.invalidate();
                }
                changed
            });
            if changed == Some(true) {
                apply_theme(hwnd, dark);
            }
            unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) }
        }
        WM_DESTROY => {
            unsafe { PostQuitMessage(0) };
            LRESULT(0)
        }
        _ => unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) },
    }
}

pub fn run() -> Result<()> {
    unsafe {
        let _ = SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
        let instance: HINSTANCE = GetModuleHandleW(None)?.into();
        let class_name = w!("chzzk-live-setup");
        RegisterClassExW(&WNDCLASSEXW {
            cbSize: size_of::<WNDCLASSEXW>() as u32,
            style: CS_HREDRAW | CS_VREDRAW,
            lpfnWndProc: Some(wndproc),
            hInstance: instance,
            hCursor: LoadCursorW(None, IDC_ARROW)?,
            lpszClassName: class_name,
            ..Default::default()
        });
        let hwnd = CreateWindowExW(
            WINDOW_EX_STYLE::default(),
            class_name,
            w!("chzzk-live"),
            window_style(),
            CW_USEDEFAULT,
            CW_USEDEFAULT,
            0,
            0,
            None,
            None,
            Some(instance),
            None,
        )?;

        let app = App::new(hwnd)?;
        let dark = app.dark;
        let resync = app.on && !app.server_running;
        APP.with(|cell| *cell.borrow_mut() = Some(app));
        apply_theme(hwnd, dark);
        place_window(hwnd)?;
        let _ = ShowWindow(hwnd, SW_SHOW);
        if resync {
            with_app(|app| app.apply(true));
        }

        let mut message = MSG::default();
        while GetMessageW(&mut message, None, 0, 0).as_bool() {
            let _ = TranslateMessage(&message);
            DispatchMessageW(&message);
        }
    }
    Ok(())
}
