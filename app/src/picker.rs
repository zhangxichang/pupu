use bytes::Bytes;
use eyre::Result;
use file_picker::{FileFilter, FilePickerBackend, PickOptions, PickedFile};
use image::ImageFormat;

pub async fn pick_image_file() -> Result<Option<Bytes>> {
    let options = {
        #[cfg(any(
            target_os = "windows",
            target_os = "linux",
            all(target_family = "wasm", target_os = "unknown")
        ))]
        {
            PickOptions {
                title: Some("选择头像".to_string()),
                filters: vec![FileFilter {
                    name: Some("图片".to_string()),
                    extensions: image_extensions(),
                }],
            }
        }
        #[cfg(target_os = "android")]
        {
            PickOptions {
                title: None,
                filters: vec![FileFilter {
                    name: None,
                    mime_types: image_mime_types(),
                }],
            }
        }
    };
    let Some(file) = PickedFile::open(options).await? else {
        return Ok(None);
    };
    Ok(Some(file.read_to_end().await?))
}

#[cfg(any(
    target_os = "windows",
    target_os = "linux",
    all(target_family = "wasm", target_os = "unknown")
))]
fn image_extensions() -> Vec<String> {
    let mut extensions = ImageFormat::all()
        .filter(|format| format.reading_enabled() && *format != ImageFormat::Avif)
        .flat_map(|format| {
            format
                .extensions_str()
                .iter()
                .map(|extension| (*extension).to_string())
        })
        .collect::<Vec<String>>();
    extensions.sort_unstable();
    extensions.dedup();
    extensions
}

#[cfg(target_os = "android")]
fn image_mime_types() -> Vec<String> {
    let mut mime_types = ImageFormat::all()
        .filter(|format| {
            format.reading_enabled()
                && *format != ImageFormat::Avif
                && *format != ImageFormat::Farbfeld
        })
        .map(|format| format.to_mime_type().to_string())
        .collect::<Vec<String>>();
    mime_types.sort_unstable();
    mime_types.dedup();
    mime_types
}
