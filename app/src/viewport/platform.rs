use slint::ComponentHandle;

use crate::{AppPlatform, PlatformState, Viewport};

pub fn setup(viewport: &Viewport) {
    let state = viewport.global::<PlatformState>();
    #[cfg(any(target_os = "windows", target_os = "linux"))]
    state.set_platform(AppPlatform::Desktop);
    #[cfg(target_os = "android")]
    state.set_platform(AppPlatform::Mobile);
    #[cfg(all(target_family = "wasm", target_os = "unknown"))]
    state.set_platform(AppPlatform::Web);
}
