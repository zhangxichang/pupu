#![cfg(all(target_family = "wasm", target_os = "unknown"))]

use std::{cell::RefCell, collections::HashMap};

use js_sys::{Array, Uint8Array};
use rusqlite::{Connection, params_from_iter, types::ValueRef};
use serde_json::Value as JsonValue;
use sqlite_wasm_vfs::sahpool::{OpfsSAHPoolCfgBuilder, install};
use storage_migrations::MIGRATIONS;
use wasm_bindgen::prelude::*;

#[derive(Default)]
struct Store {
    next_handle: u32,
    connections: HashMap<u32, Connection>,
}

thread_local! {
    static STORE: RefCell<Store> = RefCell::new(Store::default());
}

fn js_error(err: impl std::fmt::Debug) -> JsError {
    JsError::new(&format!("{err:?}"))
}

fn json_to_sql(value: JsonValue) -> Result<rusqlite::types::Value, JsError> {
    match value {
        JsonValue::Null => Ok(rusqlite::types::Value::Null),
        JsonValue::Bool(value) => Ok(rusqlite::types::Value::Integer(i64::from(value))),
        JsonValue::Number(value) => {
            if let Some(value) = value.as_i64() {
                Ok(rusqlite::types::Value::Integer(value))
            } else if let Some(value) = value.as_f64() {
                Ok(rusqlite::types::Value::Real(value))
            } else {
                Err(JsError::new("无法解析数字参数"))
            }
        }
        JsonValue::String(value) => Ok(rusqlite::types::Value::Text(value)),
        JsonValue::Array(items) => {
            let mut bytes = Vec::with_capacity(items.len());
            for item in items {
                let value = item
                    .as_u64()
                    .ok_or_else(|| JsError::new("Blob 参数必须是字节数组"))?;
                bytes.push(value as u8);
            }
            Ok(rusqlite::types::Value::Blob(bytes))
        }
        JsonValue::Object(_) => Err(JsError::new("参数不能是对象")),
    }
}

fn parse_params(params: JsValue) -> Result<Vec<rusqlite::types::Value>, JsError> {
    let values: Vec<JsonValue> =
        serde_wasm_bindgen::from_value(params).map_err(js_error)?;
    values.into_iter().map(json_to_sql).collect()
}

fn value_ref_to_js(value: ValueRef<'_>) -> Result<JsValue, JsError> {
    Ok(match value {
        ValueRef::Null => JsValue::NULL,
        ValueRef::Integer(value) => JsValue::from_f64(value as f64),
        ValueRef::Real(value) => JsValue::from_f64(value),
        ValueRef::Text(bytes) => JsValue::from_str(str::from_utf8(bytes).map_err(js_error)?),
        ValueRef::Blob(bytes) => Uint8Array::from(bytes).into(),
    })
}

#[wasm_bindgen(start)]
fn start() {
    console_error_panic_hook::set_once();
}

#[wasm_bindgen]
pub async fn open_db(path: String) -> Result<u32, JsError> {
    let cfg = OpfsSAHPoolCfgBuilder::new().directory("pupu").build();
    install::<sqlite_wasm_rs::WasmOsCallback>(&cfg, true)
        .await
        .map_err(js_error)?;

    let mut connection = Connection::open(&path).map_err(js_error)?;
    connection
        .pragma_update(None, "foreign_keys", "OFF")
        .map_err(js_error)?;
    connection
        .pragma_update(None, "synchronous", "NORMAL")
        .map_err(js_error)?;
    connection
        .pragma_update(None, "temp_store", "MEMORY")
        .map_err(js_error)?;
    connection
        .pragma_update(None, "busy_timeout", 5000)
        .map_err(js_error)?;
    connection
        .pragma_update(None, "cache_size", -64000)
        .map_err(js_error)?;
    if MIGRATIONS
        .pending_migrations(&connection)
        .map_err(js_error)?
        != 0
    {
        MIGRATIONS.to_latest(&mut connection).map_err(js_error)?;
    }
    connection
        .pragma_update(None, "foreign_keys", "ON")
        .map_err(js_error)?;

    STORE.with(|store| {
        let mut store = store.borrow_mut();
        let handle = store.next_handle;
        store.next_handle += 1;
        store.connections.insert(handle, connection);
        Ok(handle)
    })
}

#[wasm_bindgen]
pub fn close_db(handle: u32) -> Result<(), JsError> {
    STORE.with(|store| {
        store.borrow_mut().connections.remove(&handle);
    });
    Ok(())
}

#[wasm_bindgen]
pub fn execute_sql(handle: u32, sql: String) -> Result<(), JsError> {
    STORE.with(|store| {
        let store = store.borrow();
        let connection = store
            .connections
            .get(&handle)
            .ok_or_else(|| JsError::new("数据库连接不存在"))?;
        connection.execute_batch(&sql).map_err(js_error)?;
        Ok(())
    })
}

#[wasm_bindgen]
pub fn execute(handle: u32, sql: String, params: JsValue) -> Result<(), JsError> {
    let params = parse_params(params)?;
    STORE.with(|store| {
        let store = store.borrow();
        let connection = store
            .connections
            .get(&handle)
            .ok_or_else(|| JsError::new("数据库连接不存在"))?;
        connection
            .execute(&sql, params_from_iter(params))
            .map_err(js_error)?;
        Ok(())
    })
}

#[wasm_bindgen]
pub fn query(handle: u32, sql: String, params: JsValue) -> Result<JsValue, JsError> {
    let params = parse_params(params)?;
    STORE.with(|store| {
        let store = store.borrow();
        let connection = store
            .connections
            .get(&handle)
            .ok_or_else(|| JsError::new("数据库连接不存在"))?;
        let mut statement = connection.prepare(&sql).map_err(js_error)?;
        let column_count = statement.column_count();
        let mut rows = statement
            .query(params_from_iter(params))
            .map_err(js_error)?;
        let result = Array::new();
        while let Some(row) = rows.next().map_err(js_error)? {
            let row_js = Array::new();
            for index in 0..column_count {
                let value = row
                    .get_ref(index)
                    .map_err(js_error)
                    .and_then(value_ref_to_js)?;
                row_js.push(&value);
            }
            result.push(&row_js);
        }
        Ok(result.into())
    })
}
