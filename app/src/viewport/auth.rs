use std::{
    cell::{Cell, RefCell},
    rc::Rc,
};

use bytes::Bytes;
use eyre::Result;
use slint::{ComponentHandle, ModelRc, SharedString, VecModel, Weak};

use crate::{
    AuthAccount, AuthState, AuthView, ImageSlot, Viewport,
    picker::pick_image_file,
    store::{
        Account, RegisterAccountError, Store, StoreDirtyScope, StoreDirtyScopeSubscriber,
        StoreDirtyScopesNotifier,
    },
};

impl TryFrom<Account> for AuthAccount {
    type Error = eyre::Report;

    fn try_from(value: Account) -> Result<Self, Self::Error> {
        let (avatar, has_avatar) = if let Some(blob) = value.avatar.as_deref() {
            (slint::Image::load_from_data(blob, None)?, true)
        } else {
            (slint::Image::default(), false)
        };
        Ok(Self {
            name: value.name.into(),
            user_name: value.user_name.into(),
            avatar,
            has_avatar,
        })
    }
}

struct AccountsUpdate {
    viewport: Weak<Viewport>,
    store: Store,
    dirty: Rc<Cell<bool>>,
    running: Rc<Cell<bool>>,
}
impl AccountsUpdate {
    fn new(viewport: &Viewport, store: Store) -> Self {
        Self {
            viewport: viewport.as_weak(),
            store,
            dirty: Rc::new(Cell::new(false)),
            running: Rc::new(Cell::new(false)),
        }
    }
}
impl StoreDirtyScopeSubscriber for AccountsUpdate {
    fn handle(&mut self, dirty_scope: StoreDirtyScope) {
        if !dirty_scope.contains(StoreDirtyScope::Accounts) {
            return;
        }
        self.dirty.set(true);
        if self.running.replace(true) {
            return;
        }
        if let Err(err) = slint::spawn_local({
            let viewport = self.viewport.clone();
            let store = self.store.clone();
            let dirty = self.dirty.clone();
            let running = self.running.clone();
            async move {
                loop {
                    dirty.set(false);
                    let Some(viewport) = viewport.upgrade() else {
                        break;
                    };
                    match store.get_accounts().await {
                        Ok(accounts) => {
                            match accounts
                                .into_iter()
                                .map(AuthAccount::try_from)
                                .collect::<Result<Vec<_>>>()
                            {
                                Ok(accounts) => {
                                    let selected =
                                        viewport.global::<AuthState>().get_selected_account();
                                    let accounts_len = accounts.len();
                                    let state = viewport.global::<AuthState>();
                                    state.set_accounts(ModelRc::new(VecModel::from(accounts)));
                                    let selected_index = if accounts_len == 0 {
                                        -1
                                    } else if usize::try_from(selected)
                                        .is_ok_and(|index| index < accounts_len)
                                    {
                                        0
                                    } else {
                                        selected
                                    };
                                    state.set_selected_account(selected_index);
                                }
                                Err(err) => log::error!("刷新账户列表失败: {:?}", err),
                            }
                        }
                        Err(err) => log::error!("读取账户失败: {:?}", err),
                    }
                    if !dirty.get() {
                        break;
                    }
                }
                running.set(false);
            }
        }) {
            self.running.set(false);
            log::warn!("创建账户刷新任务失败: {}", err);
        }
    }
}

pub fn setup(
    viewport: &Viewport,
    store: &Store,
    store_dirty_scopes_notifier: &StoreDirtyScopesNotifier,
) {
    let draft_avatar = Rc::new(RefCell::new(None::<Bytes>));
    let state = viewport.global::<AuthState>();
    state.on_pick_register_avatar({
        let viewport = viewport.as_weak();
        let draft_avatar = draft_avatar.clone();
        move || pick_register_avatar(viewport.clone(), draft_avatar.clone())
    });
    state.on_login_requested(login_requested);
    state.on_register_requested({
        let viewport = viewport.as_weak();
        let store = store.clone();
        let draft_avatar = draft_avatar.clone();
        move |name, user_name| {
            register_requested(
                viewport.clone(),
                &store,
                draft_avatar.clone(),
                name,
                user_name,
            )
        }
    });
    store_dirty_scopes_notifier.subscribe(Box::new(AccountsUpdate::new(viewport, store.clone())));
    store_dirty_scopes_notifier.notify(StoreDirtyScope::Accounts);
}

fn pick_register_avatar(viewport: Weak<Viewport>, draft_avatar: Rc<RefCell<Option<Bytes>>>) {
    if let Err(err) = slint::spawn_local(async move {
        let Some(viewport) = viewport.upgrade() else {
            return;
        };
        viewport.global::<AuthState>().set_register_error("".into());
        let bytes = match pick_image_file().await {
            Ok(Some(bytes)) => bytes,
            Ok(None) => return,
            Err(err) => {
                viewport
                    .global::<AuthState>()
                    .set_register_error(format!("选择头像失败: {}", err).into());
                return;
            }
        };
        let image = match slint::Image::load_from_data(&bytes, None) {
            Ok(image) => image,
            Err(err) => {
                viewport
                    .global::<AuthState>()
                    .set_register_error(format!("选择头像失败: 解析图片失败: {}", err).into());
                return;
            }
        };
        *draft_avatar.borrow_mut() = Some(bytes);
        viewport
            .global::<AuthState>()
            .set_register_avatar(ImageSlot {
                image,
                exists: true,
            });
    }) {
        log::warn!("创建头像选择任务失败: {}", err);
    }
}

fn login_requested() {}

fn register_requested(
    viewport: Weak<Viewport>,
    store: &Store,
    draft_avatar: Rc<RefCell<Option<Bytes>>>,
    name: SharedString,
    user_name: SharedString,
) {
    let Some(viewport) = viewport.upgrade() else {
        return;
    };
    let state = viewport.global::<AuthState>();
    if state.get_register_pending() {
        return;
    }
    let name = name.trim().to_string();
    if name.is_empty() {
        state.set_register_error("请输入账户名".into());
        return;
    }
    if name.starts_with('@') {
        state.set_register_error("账户名不能以 @ 开头".into());
        return;
    }
    if !name
        .chars()
        .all(|character| character.is_ascii_lowercase() || character.is_ascii_digit())
    {
        state.set_register_error("账户名只能包含小写英文字母和数字".into());
        return;
    }
    let user_name = user_name.trim().to_string();
    if user_name.is_empty() {
        state.set_register_error("请输入用户名".into());
        return;
    }
    state.set_register_error("".into());
    state.set_register_pending(true);
    if let Err(err) = slint::spawn_local({
        let viewport = viewport.as_weak();
        let store = store.clone();
        async move {
            let Some(viewport) = viewport.upgrade() else {
                return;
            };
            let state = viewport.global::<AuthState>();
            let avatar = draft_avatar.borrow().clone();
            match store.register_account(name, user_name, avatar).await {
                Ok(_) => {
                    *draft_avatar.borrow_mut() = None;
                    state.set_register_avatar(ImageSlot {
                        image: slint::Image::default(),
                        exists: false,
                    });
                    state.set_register_name("".into());
                    state.set_register_user_name("".into());
                    state.set_auth_view(AuthView::Login);
                }
                Err(RegisterAccountError::NameTaken) => {
                    state.set_register_error("账户名已存在".into())
                }
                Err(err) => {
                    state.set_register_error("写入账户失败".into());
                    log::error!("写入账户失败: {}", err);
                }
            }
            state.set_register_pending(false);
        }
    }) {
        state.set_register_pending(false);
        state.set_register_error("创建注册任务失败".into());
        log::error!("创建注册任务失败: {}", err);
    }
}
