#![cfg(any(target_os = "windows", target_os = "linux"))]

use slint::{
    ComponentHandle, Weak,
    platform::WindowEvent,
    winit_030::{WinitWindowAccessor, winit::window::ResizeDirection},
};

use crate::{Viewport, WindowResizeDirection, WindowState};

impl From<WindowResizeDirection> for ResizeDirection {
    fn from(value: WindowResizeDirection) -> Self {
        match value {
            WindowResizeDirection::NorthWest => Self::NorthWest,
            WindowResizeDirection::North => Self::North,
            WindowResizeDirection::NorthEast => Self::NorthEast,
            WindowResizeDirection::East => Self::East,
            WindowResizeDirection::SouthEast => Self::SouthEast,
            WindowResizeDirection::South => Self::South,
            WindowResizeDirection::SouthWest => Self::SouthWest,
            WindowResizeDirection::West => Self::West,
        }
    }
}

pub fn setup(viewport: &Viewport) {
    let state = viewport.global::<WindowState>();
    state.on_drag_window({
        let viewport = viewport.as_weak();
        move || drag(viewport.clone())
    });
    state.on_resize_window({
        let viewport = viewport.as_weak();
        move |direction| resize(viewport.clone(), direction)
    });
}

fn drag(viewport: Weak<Viewport>) {
    if let Some(viewport) = viewport.upgrade() {
        _ = viewport
            .window()
            .with_winit_window(|window| window.drag_window());
    }
    _ = viewport.upgrade_in_event_loop(|viewport| {
        _ = viewport
            .window()
            .dispatch_event_with_result(WindowEvent::PointerExited);
    });
}

fn resize(viewport: Weak<Viewport>, direction: WindowResizeDirection) {
    if let Some(viewport) = viewport.upgrade() {
        _ = viewport
            .window()
            .with_winit_window(|window| window.drag_resize_window(direction.into()));
    }
    _ = viewport.upgrade_in_event_loop(|viewport| {
        _ = viewport
            .window()
            .dispatch_event_with_result(WindowEvent::PointerExited);
    });
}
