use eyre::Result;
use peniko::Color;

use crate::{
    element::{ElementBuilder, Style},
    view::View,
};

pub fn view() -> Result<View> {
    let view = View::new(ElementBuilder {
        layout_style: taffy::Style {
            flex_direction: taffy::FlexDirection::Column,
            size: taffy::Size {
                width: taffy::Dimension::percent(1.),
                height: taffy::Dimension::percent(1.),
            },
            ..Default::default()
        },
        style: Style {
            background_color: Color::WHITE,
            ..Default::default()
        },
    })?;
    Ok(view)
}
