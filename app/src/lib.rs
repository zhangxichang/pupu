#[cfg(not(any(
    target_os = "windows",
    target_os = "linux",
    target_os = "android",
    all(target_family = "wasm", target_os = "unknown"),
)))]
compile_error!("Unsupported target platform");

mod data;
mod image_loader;
mod picker;
mod store;
mod viewport;

use std::{borrow::Cow, rc::Rc};

use eyre::Result;
use paths::AppPaths;
use slint::{ComponentHandle, fontique_012};
use store::{Store, StoreDirtyScopesNotifier};

slint::include_modules!();

pub struct AppConfig {
    pub paths: AppPaths,
    pub font_data: Cow<'static, [u8]>,
    #[cfg(all(target_family = "wasm", target_os = "unknown"))]
    pub storage_worker_url: String,
}

pub async fn main(config: AppConfig) -> Result<()> {
    let backend = slint::BackendSelector::new();
    #[cfg(any(target_os = "windows", target_os = "linux"))]
    let backend = backend
        .backend_name("winit".to_string())
        .renderer_name("skia".to_string())
        .with_winit_window_attributes_hook(|attributes| attributes.with_transparent(true));
    #[cfg(any(target_os = "windows", target_os = "linux", target_os = "android"))]
    let backend = {
        use slint::wgpu_30::{WGPUConfiguration, WGPUSettings, wgpu};

        let mut settings = WGPUSettings::default();
        #[cfg(target_os = "windows")]
        {
            settings.backends = wgpu::Backends::DX12;
            settings.backend_options.dx12.presentation_system =
                wgpu::Dx12SwapchainKind::DxgiFromVisual;
        }
        #[cfg(target_os = "linux")]
        {
            settings.backends = wgpu::Backends::VULKAN;
        }
        #[cfg(target_os = "android")]
        {
            settings.backends = wgpu::Backends::VULKAN;
            settings.power_preference = wgpu::PowerPreference::LowPower;
        }
        backend.require_wgpu_30(WGPUConfiguration::Automatic(settings))
    };
    backend.select()?;
    let blob = match config.font_data {
        Cow::Borrowed(data) => fontique_012::fontique::Blob::new(std::sync::Arc::new(data)),
        Cow::Owned(data) => fontique_012::fontique::Blob::new(std::sync::Arc::new(data)),
    };
    if fontique_012::shared_collection()
        .register_fonts(blob, None)
        .is_empty()
    {
        return Err(eyre::eyre!("字体注册失败"));
    }
    #[cfg(all(target_family = "wasm", target_os = "unknown"))]
    storage::web::init(config.storage_worker_url);
    let store_dirty_scopes_notifier = Rc::new(StoreDirtyScopesNotifier::default());
    let store = Store::open(
        Rc::downgrade(&store_dirty_scopes_notifier),
        config.paths.data_dir,
    )
    .await?;
    let viewport = viewport::setup(&store, &store_dirty_scopes_notifier).await?;
    #[cfg(all(target_family = "wasm", target_os = "unknown"))]
    {
        use slint::RenderingState;

        let mut first_frame = true;
        viewport.window().set_rendering_notifier(move |state, _| {
            if !first_frame || !matches!(state, RenderingState::AfterRendering) {
                return;
            }
            first_frame = false;
            ready_notify::notify_ready();
        })?;
    }
    viewport.run()?;
    Ok(())
}
