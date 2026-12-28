use super::App;
use egui::{Context, IconData, ViewportBuilder, ViewportCommand, ViewportId};
use egui_software_backend::{BufferMutRef, ColorFieldOrder, EguiSoftwareRender};
use std::time::{Duration, Instant};
use windows_sys::Win32::{Foundation::HWND, Graphics::Gdi::*, UI::WindowsAndMessaging::*};
use winit::{
    application::ApplicationHandler,
    event::WindowEvent,
    event_loop::{ActiveEventLoop, ControlFlow, EventLoop},
    raw_window_handle::{HasWindowHandle, RawWindowHandle},
    window::{Window, WindowId},
};
pub fn frame_style(index: i32, style: u32) -> u32 {
    match index {
        GWL_STYLE => (style & !(WS_CAPTION | WS_THICKFRAME)) | WS_POPUP,
        GWL_EXSTYLE => style & !(WS_EX_WINDOWEDGE | WS_EX_CLIENTEDGE),
        _ => style,
    }
}

pub fn apply_frame(hwnd: HWND) {
    unsafe {
        for index in [GWL_STYLE, GWL_EXSTYLE] {
            let style = GetWindowLongW(hwnd, index) as u32;
            let new = frame_style(index, style);
            if style != new {
                SetWindowLongW(hwnd, index, new as i32);
            }
        }
        SetWindowPos(
            hwnd,
            std::ptr::null_mut(),
            0,
            0,
            0,
            0,
            SWP_FRAMECHANGED
                | SWP_NOACTIVATE
                | SWP_NOMOVE
                | SWP_NOSIZE
                | SWP_NOZORDER
                | SWP_NOOWNERZORDER,
        );
    }
}

pub fn run() -> Result<(), Box<dyn std::error::Error>> {
    let events = EventLoop::<Instant>::with_user_event().build()?;
    let ctx = Context::default();
    let proxy = events.create_proxy();
    ctx.set_request_repaint_callback(move |r| {
        if let Some(at) = Instant::now().checked_add(r.delay) {
            let _ = proxy.send_event(at);
        }
    });
    let mut desktop = Desktop {
        ctx,
        frame: None,
        next: None,
        painted: Instant::now(),
    };
    events.run_app(&mut desktop)?;
    if let Some(frame) = desktop.frame.as_mut()
        && frame.app.p.updates
        && frame.app.updater.ready()
    {
        let _ = frame.app.updater.install(false, &[]);
    }
    Ok(())
}
struct Desktop {
    ctx: Context,
    frame: Option<Frame>,
    next: Option<Instant>,
    painted: Instant,
}
struct Frame {
    app: App,
    window: Window,
    input: egui_winit::State,
    painter: EguiSoftwareRender,
    pixels: Vec<[u8; 4]>,
    bounds: (u32, u32, bool),
}
impl Frame {
    fn draw(&mut self, ctx: &Context, events: &ActiveEventLoop) {
        let w = &self.window;
        let size = w.inner_size();
        if size.width == 0 || size.height == 0 || w.is_minimized() == Some(true) {
            return;
        }
        let mut raw = self.input.take_egui_input(w);
        egui_winit::update_viewport_info(
            raw.viewports.entry(ViewportId::ROOT).or_default(),
            ctx,
            w,
            false,
        );
        let mut output = ctx.run(raw, |ui| self.app.update(ui));
        self.input.handle_platform_output(w, output.platform_output);
        if let Some(v) = output.viewport_output.remove(&ViewportId::ROOT) {
            if v.commands
                .iter()
                .any(|c| matches!(c, ViewportCommand::Close))
            {
                events.exit();
                return;
            }
            egui_winit::process_viewport_commands(
                ctx,
                &mut Default::default(),
                v.commands,
                w,
                &mut Vec::new(),
            );
        }
        let (width, height) = (size.width, size.height);
        self.pixels.resize(width as usize * height as usize, [0; 4]);
        let mut buffer = BufferMutRef::new(&mut self.pixels, width as usize, height as usize);
        let meshes = ctx.tessellate(output.shapes, output.pixels_per_point);
        self.painter.render(
            &mut buffer,
            &meshes,
            &output.textures_delta,
            output.pixels_per_point,
        );
        let Ok(handle) = w.window_handle() else {
            return;
        };
        let RawWindowHandle::Win32(h) = handle.as_raw() else {
            return;
        };
        let hwnd = h.hwnd.get() as *mut _;
        unsafe {
            let bounds = (width, height, w.is_maximized());
            if self.bounds != bounds {
                let radius = if bounds.2 {
                    0
                } else {
                    (30. * w.scale_factor()) as i32
                };
                let region =
                    CreateRoundRectRgn(0, 0, width as i32 + 1, height as i32 + 1, radius, radius);
                if SetWindowRgn(hwnd, region, 0) == 0 {
                    DeleteObject(region);
                }
                self.bounds = bounds;
            }
            let info = BITMAPINFO {
                bmiHeader: BITMAPINFOHEADER {
                    biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
                    biWidth: width as i32,
                    biHeight: -(height as i32),
                    biPlanes: 1,
                    biBitCount: 32,
                    ..Default::default()
                },
                ..Default::default()
            };
            let dc = GetDC(hwnd);
            SetDIBitsToDevice(
                dc,
                0,
                0,
                width,
                height,
                0,
                0,
                0,
                height,
                self.pixels.as_ptr().cast(),
                &info,
                DIB_RGB_COLORS,
            );
            ReleaseDC(hwnd, dc);
        }
    }
}
impl ApplicationHandler<Instant> for Desktop {
    fn resumed(&mut self, events: &ActiveEventLoop) {
        if self.frame.is_some() {
            return;
        }
        let icon = IconData {
            rgba: include_bytes!(concat!(env!("OUT_DIR"), "/icon.rgba")).to_vec(),
            width: 64,
            height: 64,
        };
        let view = ViewportBuilder::default()
            .with_title("Sift")
            .with_icon(icon)
            .with_inner_size([398., 537.])
            .with_resizable(false)
            .with_maximize_button(false)
            .with_decorations(false)
            .with_has_shadow(false);
        let w =
            egui_winit::create_window(&self.ctx, events, &view).expect("Cannot create Sift window");
        let input = egui_winit::State::new(
            self.ctx.clone(),
            ViewportId::ROOT,
            &w,
            Some(w.scale_factor() as f32),
            w.theme(),
            None,
        );
        w.request_redraw();
        self.frame = Some(Frame {
            app: App::new(&self.ctx, &w),
            window: w,
            input,
            painter: EguiSoftwareRender::new(ColorFieldOrder::Bgra),
            pixels: vec![],
            bounds: (0, 0, false),
        });
    }
    fn window_event(&mut self, events: &ActiveEventLoop, _: WindowId, event: WindowEvent) {
        let Some(f) = &mut self.frame else { return };
        match event {
            WindowEvent::CloseRequested => {
                if f.app.p.close_tray && f.app.tray.added {
                    f.window.set_visible(false);
                } else {
                    events.exit()
                }
            }
            WindowEvent::RedrawRequested => {
                self.painted = Instant::now();
                f.draw(&self.ctx, events);
            }
            _ => {
                if f.input.on_window_event(&f.window, &event).repaint {
                    self.next = Some(Instant::now())
                }
            }
        }
    }
    fn user_event(&mut self, _: &ActiveEventLoop, at: Instant) {
        self.next = Some(self.next.map_or(at, |n| n.min(at)))
    }
    fn about_to_wait(&mut self, events: &ActiveEventLoop) {
        if let Some(f) = &mut self.frame {
            let ready = f.app.updater.ready();
            f.app.updater.poll(&self.ctx, f.app.p.updates);
            if !ready && f.app.updater.ready() {
                if f.app.p.notify {
                    f.app.tray.notify("Update ready. Open Sift to restart.");
                }
                self.next = Some(Instant::now())
            }
        }
        if let Some(f) = &mut self.frame {
            if f.app.tick(&self.ctx, &f.window) {
                events.exit();
                return;
            }
            let deadline = f.app.next;
            self.next = Some(self.next.map_or(deadline, |n| n.min(deadline)));
        }
        if let Some(t) = self.next
            && let Some(f) = &self.frame
        {
            let t = t.max(self.painted + Duration::from_millis(15));
            if Instant::now() < t {
                events.set_control_flow(ControlFlow::WaitUntil(t));
                return;
            }
            self.next = None;
            if f.window.is_minimized() != Some(true) && f.window.is_visible() != Some(false) {
                f.window.request_redraw()
            }
        }
        if let Some(f) = &self.frame {
            events.set_control_flow(ControlFlow::WaitUntil(f.app.next))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn caption_stays_off_across_style_changes() {
        let base = WS_SYSMENU | WS_MINIMIZEBOX | WS_VISIBLE;
        for extra in [0, WS_MINIMIZE, WS_DISABLED] {
            let style = frame_style(GWL_STYLE, base | extra | WS_CAPTION | WS_THICKFRAME);
            assert_eq!(style, base | extra | WS_POPUP);
            assert_eq!(frame_style(GWL_STYLE, style | WS_CAPTION), style);
        }
        let ext = WS_EX_TOPMOST | WS_EX_APPWINDOW;
        assert_eq!(frame_style(GWL_EXSTYLE, ext | WS_EX_WINDOWEDGE), ext);
    }
}
