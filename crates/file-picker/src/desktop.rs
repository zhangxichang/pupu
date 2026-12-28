#![cfg(any(target_os = "windows", target_os = "linux"))]

use std::path::PathBuf;

use bytes::{Bytes, BytesMut};
use eyre::Result;
use futures_core::Stream;
use tokio::io::AsyncReadExt;

use crate::{FilePickerBackend, PickOptions};

#[derive(Clone)]
pub struct PickedFile {
    path: PathBuf,
}
impl PickedFile {
    pub async fn open(options: PickOptions) -> Result<Option<Self>> {
        let mut dialog = rfd::AsyncFileDialog::new();
        if let Some(title) = options.title {
            dialog = dialog.set_title(title);
        }
        for filter in options.filters {
            dialog = dialog.add_filter(filter.name.unwrap_or_default(), &filter.extensions);
        }
        let Some(handle) = dialog.pick_file().await else {
            return Ok(None);
        };
        Ok(Some(Self {
            path: handle.path().to_path_buf(),
        }))
    }
}
impl FilePickerBackend for PickedFile {
    fn file_name(&self) -> String {
        self.path
            .file_name()
            .map(|name| name.to_string_lossy().into())
            .unwrap_or_else(|| "文件".to_string())
    }
    fn read_stream(&self) -> impl Stream<Item = Result<Bytes>> {
        async_stream::try_stream! {
            const CHUNK_SIZE: usize = 64 * 1024;
            let mut file = tokio::fs::File::open(&self.path).await?;
            loop {
                let mut chunk = BytesMut::with_capacity(CHUNK_SIZE);
                let read = file.read_buf(&mut chunk).await?;
                if read == 0 {
                    break;
                }
                yield chunk.freeze();
            }
        }
    }
}
