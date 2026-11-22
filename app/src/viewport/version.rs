#![cfg(any(target_os = "android", target_os = "windows", target_os = "linux"))]

use slint::{ComponentHandle, SharedString};

use crate::{Version, Viewport};

pub fn setup(viewport: &Viewport) {
    let state = viewport.global::<Version>();
    state.set_app_version(env!("APP_VERSION").into());
    state.on_get_latest_version(get_latest_version);
    state.on_compare_versions(compare_versions);
}

fn get_latest_version() -> SharedString {
    "0.2.0".into()
}

fn compare_versions(a: SharedString, b: SharedString) -> i32 {
    let ordering = match (
        semver::Version::parse(a.as_str()),
        semver::Version::parse(b.as_str()),
    ) {
        (Ok(a), Ok(b)) => a.cmp(&b),
        _ => std::cmp::Ordering::Equal,
    };
    match ordering {
        std::cmp::Ordering::Less => -1,
        std::cmp::Ordering::Equal => 0,
        std::cmp::Ordering::Greater => 1,
    }
}
