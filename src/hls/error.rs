use axum::response::{IntoResponse, Response};
use http::StatusCode;

#[derive(thiserror::Error, Debug)]
pub enum HlsError {
    #[error("bad path")]
    BadPath,
    #[error("cdn_url decode failed")]
    BadCdnUrl,
    #[error("upstream request failed: {0}")]
    Upstream(#[from] reqwest::Error),
    #[error("upstream bad status: {0}")]
    UpstreamStatus(StatusCode),
    #[error("fallback failed")]
    FallbackFailed,
}

impl IntoResponse for HlsError {
    fn into_response(self) -> Response {
        let status = match self {
            HlsError::BadPath | HlsError::BadCdnUrl | HlsError::FallbackFailed => {
                StatusCode::BAD_REQUEST
            }
            HlsError::Upstream(_) => StatusCode::BAD_GATEWAY,
            HlsError::UpstreamStatus(code) => code,
        };

        status.into_response()
    }
}
