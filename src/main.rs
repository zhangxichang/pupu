#![cfg(any(target_os = "windows", target_os = "linux"))]
#![cfg_attr(
    all(target_os = "windows", not(debug_assertions)),
    windows_subsystem = "windows"
)]

fn main() {
    env_logger::builder()
        .filter_level(log::LevelFilter::Info)
        .parse_default_env()
        .init();
    if let Err(err) = app::main() {
        log::error!("程序运行出错: {:?}", err);
    }
}
