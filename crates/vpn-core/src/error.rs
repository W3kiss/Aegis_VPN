use thiserror::Error;

pub type Result<T> = std::result::Result<T, Error>;

#[derive(Debug, Error)]
pub enum Error {
    #[error("неподдерживаемая схема ссылки: {0}")]
    UnsupportedScheme(String),
    #[error("неподдерживаемая опция: {0}")]
    Unsupported(String),
    #[error("некорректная ссылка: {0}")]
    InvalidLink(String),
    #[error("не хватает поля: {0}")]
    MissingField(&'static str),
    #[error("ввод-вывод: {0}")]
    Io(#[from] std::io::Error),
    #[error("json: {0}")]
    Json(#[from] serde_json::Error),
    #[error("сервер не найден: {0}")]
    ServerNotFound(String),
    #[error("{0}")]
    Other(String),
}
