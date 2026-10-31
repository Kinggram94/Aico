use serde::{Serialize, Serializer};

#[derive(Debug, thiserror::Error)]
pub enum AppError {
    #[error("{0}")]
    Message(String),
    #[error("数据库错误：{0}")]
    Db(#[from] rusqlite::Error),
    #[error("文件读写失败：{0}")]
    Io(#[from] std::io::Error),
    #[error("网络请求失败：{0}")]
    Http(#[from] reqwest::Error),
    #[error("数据格式错误：{0}")]
    Json(#[from] serde_json::Error),
    #[error("图片处理失败：{0}")]
    Image(#[from] image::ImageError),
    #[error("任务已取消")]
    Cancelled,
    #[error("{message}")]
    Upstream {
        message: String,
        retryable: bool,
        status: Option<u16>,
    },
}

impl AppError {
    pub fn msg(value: impl Into<String>) -> Self {
        Self::Message(value.into())
    }

    pub fn upstream(message: impl Into<String>, retryable: bool, status: Option<u16>) -> Self {
        Self::Upstream {
            message: message.into(),
            retryable,
            status,
        }
    }

    pub fn is_retryable(&self) -> bool {
        match self {
            Self::Upstream { retryable, .. } => *retryable,
            Self::Http(error) => error.is_timeout() || error.is_connect(),
            _ => false,
        }
    }

    pub fn is_cancelled(&self) -> bool {
        matches!(self, Self::Cancelled)
    }

    /// 连接层失败（拒绝连接/连接超时）：本地模型复位/切换架构时端口还没起来。
    pub fn is_connection(&self) -> bool {
        match self {
            Self::Http(error) => error.is_connect() || error.is_timeout(),
            Self::Upstream {
                message,
                retryable: true,
                ..
            } => message.contains("无法连接模型服务") || message.contains("连接模型服务超时"),
            _ => false,
        }
    }
}

impl Serialize for AppError {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: Serializer,
    {
        serializer.serialize_str(&self.to_string())
    }
}

pub type AppResult<T> = Result<T, AppError>;

pub trait OptionExt<T> {
    fn or_not_found(self, message: &str) -> AppResult<T>;
}

impl<T> OptionExt<T> for Option<T> {
    fn or_not_found(self, message: &str) -> AppResult<T> {
        self.ok_or_else(|| AppError::msg(message))
    }
}
