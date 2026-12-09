mod build;
mod element;
mod font;
mod view;

use std::{panic::catch_unwind, thread};

use event::{AppEvent, Frame};
use eyre::Result;
use kurbo::Point;
use tokio::sync::mpsc;
use winit::{
    dpi::{PhysicalPosition, PhysicalSize},
    event::{ElementState, MouseButton},
    event_loop::EventLoopProxy,
};

use crate::view::View;

pub enum UiEvent {
    Resize(PhysicalSize<u32>),
    MouseMoved(PhysicalPosition<f64>),
    MouseInput {
        button: MouseButton,
        state: ElementState,
    },
}

#[derive(Default, Clone, Copy)]
struct MouseState {
    position: Option<Point>,
    left: bool,
    right: bool,
}

#[derive(Default)]
struct InputState {
    mouse_state: MouseState,
}
impl InputState {
    fn update(&mut self, event: &UiEvent) {
        match event {
            UiEvent::MouseMoved(position) => {
                self.mouse_state.position = Some(Point::new(position.x, position.y))
            }
            UiEvent::MouseInput { button, state } => match button {
                MouseButton::Left => self.mouse_state.left = state.is_pressed(),
                MouseButton::Right => self.mouse_state.right = state.is_pressed(),
                _ => (),
            },
            _ => (),
        }
    }
}

struct Host {
    event_rx: mpsc::UnboundedReceiver<UiEvent>,
    event_loop: EventLoopProxy<AppEvent>,
    event_batch: Vec<UiEvent>,
    view: View,
    input_state: InputState,
}
impl Host {
    fn new(
        event_rx: mpsc::UnboundedReceiver<UiEvent>,
        event_loop: EventLoopProxy<AppEvent>,
    ) -> Result<Self> {
        Ok(Self {
            event_rx,
            event_loop,
            event_batch: Vec::with_capacity(1024),
            view: build::view()?,
            input_state: InputState::default(),
        })
    }
    async fn run(mut self) {
        loop {
            let event_batch_capacity = self.event_batch.capacity();
            if self
                .event_rx
                .recv_many(&mut self.event_batch, event_batch_capacity)
                .await
                == 0
            {
                break;
            }
            let mut resize = None;
            for event in self.event_batch.drain(..) {
                self.input_state.update(&event);
                if let UiEvent::Resize(size) = event {
                    resize = Some(size);
                }
            }
            if let Some(size) = resize
                && let Err(err) = self.view.resize(size)
            {
                log::error!("UI 缩放失败: {:?}", err);
            }
            if let Err(err) = self.view.compute(&self.input_state) {
                log::error!("UI 更新失败: {:?}", err);
            }
            let scene = match self.view.make_scene() {
                Ok(scene) => scene,
                Err(err) => {
                    log::error!("UI 绘制失败: {:?}", err);
                    continue;
                }
            };
            _ = self
                .event_loop
                .send_event(AppEvent::UiReady(Box::new(Frame {
                    scene,
                    base_color: self.view.base_color(),
                })));
        }
    }
}

pub struct Ui {
    event_tx: mpsc::UnboundedSender<UiEvent>,
}
impl Ui {
    pub fn new(event_loop: EventLoopProxy<AppEvent>) -> Self {
        let (event_tx, event_rx) = mpsc::unbounded_channel::<UiEvent>();
        thread::spawn(move || {
            match tokio::runtime::Builder::new_current_thread()
                .enable_all()
                .build()
            {
                Ok(tokio_runtime) => {
                    if let Err(err) =
                        catch_unwind(|| match Host::new(event_rx, event_loop.clone()) {
                            Ok(host) => tokio_runtime.block_on(host.run()),
                            Err(err) => log::error!("UI 线程主机创建失败: {:?}", err),
                        })
                    {
                        let err = err
                            .downcast_ref::<&str>()
                            .copied()
                            .or_else(|| err.downcast_ref::<String>().map(String::as_str))
                            .unwrap_or("<非字符串错误类型>");
                        log::error!("{}", err);
                    }
                }
                Err(err) => log::error!("UI 线程运行时创建失败: {}", err),
            }
            _ = event_loop.send_event(AppEvent::Exit);
        });
        Self { event_tx }
    }
    fn send(&self, event: UiEvent) {
        if let Err(err) = self.event_tx.send(event) {
            log::error!("发送 UI 事件失败: {}", err);
        }
    }
    pub fn resize(&mut self, size: PhysicalSize<u32>) {
        if size.width == 0 || size.height == 0 {
            return;
        }
        self.send(UiEvent::Resize(size));
    }
    pub fn mouse_move(&mut self, position: PhysicalPosition<f64>) {
        self.send(UiEvent::MouseMoved(position));
    }
    pub fn mouse_input(&mut self, button: MouseButton, state: ElementState) {
        self.send(UiEvent::MouseInput { button, state });
    }
}
