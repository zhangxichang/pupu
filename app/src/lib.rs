#[cfg(not(any(
    target_os = "windows",
    target_os = "linux",
    target_os = "android",
    all(target_family = "wasm", target_os = "unknown"),
)))]
compile_error!("Unsupported target platform");

use std::{
    sync::Arc,
    time::{Duration, Instant},
};

use event::{AppEvent, Frame};
use eyre::Result;
use renderer::{DrawOutcome, Renderer};
use ui::Ui;
use winit::{
    application::ApplicationHandler,
    dpi::PhysicalSize,
    event::WindowEvent,
    event_loop::{ActiveEventLoop, ControlFlow, EventLoop},
    window::{Window, WindowAttributes, WindowId},
};

#[derive(Default)]
struct FrameScheduler {
    frame: Option<Frame>,
    dirty: bool,
    present_interval: Option<Duration>,
    last_present_at: Option<Instant>,
}
impl FrameScheduler {
    fn deliver(&mut self, frame: Frame) {
        self.frame.replace(frame);
        self.dirty = true;
    }
    fn is_dirty(&self) -> bool {
        self.dirty
    }
    fn clear_dirty(&mut self) {
        self.dirty = false;
    }
    fn next_present_at(&self) -> Option<Instant> {
        Some(self.last_present_at? + self.present_interval?)
    }
    fn next_retry_at(&self, now: Instant) -> Option<Instant> {
        self.present_interval.map(|interval| now + interval)
    }
    fn can_present(&self, now: Instant) -> bool {
        self.next_present_at()
            .is_none_or(|deadline| now >= deadline)
    }
    fn record_present(&mut self, now: Instant) {
        self.last_present_at = Some(now);
    }
    fn refresh_present_interval(&mut self, window: &Window) {
        if self.present_interval.is_some() {
            return;
        }
        if let Some(refresh_rate_millihertz) = window
            .current_monitor()
            .and_then(|monitor| monitor.refresh_rate_millihertz())
            .filter(|rate| *rate > 0)
        {
            self.present_interval = Some(Duration::from_secs(1000) / refresh_rate_millihertz);
        }
    }
}

struct App {
    window: Option<Arc<Window>>,
    renderer: Option<Renderer>,
    ui: Ui,
    frame_scheduler: FrameScheduler,
}
impl App {
    fn new(ui: Ui) -> Self {
        Self {
            window: None,
            renderer: None,
            ui,
            frame_scheduler: FrameScheduler::default(),
        }
    }
}
impl ApplicationHandler<AppEvent> for App {
    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        let window = Arc::new(
            event_loop
                .create_window(
                    WindowAttributes::default()
                        .with_title("Pupu")
                        .with_inner_size(PhysicalSize::new(800, 600)),
                )
                .expect("创建窗口失败"),
        );
        self.window.replace(window.clone());
        self.renderer
            .replace(Renderer::new(window).expect("渲染器创建失败"));
    }
    fn user_event(&mut self, event_loop: &ActiveEventLoop, event: AppEvent) {
        match event {
            AppEvent::Exit => event_loop.exit(),
            AppEvent::UiReady(frame) => {
                self.frame_scheduler.deliver(*frame);
                if let Some(window) = &self.window {
                    window.request_redraw();
                }
            }
        }
    }
    fn window_event(
        &mut self,
        event_loop: &ActiveEventLoop,
        _window_id: WindowId,
        event: WindowEvent,
    ) {
        match event {
            WindowEvent::CloseRequested => event_loop.exit(),
            WindowEvent::Resized(size) => {
                if let Some(renderer) = &mut self.renderer {
                    renderer.resize(size);
                }
                self.ui.resize(size);
            }
            WindowEvent::CursorMoved { position, .. } => self.ui.mouse_move(position),
            WindowEvent::MouseInput { state, button, .. } => self.ui.mouse_input(button, state),
            WindowEvent::RedrawRequested => {
                let (Some(renderer), Some(frame)) =
                    (&mut self.renderer, &self.frame_scheduler.frame)
                else {
                    return;
                };
                if !self.frame_scheduler.can_present(Instant::now()) {
                    return;
                }
                match renderer.draw(frame) {
                    Ok(DrawOutcome::ZeroSize) => (),
                    Ok(DrawOutcome::Timeout | DrawOutcome::Outdated) => {
                        if let Some(deadline) = self.frame_scheduler.next_retry_at(Instant::now()) {
                            event_loop.set_control_flow(ControlFlow::WaitUntil(deadline));
                        }
                    }
                    Ok(DrawOutcome::Rendered) => {
                        self.frame_scheduler.record_present(Instant::now());
                        self.frame_scheduler.clear_dirty();
                        event_loop.set_control_flow(ControlFlow::Wait);
                    }
                    Err(err) => log::error!("绘制失败: {:?}", err),
                }
            }
            _ => (),
        }
    }
    fn about_to_wait(&mut self, event_loop: &ActiveEventLoop) {
        let Some(window) = &self.window else {
            return;
        };
        self.frame_scheduler.refresh_present_interval(window);
        if !self.frame_scheduler.is_dirty() {
            return;
        }
        if let Some(deadline) = self.frame_scheduler.next_present_at()
            && Instant::now() < deadline
        {
            event_loop.set_control_flow(ControlFlow::WaitUntil(deadline));
            return;
        }
        window.request_redraw();
    }
}

pub fn main() -> Result<()> {
    let event_loop = EventLoop::<AppEvent>::with_user_event().build()?;
    let ui = Ui::new(event_loop.create_proxy());
    event_loop.run_app(&mut App::new(ui))?;
    Ok(())
}
