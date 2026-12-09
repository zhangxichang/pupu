use vello::{Scene, peniko::Color};

pub struct Frame {
    pub scene: Scene,
    pub base_color: Option<Color>,
}

pub enum AppEvent {
    UiReady(Box<Frame>),
    Exit,
}
