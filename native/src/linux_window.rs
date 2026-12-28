// TODO 待审核
#![cfg(target_os = "linux")]

use gtk::{
    cairo::{RectangleInt, Region},
    gdk::{EventMask, WindowEdge},
    glib::{Propagation, object::Cast},
    prelude::{GtkWindowExt, WidgetExt, WidgetExtManual},
};

const CARD_INSET: f64 = 24.0;
const RESIZE_HANDLE_HALF: f64 = 4.0;

pub fn attach_handler(window: &tauri::WebviewWindow) {
    let result = window.with_webview(|webview| {
        let webview = webview.inner();

        if let Some(window) = webview
            .toplevel()
            .and_then(|widget| widget.downcast::<gtk::Window>().ok())
        {
            attach_input_shape_handler(&window);
        }

        webview.add_events(
            EventMask::BUTTON_PRESS_MASK
                | EventMask::BUTTON1_MOTION_MASK
                | EventMask::POINTER_MOTION_MASK,
        );

        webview.connect_button_press_event(move |webview, event| {
            if event.button() != 1 {
                return Propagation::Proceed;
            }

            let Some(window) = webview
                .toplevel()
                .and_then(|widget| widget.downcast::<gtk::Window>().ok())
            else {
                return Propagation::Proceed;
            };

            if window.is_decorated() || !window.is_resizable() || window.is_maximized() {
                return Propagation::Proceed;
            }

            let (x, y) = event.position();
            let width = f64::from(webview.allocated_width());
            let height = f64::from(webview.allocated_height());
            let Some(edge) = hit_test(x, y, width, height) else {
                return Propagation::Proceed;
            };

            let root = event.root();
            window.begin_resize_drag(edge, 1, root.0 as i32, root.1 as i32, event.time());

            Propagation::Stop
        });
    });

    if let Err(error) = result {
        log::error!("无法注册 Linux 窗口缩放处理器: {error}");
    }
}

fn attach_input_shape_handler(window: &gtk::Window) {
    update_input_region(window);

    let configure_window = window.clone();
    window.connect_configure_event(move |_, _| {
        update_input_region(&configure_window);
        false
    });

    let state_window = window.clone();
    window.connect_window_state_event(move |_, _| {
        update_input_region(&state_window);
        Propagation::Proceed
    });

    let map_window = window.clone();
    window.connect_map_event(move |_, _| {
        update_input_region(&map_window);
        Propagation::Proceed
    });

    let allocate_window = window.clone();
    window.connect_size_allocate(move |_, _| {
        update_input_region(&allocate_window);
    });
}

fn update_input_region(window: &gtk::Window) {
    let Some(gdk_window) = window.window() else {
        return;
    };

    let width = gdk_window.width();
    let height = gdk_window.height();
    if width <= 0 || height <= 0 {
        return;
    }

    let region = if window.is_maximized() {
        Region::create_rectangle(&RectangleInt::new(0, 0, width, height))
    } else {
        // Interactive area includes the card and the outer half of the resize handles.
        let inset = (CARD_INSET - RESIZE_HANDLE_HALF).round() as i32;
        let x = inset.min(width / 2);
        let y = inset.min(height / 2);
        let region_width = (width - x * 2).max(1);
        let region_height = (height - y * 2).max(1);
        Region::create_rectangle(&RectangleInt::new(x, y, region_width, region_height))
    };

    gdk_window.input_shape_combine_region(&region, 0, 0);
}

fn hit_test(x: f64, y: f64, width: f64, height: f64) -> Option<WindowEdge> {
    let near_left = (x - CARD_INSET).abs() <= RESIZE_HANDLE_HALF;
    let near_right = (x - (width - CARD_INSET)).abs() <= RESIZE_HANDLE_HALF;
    let near_top = (y - CARD_INSET).abs() <= RESIZE_HANDLE_HALF;
    let near_bottom = (y - (height - CARD_INSET)).abs() <= RESIZE_HANDLE_HALF;

    match (near_left, near_right, near_top, near_bottom) {
        (true, _, true, _) => Some(WindowEdge::NorthWest),
        (_, true, true, _) => Some(WindowEdge::NorthEast),
        (true, _, _, true) => Some(WindowEdge::SouthWest),
        (_, true, _, true) => Some(WindowEdge::SouthEast),
        (_, _, true, _) => Some(WindowEdge::North),
        (_, _, _, true) => Some(WindowEdge::South),
        (true, _, _, _) => Some(WindowEdge::West),
        (_, true, _, _) => Some(WindowEdge::East),
        _ => None,
    }
}
