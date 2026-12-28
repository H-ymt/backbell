use crate::backlog::Notification;
use crate::error::ApiError;
use url::Url;

pub const DEFAULT_HOST: &str = "globetails.backlog.jp";

pub fn normalize_host(input: &str) -> Result<String, ApiError> {
    let trimmed = input.trim();
    if trimmed.is_empty() {
        return Err(ApiError::InvalidHost);
    }

    let candidate = if trimmed.contains("://") {
        trimmed.to_string()
    } else {
        format!("https://{trimmed}")
    };

    let parsed = Url::parse(&candidate).map_err(|_| ApiError::InvalidHost)?;
    let host = parsed.host_str().ok_or(ApiError::InvalidHost)?;
    if host.is_empty() || host.contains(' ') {
        return Err(ApiError::InvalidHost);
    }
    Ok(host.to_ascii_lowercase())
}

pub fn api_origin(host: &str, override_base: Option<&str>) -> Result<String, ApiError> {
    if let Some(base) = override_base {
        let trimmed = base.trim().trim_end_matches('/');
        if trimmed.is_empty() {
            return Err(ApiError::InvalidHost);
        }
        return Ok(trimmed.to_string());
    }
    let host = normalize_host(host)?;
    Ok(format!("https://{host}"))
}

pub fn space_root_url(host: &str) -> Result<String, ApiError> {
    let host = normalize_host(host)?;
    Ok(format!("https://{host}/"))
}

pub fn issue_url(host: &str, issue_key: &str) -> Result<String, ApiError> {
    let host = normalize_host(host)?;
    let key = issue_key.trim();
    if key.is_empty() {
        return space_root_url(&host);
    }
    Ok(format!("https://{host}/view/{key}"))
}

pub fn notification_target_url(host: &str, notification: &Notification) -> Result<String, ApiError> {
    match notification.issue_key() {
        Some(key) => issue_url(host, key),
        None => space_root_url(host),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::backlog::{Issue, Notification};

    fn notification_with_issue(key: Option<&str>) -> Notification {
        Notification {
            id: 1,
            already_read: false,
            reason: 2,
            issue: key.map(|issue_key| Issue {
                issue_key: issue_key.to_string(),
                summary: Some("summary".into()),
            }),
            comment: None,
            sender: None,
            created: None,
        }
    }

    #[test]
    fn builds_issue_view_url() {
        let url = issue_url("globetails.backlog.jp", "PROJ-12").unwrap();
        assert_eq!(url, "https://globetails.backlog.jp/view/PROJ-12");
    }

    #[test]
    fn falls_back_to_space_root_without_issue() {
        let notification = notification_with_issue(None);
        let url = notification_target_url("globetails.backlog.jp", &notification).unwrap();
        assert_eq!(url, "https://globetails.backlog.jp/");
    }

    #[test]
    fn uses_issue_url_when_issue_key_exists() {
        let notification = notification_with_issue(Some("BLG-9"));
        let url = notification_target_url("https://Globetails.backlog.jp/", &notification).unwrap();
        assert_eq!(url, "https://globetails.backlog.jp/view/BLG-9");
    }

    #[test]
    fn normalizes_host_from_url() {
        assert_eq!(
            normalize_host("https://globetails.backlog.jp/dashboard").unwrap(),
            "globetails.backlog.jp"
        );
    }
}
