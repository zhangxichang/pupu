#![cfg(all(target_family = "wasm", target_os = "unknown"))]

use bytes::Bytes;
use eyre::{Result, eyre};
use futures_core::Stream;
use wasm_bindgen_futures::JsFuture;
use web_sys::{
    Blob, ReadableStreamDefaultReader, ReadableStreamReadResult, js_sys, wasm_bindgen::JsCast,
};

use crate::{FilePickerBackend, PickOptions};

#[derive(Clone)]
pub struct PickedFile {
    handle: rfd::FileHandle,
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
        Ok(Some(Self { handle }))
    }
}
impl FilePickerBackend for PickedFile {
    fn file_name(&self) -> String {
        self.handle.file_name()
    }
    fn read_stream(&self) -> impl Stream<Item = Result<Bytes>> {
        async_stream::try_stream! {
            let blob = self
                .handle
                .inner()
                .dyn_ref::<Blob>()
                .ok_or_else(|| eyre!("文件句柄不是 Blob"))?;
            let reader = ReadableStreamDefaultReader::new(&blob.stream())
                .map_err(|err| eyre!("读取文件流失败: {:?}", err))?;
            loop {
                let result = JsFuture::from(reader.read())
                    .await
                    .map_err(|err| eyre!("读取文件失败: {:?}", err))?;
                let result: ReadableStreamReadResult = result
                    .dyn_into()
                    .map_err(|_| eyre!("读取文件流返回了无效结果"))?;
                if result.get_done().unwrap_or(false) {
                    break;
                }
                let value = result.get_value();
                if value.is_undefined() || value.is_null() {
                    continue;
                }
                let bytes = Bytes::from(js_sys::Uint8Array::new(&value).to_vec());
                if !bytes.is_empty() {
                    yield bytes;
                }
            }
            reader.release_lock();
        }
    }
}
