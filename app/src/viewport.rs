mod auth;
mod markdown_block;
mod platform;
mod version;
mod window;

use eyre::Result;

use crate::{
    Viewport,
    data::load_data,
    store::{Store, StoreDirtyScopesNotifier},
};

pub async fn setup(
    store: &Store,
    store_dirty_scopes_notifier: &StoreDirtyScopesNotifier,
) -> Result<Viewport> {
    let viewport = Viewport::new()?;
    platform::setup(&viewport);
    #[cfg(any(target_os = "windows", target_os = "linux"))]
    window::setup(&viewport);
    #[cfg(any(target_os = "android", target_os = "windows", target_os = "linux"))]
    version::setup(&viewport);
    auth::setup(&viewport, store, store_dirty_scopes_notifier);
    markdown_block::setup(&viewport);
    load_data(&viewport);
    Ok(viewport)
}
