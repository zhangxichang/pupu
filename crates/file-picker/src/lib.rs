use std::future::Future;

use bytes::{Bytes, BytesMut};
use eyre::Result;
use futures_core::Stream;
use futures_util::StreamExt;

pub mod android;
pub mod desktop;
pub mod web;

#[cfg(target_os = "android")]
pub use android::PickedFile;
#[cfg(any(target_os = "windows", target_os = "linux"))]
pub use desktop::PickedFile;
#[cfg(all(target_family = "wasm", target_os = "unknown"))]
pub use web::PickedFile;

pub trait FilePickerBackend {
    fn file_name(&self) -> String;
    fn read_stream(&self) -> impl Stream<Item = Result<Bytes>>;
    fn read_to_end(&self) -> impl Future<Output = Result<Bytes>> {
        async move {
            let mut stream = std::pin::pin!(self.read_stream());
            let mut bytes = BytesMut::new();
            while let Some(chunk) = stream.next().await {
                bytes.extend_from_slice(&chunk?);
            }
            Ok(bytes.freeze())
        }
    }
}

#[derive(Clone, Debug)]
pub struct FileFilter {
    pub name: Option<String>,
    #[cfg(any(
        target_os = "windows",
        target_os = "linux",
        all(target_family = "wasm", target_os = "unknown")
    ))]
    pub extensions: Vec<String>,
    #[cfg(target_os = "android")]
    pub mime_types: Vec<String>,
}

#[derive(Clone, Debug)]
pub struct PickOptions {
    pub title: Option<String>,
    pub filters: Vec<FileFilter>,
}
