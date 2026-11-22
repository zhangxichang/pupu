#![cfg(any(target_os = "windows", target_os = "linux", target_os = "android"))]

use std::{path::PathBuf, sync::Arc};

use bytes::Bytes;
use eyre::Result;
use parking_lot::Mutex;
use rusqlite::{
    Connection, ToSql, params_from_iter,
    types::{ToSqlOutput, ValueRef},
};
use sea_query::OptionEnum;
use storage_migrations::MIGRATIONS;

use crate::{QueryResult, Statement, StorageBackend, Value};

trait ParamExt {
    fn params(&self) -> impl Iterator<Item = Param<'_>>;
}

impl ParamExt for sea_query::Values {
    fn params(&self) -> impl Iterator<Item = Param<'_>> {
        self.iter().map(Param)
    }
}

impl TryFrom<ValueRef<'_>> for Value {
    type Error = eyre::Report;

    fn try_from(value: ValueRef<'_>) -> Result<Self, Self::Error> {
        Ok(match value {
            ValueRef::Null => Value::Null,
            ValueRef::Integer(value) => Value::Integer(value),
            ValueRef::Real(value) => Value::Real(value),
            ValueRef::Text(value) => Value::Text(str::from_utf8(value)?.into()),
            ValueRef::Blob(value) => Value::Blob(Bytes::copy_from_slice(value)),
        })
    }
}

struct Param<'a>(&'a sea_query::Value);
impl ToSql for Param<'_> {
    fn to_sql(&self) -> rusqlite::Result<ToSqlOutput<'_>> {
        Ok(match self.0 {
            sea_query::Value::Bool(value) => value.to_sql()?,
            sea_query::Value::TinyInt(value) => value.to_sql()?,
            sea_query::Value::SmallInt(value) => value.to_sql()?,
            sea_query::Value::Int(value) => value.to_sql()?,
            sea_query::Value::BigInt(value) => value.to_sql()?,
            sea_query::Value::TinyUnsigned(value) => value.to_sql()?,
            sea_query::Value::SmallUnsigned(value) => value.to_sql()?,
            sea_query::Value::Unsigned(value) => value.to_sql()?,
            sea_query::Value::Float(value) => value.to_sql()?,
            sea_query::Value::Double(value) => value.to_sql()?,
            sea_query::Value::String(value) => value.to_sql()?,
            sea_query::Value::Bytes(value) => value.to_sql()?,
            sea_query::Value::BigUnsigned(value) => value.to_sql()?,
            sea_query::Value::Enum(OptionEnum::Some(value)) => value.value.to_sql()?,
            sea_query::Value::Char(Some(value)) => {
                ToSqlOutput::Owned(rusqlite::types::Value::Text(value.to_string()))
            }
            sea_query::Value::Enum(OptionEnum::None(_)) | sea_query::Value::Char(None) => {
                ToSqlOutput::Borrowed(ValueRef::Null)
            }
        })
    }
}

pub struct Storage {
    connection: Arc<Mutex<Connection>>,
}
impl Storage {
    pub async fn open(data_dir: PathBuf) -> Result<Self> {
        Ok(Self {
            connection: Arc::new(Mutex::new(
                tokio::task::spawn_blocking(move || -> Result<Connection> {
                    let mut connection = Connection::open(data_dir.join("data.db"))?;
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
                .await??,
            )),
        })
    }
}
impl StorageBackend for Storage {
    async fn execute(&mut self, statement: Statement) -> Result<()> {
        let connection = self.connection.clone();
        tokio::task::spawn_blocking(move || {
            connection
                .lock()
                .prepare(&statement.sql)?
                .execute(params_from_iter(statement.params.params()))?;
            Ok(())
        })
        .await?
    }
    async fn execute_batch(&mut self, statements: Vec<Statement>) -> Result<()> {
        let connection = self.connection.clone();
        tokio::task::spawn_blocking(move || {
            let mut connection = connection.lock();
            let transaction = connection.transaction()?;
            for statement in statements {
                transaction
                    .prepare(&statement.sql)?
                    .execute(params_from_iter(statement.params.params()))?;
            }
            transaction.commit()?;
            Ok(())
        })
        .await?
    }
    async fn query(&mut self, statement: Statement) -> Result<QueryResult> {
        let connection = self.connection.clone();
        tokio::task::spawn_blocking(move || {
            let connection = connection.lock();
            let mut prepared = connection.prepare(&statement.sql)?;
            let columns = prepared
                .column_names()
                .map(str::to_string)
                .collect::<Vec<_>>();
            let mut result = Vec::new();
            let mut rows = prepared.query(params_from_iter(statement.params.params()))?;
            while let Some(row) = rows.next()? {
                let mut values = Vec::with_capacity(columns.len());
                for index in 0..columns.len() {
                    values.push(row.get_ref(index)?.try_into()?);
                }
                result.push(values);
            }
            Ok(QueryResult {
                columns,
                rows: result,
            })
        })
        .await?
    }
}
