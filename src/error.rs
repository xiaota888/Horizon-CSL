// SPDX-License-Identifier: GPL-3.0-only
use std::fmt::{Display, Formatter};

#[derive(Debug)]
pub enum Error {
    Invalid(String),
    Io(std::io::Error),
    Image(image::ImageError),
    Json(serde_json::Error),
    Network(String),
    Security(String),
    NotFound,
    Cancelled,
}
impl Display for Error {
    fn fmt(&self, f: &mut Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Invalid(s) | Self::Network(s) | Self::Security(s) => f.write_str(s),
            Self::NotFound => f.write_str("资源明确不存在"),
            Self::Io(e) => e.fmt(f),
            Self::Image(e) => e.fmt(f),
            Self::Json(e) => e.fmt(f),
            Self::Cancelled => f.write_str("请求已取消"),
        }
    }
}
impl std::error::Error for Error {}
#[cfg(not(target_arch = "wasm32"))]
impl Error {
    pub(crate) fn repeat(&self) -> Self {
        match self {
            Self::Cancelled => Self::Cancelled,
            Self::NotFound => Self::NotFound,
            Self::Network(message) => Self::Network(message.clone()),
            Self::Security(message) => Self::Security(message.clone()),
            Self::Io(error) => Self::Io(std::io::Error::new(error.kind(), error.to_string())),
            _ => Self::Invalid(self.to_string()),
        }
    }
}
impl From<std::io::Error> for Error {
    fn from(e: std::io::Error) -> Self {
        Self::Io(e)
    }
}
impl From<image::ImageError> for Error {
    fn from(e: image::ImageError) -> Self {
        Self::Image(e)
    }
}
impl From<serde_json::Error> for Error {
    fn from(e: serde_json::Error) -> Self {
        Self::Json(e)
    }
}
pub type Result<T> = std::result::Result<T, Error>;
