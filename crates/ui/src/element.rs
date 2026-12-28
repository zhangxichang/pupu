use derivative::Derivative;
use eyre::{Result, eyre};
use kurbo::{Affine, Rect, Vec2};
use peniko::{Color, Fill};
use skrifa::Font;
use vello::Scene;

use crate::{
    MouseState,
    font::{FONT_DATA_MI_SANS_VF, FontExt},
};

#[derive(Default, Clone, Copy, Debug, PartialEq, Eq)]
pub enum TextAlign {
    #[default]
    Left,
    Center,
    Right,
}

#[derive(Derivative)]
#[derivative(Default)]
pub struct TextStyle {
    pub text: String,
    pub text_align: TextAlign,
    #[derivative(Default(value = "16."))]
    pub font_size: f32,
    #[derivative(Default(value = "20."))]
    pub line_height: f32,
    #[derivative(Default(value = "400."))]
    pub font_weight: f32,
}

#[derive(Derivative)]
#[derivative(Default)]
pub struct Style {
    #[derivative(Default(value = "Color::TRANSPARENT"))]
    pub background_color: Color,
    #[derivative(Default(value = "Color::BLACK"))]
    pub color: Color,
    pub text_style: TextStyle,
}

#[derive(Default)]
pub struct ElementBuilder {
    pub layout_style: taffy::Style,
    pub style: Style,
}
impl ElementBuilder {
    pub fn into_taffy_node(self, taffy: &mut taffy::TaffyTree<Element>) -> Result<taffy::NodeId> {
        Ok(taffy.new_leaf_with_context(
            self.layout_style,
            Element {
                style: self.style,
                ..Default::default()
            },
        )?)
    }
}

#[derive(Default)]
pub struct Element {
    pub style: Style,
    pub rect: Rect,
    pub mouse_state: MouseState,
}
impl Element {
    pub fn reset(&mut self) {
        self.mouse_state = MouseState::default();
    }
    pub fn hit(&mut self, mouse_state: MouseState) {
        self.mouse_state = MouseState {
            position: mouse_state
                .position
                .map(|position| position - Vec2::new(self.rect.x0, self.rect.y0)),
            left: mouse_state.left,
            right: mouse_state.right,
        };
    }
    pub fn paint(&self, scene: &mut Scene) -> Result<()> {
        scene.push_clip_layer(Fill::NonZero, Affine::default(), &self.rect);
        let result = self.paint_content(scene);
        scene.pop_layer();
        result
    }
    fn paint_content(&self, scene: &mut Scene) -> Result<()> {
        if self.style.background_color.components[3] > 0. {
            scene.fill(
                Fill::default(),
                Affine::default(),
                self.style.background_color,
                None,
                &self.rect,
            );
        }
        if !self.style.text_style.text.trim().is_empty() {
            let font = Font::new(
                FONT_DATA_MI_SANS_VF.data.as_ref(),
                FONT_DATA_MI_SANS_VF.index,
            )
            .ok_or_else(|| eyre!("MiSans VF.ttf 无法加载"))?
            .instance_builder()
            .variations([("wght", self.style.text_style.font_weight)])
            .build();
            let normalized_coords = font
                .normalized_coords()
                .iter()
                .map(|coord| coord.to_bits())
                .collect::<Vec<_>>();
            let (transform, glyphs) = font.layout(&self.style.text_style, self.rect);
            scene
                .draw_glyphs(&FONT_DATA_MI_SANS_VF)
                .normalized_coords(&normalized_coords)
                .brush(self.style.color)
                .transform(transform)
                .draw(Fill::default(), glyphs.into_iter());
        }
        Ok(())
    }
}
