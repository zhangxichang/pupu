use std::{cell::RefCell, path::PathBuf, rc::Weak};

use bitflags::bitflags;
use bytes::Bytes;
use eyre::{Result, eyre};
use sea_query::{Expr, OnConflict, Order, Query, SqliteQueryBuilder};
use storage::{Storage, StorageBackend, Value};
use tokio::sync::{mpsc, oneshot};

pub trait StoreDirtyScopeSubscriber {
    fn handle(&mut self, dirty_scope: StoreDirtyScope);
}

#[derive(Debug, thiserror::Error)]
pub enum RegisterAccountError {
    #[error("账户名已存在")]
    NameTaken,
    #[error("数据库错误: {0}")]
    Database(#[from] eyre::Report),
}

#[derive(sea_query::Iden)]
enum Accounts {
    Table,
    Id,
    Name,
    UserName,
    Avatar,
}

enum Command {
    GetAccounts(oneshot::Sender<Result<Vec<Account>>>),
    RegisterAccount {
        reply: oneshot::Sender<Result<(), RegisterAccountError>>,
        name: String,
        user_name: String,
        avatar: Option<Bytes>,
    },
}

#[derive(Debug, Clone)]
pub struct Account {
    pub name: String,
    pub user_name: String,
    pub avatar: Option<Bytes>,
}
impl TryFrom<Vec<Value>> for Account {
    type Error = eyre::Report;

    fn try_from(value: Vec<Value>) -> Result<Self, Self::Error> {
        let [name, user_name, avatar]: [Value; 3] = value
            .try_into()
            .map_err(|_| eyre!("查询结果字段数不正确"))?;
        let Value::Text(name) = name else {
            return Err(eyre!("第 1 列应为文本，实际为 {:?}", name));
        };
        let Value::Text(user_name) = user_name else {
            return Err(eyre!("第 2 列应为文本，实际为 {:?}", user_name));
        };
        let avatar = match avatar {
            Value::Null => None,
            Value::Blob(avatar) => Some(avatar),
            _ => return Err(eyre!("第 3 列应为 BLOB 或 NULL, 实际为 {:?}", avatar)),
        };
        Ok(Self {
            name,
            user_name,
            avatar,
        })
    }
}

bitflags! {
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub struct StoreDirtyScope: u8 {
        const Accounts = 1 << 0;
    }
}

#[derive(Default)]
pub struct StoreDirtyScopesNotifier {
    subscribers: RefCell<Vec<Box<dyn StoreDirtyScopeSubscriber>>>,
}
impl StoreDirtyScopesNotifier {
    pub fn subscribe(&self, subscriber: Box<dyn StoreDirtyScopeSubscriber>) {
        self.subscribers.borrow_mut().push(subscriber);
    }
    pub fn notify(&self, dirty_scope: StoreDirtyScope) {
        for subscriber in self.subscribers.borrow_mut().iter_mut() {
            subscriber.handle(dirty_scope);
        }
    }
}

#[derive(Clone)]
pub struct Store {
    command_tx: mpsc::Sender<Command>,
    dirty_scopes_notifier: Weak<StoreDirtyScopesNotifier>,
}
impl Store {
    pub async fn open(
        dirty_scopes_notifier: Weak<StoreDirtyScopesNotifier>,
        data_dir: PathBuf,
    ) -> Result<Self> {
        let (command_tx, command_rx) = mpsc::channel(1024);
        let (ready_tx, ready_rx) = oneshot::channel::<Result<()>>();
        let async_task = async move {
            match Storage::open(data_dir).await {
                Ok(storage) => {
                    _ = ready_tx.send(Ok(()));
                    event_loop(storage, command_rx).await;
                }
                Err(err) => {
                    _ = ready_tx.send(Err(err));
                }
            }
        };
        #[cfg(any(target_os = "windows", target_os = "linux", target_os = "android"))]
        tokio::spawn(async_task);
        #[cfg(all(target_family = "wasm", target_os = "unknown"))]
        wasm_bindgen_futures::spawn_local(async_task);
        ready_rx.await??;
        Ok(Self {
            command_tx,
            dirty_scopes_notifier,
        })
    }
    pub async fn get_accounts(&self) -> Result<Vec<Account>> {
        let (reply, rx) = oneshot::channel();
        self.command_tx
            .send(Command::GetAccounts(reply))
            .await
            .map_err(|_| eyre!("数据库任务已退出"))?;
        rx.await?
    }
    pub async fn register_account(
        &self,
        name: String,
        user_name: String,
        avatar: Option<Bytes>,
    ) -> Result<(), RegisterAccountError> {
        let (reply, rx) = oneshot::channel();
        self.command_tx
            .send(Command::RegisterAccount {
                reply,
                name,
                user_name,
                avatar,
            })
            .await
            .map_err(|_| RegisterAccountError::Database(eyre!("数据库事件循环已退出")))?;
        let result = rx
            .await
            .map_err(|_| RegisterAccountError::Database(eyre!("数据库事件循环已退出")))?;
        if result.is_ok()
            && let Some(notifier) = self.dirty_scopes_notifier.upgrade()
        {
            notifier.notify(StoreDirtyScope::Accounts);
        }
        result
    }
}

async fn event_loop(mut storage: Storage, mut command_rx: mpsc::Receiver<Command>) {
    while let Some(command) = command_rx.recv().await {
        match command {
            Command::GetAccounts(reply) => {
                _ = reply.send(get_accounts(&mut storage).await);
            }
            Command::RegisterAccount {
                reply,
                name,
                user_name,
                avatar,
            } => {
                _ = reply.send(insert_account(&mut storage, &name, &user_name, avatar).await);
            }
        }
    }
}

async fn get_accounts(storage: &mut Storage) -> Result<Vec<Account>> {
    storage
        .query(
            Query::select()
                .columns([Accounts::Name, Accounts::UserName, Accounts::Avatar])
                .from(Accounts::Table)
                .order_by(Accounts::Id, Order::Asc)
                .build(SqliteQueryBuilder)
                .into(),
        )
        .await?
        .rows
        .into_iter()
        .map(Account::try_from)
        .collect()
}

async fn insert_account(
    storage: &mut Storage,
    name: &str,
    user_name: &str,
    avatar: Option<Bytes>,
) -> Result<(), RegisterAccountError> {
    if storage
        .query(
            Query::insert()
                .into_table(Accounts::Table)
                .columns([Accounts::Name, Accounts::UserName, Accounts::Avatar])
                .values_panic([
                    Expr::val(name),
                    Expr::val(user_name),
                    Expr::val(sea_query::Value::Bytes(avatar.map(|bytes| bytes.to_vec()))),
                ])
                .on_conflict(OnConflict::column(Accounts::Name).do_nothing().to_owned())
                .returning_col(Accounts::Id)
                .build(SqliteQueryBuilder)
                .into(),
        )
        .await?
        .rows
        .is_empty()
    {
        Err(RegisterAccountError::NameTaken)
    } else {
        Ok(())
    }
}
