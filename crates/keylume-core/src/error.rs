use thiserror::Error;

/// Errors surfaced by Keylume's core. Messages are written to be shown to a person.
#[derive(Debug, Error)]
pub enum CoreError {
    #[error("клавиатура не найдена")]
    NotFound,
    #[error("не удалось связаться с клавиатурой: {0}")]
    Hid(String),
    #[error("клавиатура не ответила на запрос состояния: {0}")]
    StateRead(String),
    #[error("ошибка протокола: {0}")]
    Protocol(String),
    #[error("не удалось сохранить профили: {0}")]
    Store(String),
    #[error("{0}")]
    Unsupported(String),
}
