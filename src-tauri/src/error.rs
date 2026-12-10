//! 统一的错误类型：前端只认 `code`（见 src/api.ts 的 `ApiError`）。

use serde::Serialize;
use std::fmt;

/// 序列化为 `{ "code": "conflict", "message": "文件在别处被修改" }`。
#[derive(Debug, Clone, Serialize)]
pub struct AppError {
    pub code: &'static str,
    pub message: String,
}

pub const CONFLICT: &str = "conflict";
pub const NO_ROOT: &str = "no_root";
pub const NOT_FOUND: &str = "not_found";
pub const INVALID: &str = "invalid";
pub const IO: &str = "io";

impl AppError {
    pub fn conflict(message: impl Into<String>) -> Self {
        Self { code: CONFLICT, message: message.into() }
    }

    pub fn no_root() -> Self {
        Self { code: NO_ROOT, message: "尚未选择日记文件夹".to_string() }
    }

    pub fn not_found(message: impl Into<String>) -> Self {
        Self { code: NOT_FOUND, message: message.into() }
    }

    pub fn invalid(message: impl Into<String>) -> Self {
        Self { code: INVALID, message: message.into() }
    }

    pub fn io(message: impl Into<String>) -> Self {
        Self { code: IO, message: message.into() }
    }
}

impl fmt::Display for AppError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}: {}", self.code, self.message)
    }
}

impl std::error::Error for AppError {}

impl From<std::io::Error> for AppError {
    fn from(e: std::io::Error) -> Self {
        Self { code: IO, message: e.to_string() }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn serializes_code_and_message() {
        let json = serde_json::to_string(&AppError::conflict("文件在别处被修改")).unwrap();
        assert_eq!(json, r#"{"code":"conflict","message":"文件在别处被修改"}"#);
    }

    #[test]
    fn io_error_maps_to_io_code() {
        let err: AppError =
            std::io::Error::new(std::io::ErrorKind::PermissionDenied, "拒绝访问").into();
        assert_eq!(err.code, "io");
        assert!(err.message.contains("拒绝访问"));
    }

    #[test]
    fn no_root_code() {
        assert_eq!(AppError::no_root().code, "no_root");
    }
}
