#![cfg(all(target_family = "wasm", target_os = "unknown"))]

use std::{
    cell::RefCell,
    future::Future,
    path::PathBuf,
    pin::Pin,
    task::{Context, Poll},
};

use bytes::Bytes;
use eyre::{Result, eyre};
use gloo_worker::oneshot::{Oneshot, OneshotBridge, OneshotSpawner};
use sea_query::OptionEnum;
use serde::{Deserialize, Serialize};

use crate::{QueryResult, Statement, StorageBackend, Value};

thread_local! {
    static WORKER_URL: RefCell<Option<String>> = const { RefCell::new(None) };
}

pub fn init(worker_url: impl Into<String>) {
    WORKER_URL.with(|worker_url_slot| {
        *worker_url_slot.borrow_mut() = Some(worker_url.into());
    });
}

fn worker_url() -> Result<String> {
    WORKER_URL.with(|worker_url_slot| {
        worker_url_slot
            .borrow()
            .clone()
            .ok_or_else(|| eyre!("storage worker URL 未初始化"))
    })
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StorageStatement {
    pub sql: String,
    pub params: Vec<Value>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum StorageRequest {
    Open { data_dir: String },
    Execute(StorageStatement),
    Query(StorageStatement),
    Batch { statements: Vec<StorageStatement> },
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum StoragePayload {
    Ok,
    Rows(QueryResult),
    Error(String),
}

struct ClientStorageWorker;

impl Future for ClientStorageWorker {
    type Output = StoragePayload;

    fn poll(self: Pin<&mut Self>, _cx: &mut Context<'_>) -> Poll<Self::Output> {
        unreachable!("ClientStorageWorker is only a bridge type parameter")
    }
}

impl Oneshot for ClientStorageWorker {
    type Input = StorageRequest;

    fn create(_input: Self::Input) -> Self {
        Self
    }
}

impl TryFrom<&sea_query::Value> for Value {
    type Error = eyre::Report;

    fn try_from(value: &sea_query::Value) -> Result<Self, Self::Error> {
        Ok(match value {
            sea_query::Value::Bool(Some(value)) => Value::Integer(i64::from(*value)),
            sea_query::Value::TinyInt(Some(value)) => Value::Integer(i64::from(*value)),
            sea_query::Value::SmallInt(Some(value)) => Value::Integer(i64::from(*value)),
            sea_query::Value::Int(Some(value)) => Value::Integer(i64::from(*value)),
            sea_query::Value::BigInt(Some(value)) => Value::Integer(*value),
            sea_query::Value::TinyUnsigned(Some(value)) => Value::Integer(i64::from(*value)),
            sea_query::Value::SmallUnsigned(Some(value)) => Value::Integer(i64::from(*value)),
            sea_query::Value::Unsigned(Some(value)) => Value::Integer(i64::from(*value)),
            sea_query::Value::BigUnsigned(Some(value)) => {
                Value::Integer(i64::try_from(*value).map_err(|_| eyre!("整数超出 SQLite 范围"))?)
            }
            sea_query::Value::Float(Some(value)) => Value::Real(f64::from(*value)),
            sea_query::Value::Double(Some(value)) => Value::Real(*value),
            sea_query::Value::String(Some(value)) => Value::Text(value.clone()),
            sea_query::Value::Enum(OptionEnum::Some(value)) => Value::Text(value.value.to_string()),
            sea_query::Value::Char(Some(value)) => Value::Text(value.to_string()),
            sea_query::Value::Bytes(Some(value)) => Value::Blob(Bytes::copy_from_slice(value)),
            sea_query::Value::Bool(None)
            | sea_query::Value::TinyInt(None)
            | sea_query::Value::SmallInt(None)
            | sea_query::Value::Int(None)
            | sea_query::Value::BigInt(None)
            | sea_query::Value::TinyUnsigned(None)
            | sea_query::Value::SmallUnsigned(None)
            | sea_query::Value::Unsigned(None)
            | sea_query::Value::BigUnsigned(None)
            | sea_query::Value::Float(None)
            | sea_query::Value::Double(None)
            | sea_query::Value::String(None)
            | sea_query::Value::Enum(OptionEnum::None(_))
            | sea_query::Value::Char(None)
            | sea_query::Value::Bytes(None) => Value::Null,
        })
    }
}

impl TryFrom<Statement> for StorageStatement {
    type Error = eyre::Report;

    fn try_from(statement: Statement) -> Result<Self, Self::Error> {
        Ok(Self {
            sql: statement.sql,
            params: statement
                .params
                .0
                .iter()
                .map(Value::try_from)
                .collect::<Result<Vec<_>>>()?,
        })
    }
}

async fn run_request(
    bridge: &mut OneshotBridge<ClientStorageWorker>,
    request: StorageRequest,
) -> Result<StoragePayload> {
    match bridge.run(request).await {
        StoragePayload::Error(error) => Err(eyre!(error)),
        payload => Ok(payload),
    }
}

pub struct Storage {
    bridge: OneshotBridge<ClientStorageWorker>,
}

impl Storage {
    pub async fn open(data_dir: PathBuf) -> Result<Self> {
        let worker_url = worker_url()?;
        let mut bridge = OneshotSpawner::<ClientStorageWorker>::new()
            .with_loader(true)
            .spawn(&worker_url);

        match run_request(
            &mut bridge,
            StorageRequest::Open {
                data_dir: data_dir.to_string_lossy().into_owned(),
            },
        )
        .await?
        {
            StoragePayload::Ok => Ok(Self { bridge }),
            _ => Err(eyre!("unexpected response")),
        }
    }

    async fn send(&mut self, request: StorageRequest) -> Result<StoragePayload> {
        run_request(&mut self.bridge, request).await
    }
}

impl StorageBackend for Storage {
    async fn execute(&mut self, statement: Statement) -> Result<()> {
        let request = StorageRequest::Execute(StorageStatement::try_from(statement)?);

        match self.send(request).await? {
            StoragePayload::Ok => Ok(()),
            _ => Err(eyre!("unexpected response")),
        }
    }

    async fn execute_batch(&mut self, statements: Vec<Statement>) -> Result<()> {
        let statements = statements
            .into_iter()
            .map(StorageStatement::try_from)
            .collect::<Result<Vec<_>>>()?;
        let request = StorageRequest::Batch { statements };

        match self.send(request).await? {
            StoragePayload::Ok => Ok(()),
            _ => Err(eyre!("unexpected response")),
        }
    }

    async fn query(&mut self, statement: Statement) -> Result<QueryResult> {
        let request = StorageRequest::Query(StorageStatement::try_from(statement)?);

        match self.send(request).await? {
            StoragePayload::Rows(result) => Ok(result),
            _ => Err(eyre!("unexpected response")),
        }
    }
}
