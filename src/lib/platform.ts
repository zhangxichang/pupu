let api: typeof import("@tauri-apps/api/window") | undefined;
if (import.meta.env.TAURI_ENV_PLATFORM !== undefined) {
  api = await import("@tauri-apps/api/window");
}

export type Platform = "desktop" | "web" | "mobile";

export function get_window() {
  if (api) {
    return api.getCurrentWindow();
  }
}

export function get_platform(): Platform {
  const platform = import.meta.env.TAURI_ENV_PLATFORM;
  if (platform === "windows" || platform === "linux" || platform === "macos") {
    return "desktop";
  }
  if (platform === "android" || platform === "ios") {
    return "mobile";
  }
  return "web";
}
