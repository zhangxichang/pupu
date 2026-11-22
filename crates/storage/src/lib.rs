pub mod native;
pub mod web;

use std::future::Future;

use bytes::Bytes;
use eyre::Result;
use serde::{Deserialize, Serialize};

#[cfg(any(target_os = "windows", target_os = "linux", target_os = "android"))]
pub use native::Storage;
#[cfg(all(target_family = "wasm", target_os = "unknown"))]
pub use web::Storage;

pub trait StorageBackend {
    fn execute(&mut self, statement: Statement) -> impl Future<Output = Result<()>>;
    fn execute_batch(&mut self, statements: Vec<Statement>) -> impl Future<Output = Result<()>>;
    fn query(&mut self, statement: Statement) -> impl Future<Output = Result<QueryResult>>;
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum Value {
    Null,
    Integer(i64),
    Real(f64),
    Text(String),
    Blob(Bytes),
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct QueryResult {
    pub columns: Vec<String>,
    pub rows: Vec<Vec<Value>>,
}

#[derive(Debug, Clone)]
pub struct Statement {
    sql: String,
    params: sea_query::Values,
}
impl<SQL: Into<String>> From<(SQL, sea_query::Values)> for Statement {
    fn from(value: (SQL, sea_query::Values)) -> Self {
        Self {
            sql: value.0.into(),
            params: value.1,
        }
    }
}
