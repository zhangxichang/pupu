use std::sync::Arc;

use event::Frame;
use eyre::{Result, eyre};
use vello::{
    AaConfig, RenderParams, RendererOptions,
    peniko::Color,
    util::{RenderContext, RenderSurface},
    wgpu::{CommandEncoderDescriptor, CurrentSurfaceTexture, PresentMode, TextureViewDescriptor},
};
use winit::{dpi::PhysicalSize, window::Window};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DrawOutcome {
    Timeout,
    Outdated,
    ZeroSize,
    Rendered,
}

pub struct Renderer {
    render_context: RenderContext,
    render_surface: RenderSurface<'static>,
    surface_size: PhysicalSize<u32>,
    renderer: vello::Renderer,
}
impl Renderer {
    pub fn new(window: Arc<Window>) -> Result<Self> {
        let surface_size = window.inner_size();
        let mut render_context = RenderContext::new();
        let render_surface = pollster::block_on(render_context.create_surface(
            window,
            surface_size.width,
            surface_size.height,
            PresentMode::AutoVsync,
        ))?;
        let renderer = vello::Renderer::new(
            &render_context.devices[render_surface.dev_id].device,
            RendererOptions::default(),
        )?;
        Ok(Self {
            render_context,
            render_surface,
            surface_size,
            renderer,
        })
    }
    pub fn resize(&mut self, size: PhysicalSize<u32>) {
        self.surface_size = size;
        if size.width == 0 || size.height == 0 {
            return;
        }
        self.render_context
            .resize_surface(&mut self.render_surface, size.width, size.height);
    }
    pub fn draw(&mut self, frame: &Frame) -> Result<DrawOutcome> {
        if self.surface_size.width == 0 || self.surface_size.height == 0 {
            return Ok(DrawOutcome::ZeroSize);
        }
        let surface_texture = match self.render_surface.surface.get_current_texture() {
            CurrentSurfaceTexture::Success(surface_texture)
            | CurrentSurfaceTexture::Suboptimal(surface_texture) => surface_texture,
            CurrentSurfaceTexture::Timeout | CurrentSurfaceTexture::Occluded => {
                return Ok(DrawOutcome::Timeout);
            }
            CurrentSurfaceTexture::Outdated | CurrentSurfaceTexture::Lost => {
                self.render_context.configure_surface(&self.render_surface);
                return Ok(DrawOutcome::Outdated);
            }
            CurrentSurfaceTexture::Validation => {
                return Err(eyre!("获取 surface texture 失败: validation error"));
            }
        };
        let device_handle = &self.render_context.devices[self.render_surface.dev_id];
        self.renderer.render_to_texture(
            &device_handle.device,
            &device_handle.queue,
            &frame.scene,
            &self.render_surface.target_view,
            &RenderParams {
                width: self.render_surface.config.width,
                height: self.render_surface.config.height,
                base_color: frame.base_color.unwrap_or(Color::BLACK),
                antialiasing_method: AaConfig::Area,
            },
        )?;
        let mut encoder = device_handle
            .device
            .create_command_encoder(&CommandEncoderDescriptor::default());
        self.render_surface.blitter.copy(
            &device_handle.device,
            &mut encoder,
            &self.render_surface.target_view,
            &surface_texture
                .texture
                .create_view(&TextureViewDescriptor::default()),
        );
        device_handle.queue.submit(Some(encoder.finish()));
        device_handle.queue.present(surface_texture);
        Ok(DrawOutcome::Rendered)
    }
}
