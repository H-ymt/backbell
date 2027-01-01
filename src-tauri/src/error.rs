use crate::poller::PollStatusKind;
use serde::Serialize;
use thiserror::Error;

#[derive(Debug, Error)]
pub enum ApiError {
    #[error("API キーが設定されていません")]
    MissingApiKey,
    #[error("スペースホストは example.backlog.jp の形で入力してください（backlog.jp / backlog.com / backlogtool.com）")]
    InvalidHost,
    #[error("キーチェーンを利用できません: {0}")]
    Keychain(String),
    #[error("認証に失敗しました (HTTP {status})")]
    Auth { status: u16 },
    #[error("レート制限に達しました (HTTP 429)")]
    RateLimited,
    #[error("ネットワークエラー: {0}")]
    Network(String),
    #[error("Backlog API エラー (HTTP {status})")]
    Http { status: u16 },
    #[error("Backlog の応答が大きすぎます")]
    ResponseTooLarge,
    #[error("応答の解析に失敗しました: {0}")]
    Parse(String),
}

impl ApiError {
    pub fn kind(&self) -> PollStatusKind {
        match self {
            Self::MissingApiKey => PollStatusKind::MissingKey,
            Self::InvalidHost => PollStatusKind::Error,
            Self::Auth { .. } => PollStatusKind::AuthError,
            Self::RateLimited => PollStatusKind::RateLimited,
            Self::Network(_) => PollStatusKind::NetworkError,
            Self::Http { .. } | Self::ResponseTooLarge | Self::Parse(_) | Self::Keychain(_) => {
                PollStatusKind::Error
            }
        }
    }

    /// ログに書く失敗の種類。`Display` はホスト名や応答の一部を含みうるので、ログには使わない。
    pub fn log_label(&self) -> String {
        match self {
            Self::MissingApiKey => "API キー未設定".into(),
            Self::InvalidHost => "ホストの形式".into(),
            Self::Keychain(_) => "キーチェーン".into(),
            Self::Auth { status } | Self::Http { status } => format!("HTTP {status}"),
            Self::RateLimited => "HTTP 429".into(),
            Self::Network(_) => "通信エラー".into(),
            Self::ResponseTooLarge => "応答が大きすぎる".into(),
            Self::Parse(_) => "応答の解析".into(),
        }
    }

    pub fn from_status(status: u16) -> Self {
        match status {
            401 | 403 => Self::Auth { status },
            429 => Self::RateLimited,
            other => Self::Http { status: other },
        }
    }
}

impl From<reqwest::Error> for ApiError {
    fn from(value: reqwest::Error) -> Self {
        if value.is_timeout() || value.is_connect() || value.is_request() {
            Self::Network(sanitize_network_message(&value.to_string()))
        } else if let Some(status) = value.status() {
            Self::from_status(status.as_u16())
        } else {
            Self::Network(sanitize_network_message(&value.to_string()))
        }
    }
}

/// Drop query strings so API keys never appear in error text.
pub fn sanitize_network_message(message: &str) -> String {
    message
        .split_whitespace()
        .map(|part| {
            if let Some((base, _)) = part.split_once('?') {
                format!("{base}?[redacted]")
            } else {
                part.to_string()
            }
        })
        .collect::<Vec<_>>()
        .join(" ")
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ConnectionTestResult {
    pub ok: bool,
    pub user_name: Option<String>,
    pub user_id: Option<String>,
    pub error: Option<String>,
}

impl ConnectionTestResult {
    pub fn success(user_name: String, user_id: String) -> Self {
        Self {
            ok: true,
            user_name: Some(user_name),
            user_id: Some(user_id),
            error: None,
        }
    }

    pub fn failure(error: impl Into<String>) -> Self {
        Self {
            ok: false,
            user_name: None,
            user_id: None,
            error: Some(error.into()),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn maps_auth_and_rate_limit_status() {
        assert!(matches!(ApiError::from_status(401), ApiError::Auth { status: 401 }));
        assert!(matches!(ApiError::from_status(403), ApiError::Auth { status: 403 }));
        assert!(matches!(ApiError::from_status(429), ApiError::RateLimited));
        assert!(matches!(ApiError::from_status(500), ApiError::Http { status: 500 }));
    }

    #[test]
    fn sanitizes_query_strings_in_network_errors() {
        let raw = "error sending request for url (https://example.backlog.jp/api/v2/notifications?apiKey=secret-value&count=100)";
        let sanitized = sanitize_network_message(raw);
        assert!(!sanitized.contains("secret-value"));
        assert!(sanitized.contains("[redacted]"));
    }
}
