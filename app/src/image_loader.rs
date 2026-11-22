use std::cell::RefCell;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Duration;

use base64::Engine;
use slint::{Model, VecModel};

use crate::{MarkdownBlock, MarkdownBlockKind, MarkdownImageState};

const MAX_REMOTE_BYTES: u64 = 10 * 1024 * 1024;
const REMOTE_TIMEOUT: Duration = Duration::from_secs(15);

struct Pending {
    model: Rc<VecModel<MarkdownBlock>>,
    index: usize,
}

thread_local! {
    static PENDING: RefCell<HashMap<u64, Pending>> = RefCell::new(HashMap::new());
}

static NEXT_ID: AtomicU64 = AtomicU64::new(1);

pub enum ImageSyncLoad {
    Remote,
    Done(Result<slint::Image, String>),
}

pub fn image_load_sync(source: &str) -> ImageSyncLoad {
    let source = source.trim();
    if source.is_empty() {
        return ImageSyncLoad::Done(Err("图片地址为空".to_string()));
    }

    if let Some(data) = source.strip_prefix("data:") {
        return ImageSyncLoad::Done(load_data_uri(data));
    }

    if source.starts_with("http://") || source.starts_with("https://") {
        return ImageSyncLoad::Remote;
    }

    if source.starts_with("file:") {
        return ImageSyncLoad::Done(load_file_url(source));
    }

    if source.contains("://") {
        return ImageSyncLoad::Done(Err(format!("不支持的图片地址: {}", source)));
    }

    ImageSyncLoad::Done(load_path(Path::new(source)))
}

pub fn image_schedule(model: &Rc<VecModel<MarkdownBlock>>) {
    for (index, source) in pending_remote(model) {
        let id = NEXT_ID.fetch_add(1, Ordering::Relaxed);
        PENDING.with(|pending| {
            pending.borrow_mut().insert(
                id,
                Pending {
                    model: Rc::clone(model),
                    index,
                },
            );
        });

        #[cfg(any(target_os = "windows", target_os = "linux", target_os = "android"))]
        std::thread::spawn(move || {
            let result = fetch_remote(&source);
            _ = slint::invoke_from_event_loop(move || apply_fetched(id, result));
        });

        #[cfg(not(any(target_os = "windows", target_os = "linux", target_os = "android")))]
        {
            let result = fetch_remote(&source);
            _ = slint::invoke_from_event_loop(move || apply_fetched(id, result));
        }
    }
}

fn pending_remote(model: &VecModel<MarkdownBlock>) -> Vec<(usize, String)> {
    (0..model.row_count())
        .filter_map(|index| {
            let block = model.row_data(index)?;
            (block.kind == MarkdownBlockKind::Image
                && block.image_state == MarkdownImageState::Loading)
                .then(|| (index, block.image_source.to_string()))
        })
        .collect()
}

fn apply_fetched(id: u64, result: Result<Vec<u8>, String>) {
    let pending = PENDING.with(|pending| pending.borrow_mut().remove(&id));
    let Some(pending) = pending else {
        return;
    };

    let mut block = pending.model.row_data(pending.index).unwrap_or_default();
    apply_result(&mut block, result);
    if block.image_state == MarkdownImageState::Ready {
        log::debug!("网络图片加载完成: {}", block.image_source);
    }
    pending.model.set_row_data(pending.index, block);
}

fn apply_result(block: &mut MarkdownBlock, result: Result<Vec<u8>, String>) {
    let image = result.and_then(|bytes| {
        slint::Image::load_from_data(&bytes, None).map_err(|_| "图片解码失败".to_string())
    });

    match image {
        Ok(image) => {
            block.image = image;
            block.image_state = MarkdownImageState::Ready;
        }
        Err(err) => {
            log::debug!("网络图片加载失败: {}", err);
            block.image_state = MarkdownImageState::Failed;
        }
    }
}

fn load_data_uri(data: &str) -> Result<slint::Image, String> {
    let (metadata, payload) = data
        .split_once(',')
        .ok_or_else(|| "图片 data URI 缺少数据".to_string())?;

    let mime = metadata
        .split(';')
        .next()
        .unwrap_or_default()
        .trim()
        .to_ascii_lowercase();
    let is_base64 = metadata
        .split(';')
        .any(|part| part.eq_ignore_ascii_case("base64"));

    let bytes = if is_base64 {
        base64::engine::general_purpose::STANDARD
            .decode(payload)
            .or_else(|_| base64::engine::general_purpose::STANDARD_NO_PAD.decode(payload))
            .map_err(|_| "图片 data URI 编码无效".to_string())?
    } else {
        percent_decode(payload)
    };

    if bytes.is_empty() {
        return Err("图片数据为空".to_string());
    }

    slint::Image::load_from_data(&bytes, format_hint(&mime)).map_err(|_| "图片解码失败".to_string())
}

fn load_file_url(url: &str) -> Result<slint::Image, String> {
    let rest = url
        .strip_prefix("file://")
        .or_else(|| url.strip_prefix("file:"))
        .unwrap_or_default();
    let rest = rest.split(['?', '#']).next().unwrap_or_default();
    let path = String::from_utf8_lossy(&percent_decode(rest)).into_owned();

    #[cfg(target_os = "windows")]
    let path = {
        let mut path = path;
        let bytes = path.as_bytes();
        if bytes.len() >= 3 && bytes[0] == b'/' && bytes[2] == b':' {
            path.remove(0);
        }
        path
    };

    load_path(&PathBuf::from(path))
}

fn load_path(path: &Path) -> Result<slint::Image, String> {
    if !path.is_file() {
        return Err(format!("无法加载图片: {}", path.display()));
    }

    slint::Image::load_from_path(path).map_err(|_| format!("无法加载图片: {}", path.display()))
}

fn format_hint(mime: &str) -> Option<&'static str> {
    match mime {
        "image/png" => Some("png"),
        "image/jpeg" | "image/jpg" => Some("jpg"),
        "image/svg+xml" => Some("svg"),
        "image/gif" => Some("gif"),
        "image/webp" => Some("webp"),
        "image/bmp" => Some("bmp"),
        "image/tiff" => Some("tiff"),
        "image/avif" => Some("avif"),
        _ => None,
    }
}

fn percent_decode(value: &str) -> Vec<u8> {
    let bytes = value.as_bytes();
    let mut decoded = Vec::with_capacity(bytes.len());
    let mut index = 0;

    while index < bytes.len() {
        if bytes[index] == b'%'
            && let (Some(high), Some(low)) = (
                bytes.get(index + 1).and_then(|byte| hex_digit(*byte)),
                bytes.get(index + 2).and_then(|byte| hex_digit(*byte)),
            )
        {
            decoded.push((high << 4) | low);
            index += 3;
            continue;
        }

        decoded.push(bytes[index]);
        index += 1;
    }

    decoded
}

fn hex_digit(byte: u8) -> Option<u8> {
    match byte {
        b'0'..=b'9' => Some(byte - b'0'),
        b'a'..=b'f' => Some(byte - b'a' + 10),
        b'A'..=b'F' => Some(byte - b'A' + 10),
        _ => None,
    }
}

#[cfg(any(target_os = "windows", target_os = "linux", target_os = "android"))]
pub fn fetch_remote(url: &str) -> Result<Vec<u8>, String> {
    let agent: ureq::Agent = ureq::Agent::config_builder()
        .timeout_global(Some(REMOTE_TIMEOUT))
        .user_agent(concat!("pupu/", env!("CARGO_PKG_VERSION")))
        .build()
        .into();

    let mut response = agent
        .get(url)
        .call()
        .map_err(|err| format!("下载图片失败: {}", err))?;
    response
        .body_mut()
        .with_config()
        .limit(MAX_REMOTE_BYTES)
        .read_to_vec()
        .map_err(|err| format!("读取图片失败: {}", err))
}

#[cfg(not(any(target_os = "windows", target_os = "linux", target_os = "android")))]
pub fn fetch_remote(_url: &str) -> Result<Vec<u8>, String> {
    Err("当前平台暂不支持下载网络图片".to_string())
}
