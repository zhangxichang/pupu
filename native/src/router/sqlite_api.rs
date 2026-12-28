mod traits;
mod types;
mod utils;

use std::{path::PathBuf, sync::Arc};

use eyre::{Result, eyre};
use parking_lot::{MappedMutexGuard, Mutex, MutexGuard};
use pupu_utils::MapStringError;
use rusqlite::{Connection, hooks::Action, params_from_iter};
use storage_migrations::MIGRATIONS;
use tauri::{Runtime, Window, ipc::Channel};

use crate::router::{
    sqlite_api::{traits::IntoJSONValue, types::IpcSQLiteUpdateEvent, utils::json_sql_params},
    types::IpcJsonValue,
};

#[taurpc::procedures(path = "sqlite")]
pub trait SQLiteApi {
    async fn open_db<R: Runtime>(window: Window<R>, path: String) -> Result<(), String>;
    async fn close_db() -> Result<(), String>;
    async fn execute_sql(sql: String) -> Result<(), String>;
    async fn execute(sql: String, params: Vec<IpcJsonValue>) -> Result<(), String>;
    async fn query(
        sql: String,
        params: Vec<IpcJsonValue>,
    ) -> Result<Vec<Vec<IpcJsonValue>>, String>;
    async fn on_update(channel: Channel<IpcSQLiteUpdateEvent>) -> Result<(), String>;
}

#[derive(Clone, Default)]
pub struct SQLiteApiImpl {
    connection: Arc<Mutex<Option<Connection>>>,
}
impl SQLiteApiImpl {
    fn get_connection(&self) -> Result<MappedMutexGuard<'_, Connection>> {
        MutexGuard::try_map(self.connection.lock(), |connection| connection.as_mut())
            .map_err(|_| eyre!("数据库未打开"))
    }
}
#[taurpc::resolvers]
impl SQLiteApi for SQLiteApiImpl {
    async fn open_db<R: Runtime>(
        self,
        #[allow(unused_variables)] window: Window<R>,
        path: String,
    ) -> Result<(), String> {
        async {
            let connection = tokio::task::spawn_blocking(move || -> Result<Connection> {
                #[cfg(all(debug_assertions, not(target_os = "android")))]
                let mut connection = Connection::open(PathBuf::from(path))?;
                #[cfg(not(all(debug_assertions, not(target_os = "android"))))]
                let mut connection = {
                    use tauri::Manager;

                    Connection::open(window.path().app_local_data_dir()?.join(path))?
                };
                connection.pragma_update(None, "foreign_keys", "OFF")?;
                connection.pragma_update(None, "journal_mode", "WAL")?;
                connection.pragma_update(None, "synchronous", "NORMAL")?;
                connection.pragma_update(None, "temp_store", "MEMORY")?;
                connection.pragma_update(None, "busy_timeout", 5000)?;
                connection.pragma_update(None, "cache_size", -64000)?;
                if MIGRATIONS.pending_migrations(&connection)? != 0 {
                    MIGRATIONS.to_latest(&mut connection)?;
                }
                connection.pragma_update(None, "foreign_keys", "ON")?;
                connection.execute_batch("PRAGMA optimize=0x10002;")?;
                Ok(connection)
            })
            .await??;
            self.connection.lock().replace(connection);
            Ok(())
        }
        .await
        .mse()
    }
    async fn close_db(self) -> Result<(), String> {
        async {
            let connection = self.connection.lock().take();
            if let Some(connection) = connection {
                tokio::task::spawn_blocking(move || connection.close().map_err(|(_, err)| err))
                    .await??;
            }
            Ok(())
        }
        .await
        .mse()
    }
    async fn execute_sql(self, sql: String) -> Result<(), String> {
        async {
            let api = self.clone();
            tokio::task::spawn_blocking(move || -> Result<()> {
                api.get_connection()?.execute_batch(&sql)?;
                Ok(())
            })
            .await??;
            Ok(())
        }
        .await
        .mse()
    }
    async fn execute(self, sql: String, params: Vec<IpcJsonValue>) -> Result<(), String> {
        async {
            let api = self.clone();
            let params = params.into_iter().map(Into::into).collect();
            tokio::task::spawn_blocking(move || -> Result<()> {
                api.get_connection()?
                    .execute(&sql, params_from_iter(json_sql_params(params)?))?;
                Ok(())
            })
            .await??;
            Ok(())
        }
        .await
        .mse()
    }
    async fn query(
        self,
        sql: String,
        params: Vec<IpcJsonValue>,
    ) -> Result<Vec<Vec<IpcJsonValue>>, String> {
        async {
            let api = self.clone();
            let params = params.into_iter().map(Into::into).collect();
            let result = tokio::task::spawn_blocking(move || -> Result<Vec<Vec<IpcJsonValue>>> {
                let connection = api.get_connection()?;
                let mut statement = connection.prepare(&sql)?;
                let mut result = Vec::new();
                let column_count = statement.column_count();
                let mut rows = statement.query(params_from_iter(json_sql_params(params)?))?;
                while let Some(row) = rows.next()? {
                    let mut values = Vec::with_capacity(column_count);
                    for i in 0..column_count {
                        values.push(IpcJsonValue::from(
                            row.get::<_, rusqlite::types::Value>(i)?.into_json_value(),
                        ));
                    }
                    result.push(values);
                }
                Ok(result)
            })
            .await??;
            Ok(result)
        }
        .await
        .mse()
    }
    async fn on_update(self, channel: Channel<IpcSQLiteUpdateEvent>) -> Result<(), String> {
        async {
            let api = self.clone();
            tokio::task::spawn_blocking(move || -> Result<()> {
                let mut connection = api.get_connection()?;
                connection.update_hook(Some(
                    move |action: Action, db_name: &str, table_name: &str, row_id| {
                        if let Err(err) = channel.send(IpcSQLiteUpdateEvent {
                            update_type: match action {
                                Action::SQLITE_DELETE => 9,
                                Action::SQLITE_INSERT => 18,
                                Action::SQLITE_UPDATE => 23,
                                _ => -1,
                            },
                            db_name: db_name.to_string(),
                            table_name: table_name.to_string(),
                            row_id,
                        }) {
                            log::error!("{}", err);
                        }
                    },
                ))?;
                Ok(())
            })
            .await??;
            Ok(())
        }
        .await
        .mse()
    }
}
