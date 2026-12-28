use std::sync::Arc;

use endpoint::{Endpoint, RelayConfig};
use eyre::Result;
use parking_lot::Mutex;
use pupu_utils::{MapStringError, OptionGet};
use tauri::{Runtime, Window};

use crate::router::types::IpcJsonValue;

#[taurpc::procedures(path = "endpoint")]
pub trait EndpointApi {
    async fn generate_secret_key() -> Vec<u8>;
    async fn get_secret_key_id(secret_key: Vec<u8>) -> Result<String, String>;
    async fn generate_group_id() -> String;
    async fn generate_ticket(group_id: String, bootstrap: Vec<String>) -> Result<String, String>;
    async fn open_endpoint<R: Runtime>(
        window: Window<R>,
        secret_key: Vec<u8>,
        person: IpcJsonValue,
        relay_configs: Vec<IpcJsonValue>,
    ) -> Result<(), String>;
    async fn close_endpoint() -> Result<(), String>;
    async fn id() -> Result<String, String>;
    async fn person_protocol_next_event() -> Result<String, String>;
    async fn person_protocol_event(method: String) -> Result<IpcJsonValue, String>;
    async fn request_person(id: String) -> Result<IpcJsonValue, String>;
    async fn request_friend(id: String) -> Result<bool, String>;
    async fn request_chat(id: String) -> Result<Option<usize>, String>;
    async fn subscribe_group(ticket: String) -> Result<usize, String>;
}

#[derive(Clone, Default)]
pub struct EndpointApiImpl {
    endpoint: Arc<Mutex<Option<Endpoint>>>,
}
impl EndpointApiImpl {
    fn get_endpoint(&self) -> Result<Endpoint> {
        self.endpoint.lock().as_ref().cloned().get()
    }
}
#[taurpc::resolvers]
impl EndpointApi for EndpointApiImpl {
    async fn generate_secret_key(self) -> Vec<u8> {
        endpoint::generate_secret_key()
    }
    async fn get_secret_key_id(self, secret_key: Vec<u8>) -> Result<String, String> {
        endpoint::get_secret_key_id(secret_key).mse()
    }
    async fn generate_group_id(self) -> String {
        endpoint::generate_group_id()
    }
    async fn generate_ticket(
        self,
        group_id: String,
        bootstrap: Vec<String>,
    ) -> Result<String, String> {
        endpoint::generate_ticket(group_id, bootstrap).mse()
    }
    async fn open_endpoint<R: Runtime>(
        self,
        #[allow(unused_variables)] window: Window<R>,
        secret_key: Vec<u8>,
        person: IpcJsonValue,
        relay_configs: Vec<IpcJsonValue>,
    ) -> Result<(), String> {
        async {
            let store_path;
            #[cfg(not(debug_assertions))]
            {
                use tauri::Manager;

                store_path = window.path().app_local_data_dir()?.join("store");
            }
            #[cfg(debug_assertions)]
            {
                #[cfg(target_os = "android")]
                {
                    use tauri::Manager;

                    store_path = window.path().app_local_data_dir()?.join("store");
                }
                #[cfg(not(target_os = "android"))]
                {
                    store_path = "store";
                }
            }
            let endpoint = Endpoint::new(
                secret_key,
                serde_json::from_value(person.into())?,
                store_path,
                relay_configs
                    .into_iter()
                    .map(|v| serde_json::from_value::<RelayConfig>(v.into()))
                    .collect::<Result<_, _>>()?,
            )
            .await?;
            *self.endpoint.lock() = Some(endpoint);
            Ok(())
        }
        .await
        .mse()
    }
    async fn close_endpoint(self) -> Result<(), String> {
        async {
            let endpoint = self.endpoint.lock().take();
            if let Some(endpoint) = endpoint {
                endpoint.close().await?;
            }
            Ok(())
        }
        .await
        .mse()
    }
    async fn id(self) -> Result<String, String> {
        async { Ok(self.get_endpoint()?.id()) }.await.mse()
    }
    async fn person_protocol_next_event(self) -> Result<String, String> {
        async { Ok(self.get_endpoint()?.person_protocol_next_event().await?) }
            .await
            .mse()
    }
    async fn person_protocol_event(self, method: String) -> Result<IpcJsonValue, String> {
        async { Ok(self.get_endpoint()?.person_protocol_event(method)?.into()) }
            .await
            .mse()
    }
    async fn request_person(self, id: String) -> Result<IpcJsonValue, String> {
        async {
            Ok(IpcJsonValue::from(serde_json::to_value(
                &self.get_endpoint()?.request_person(id).await?,
            )?))
        }
        .await
        .mse()
    }
    async fn request_friend(self, id: String) -> Result<bool, String> {
        async { Ok(self.get_endpoint()?.request_friend(id).await?) }
            .await
            .mse()
    }
    async fn request_chat(self, id: String) -> Result<Option<usize>, String> {
        async { Ok(self.get_endpoint()?.request_chat(id).await?) }
            .await
            .mse()
    }
    async fn subscribe_group(self, ticket: String) -> Result<usize, String> {
        async { Ok(self.get_endpoint()?.subscribe_group(ticket).await?) }
            .await
            .mse()
    }
}
