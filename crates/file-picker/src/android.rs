#![cfg(target_os = "android")]

use std::{
    ffi::c_void,
    os::fd::OwnedFd,
    sync::{
        Arc,
        atomic::{AtomicPtr, Ordering},
    },
};

use bytes::{Bytes, BytesMut};
use eyre::{Result, eyre};
use futures_core::Stream;
use parking_lot::Mutex;
use tokio::{io::AsyncReadExt, sync::oneshot};

use crate::{FilePickerBackend, PickOptions};

static ACTIVITY: AtomicPtr<c_void> = AtomicPtr::new(std::ptr::null_mut());
static PENDING_PICK: Mutex<Option<oneshot::Sender<Result<Option<PickedFile>>>>> = Mutex::new(None);

pub enum AndroidPickStatus {
    Picked { fd: OwnedFd, name: String },
    Canceled,
    Failed,
}

#[derive(Clone)]
pub struct PickedFile {
    name: String,
    fd: Arc<OwnedFd>,
}
impl PickedFile {
    pub async fn open(options: PickOptions) -> Result<Option<Self>> {
        let (sender, receiver) = oneshot::channel();
        {
            let mut pending = PENDING_PICK.lock();
            if pending.is_some() {
                return Err(eyre!("已有文件选择正在进行"));
            }
            *pending = Some(sender);
        }
        let result = {
            let mime_types = options
                .filters
                .first()
                .map(|filter| filter.mime_types.join(","))
                .unwrap_or_default();
            let context = ndk_context::android_context();
            let vm = unsafe { jni::JavaVM::from_raw(context.vm().cast()) };
            let activity_ptr = ACTIVITY.load(Ordering::Acquire);
            if activity_ptr.is_null() {
                _ = PENDING_PICK.lock().take();
                return Err(eyre!("Android Activity 尚未初始化"));
            }
            vm.attach_current_thread(|env| -> jni::errors::Result<()> {
                let activity = unsafe { jni::objects::JObject::from_raw(env, activity_ptr.cast()) };
                let mime_types = env.new_string(mime_types)?;
                env.call_method(
                    &activity,
                    jni::jni_str!("startFilePicker"),
                    jni::jni_sig!("(Ljava/lang/String;)V"),
                    &[jni::JValue::Object(&mime_types)],
                )?;
                Ok(())
            })
        };
        if let Err(err) = result {
            _ = PENDING_PICK.lock().take();
            log::warn!("打开文件选择器失败: {}", err);
            return Err(eyre!("打开文件选择器失败: {}", err));
        }
        match receiver.await {
            Ok(result) => result,
            Err(_) => Err(eyre!("文件选择已结束")),
        }
    }
}
impl FilePickerBackend for PickedFile {
    fn file_name(&self) -> String {
        self.name.clone()
    }
    fn read_stream(&self) -> impl Stream<Item = Result<Bytes>> {
        async_stream::try_stream! {
            const CHUNK_SIZE: usize = 64 * 1024;
            let mut file = tokio::fs::File::from(self.fd.try_clone()?);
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

pub fn init(activity: *mut c_void) {
    ACTIVITY.store(activity, Ordering::Release);
}

pub fn handle_android_file_pick(status: AndroidPickStatus) {
    let sender = PENDING_PICK.lock().take();
    let Some(sender) = sender else {
        return;
    };
    let result = match status {
        AndroidPickStatus::Picked { fd, name } => Ok(Some(PickedFile {
            fd: Arc::new(fd),
            name,
        })),
        AndroidPickStatus::Canceled => Ok(None),
        AndroidPickStatus::Failed => Err(eyre!("打开文件失败")),
    };
    _ = sender.send(result);
}
