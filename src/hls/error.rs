use axum::response::{IntoResponse, Response};
use http::StatusCode;

#[derive(thiserror::Error, Debug)]
pub enum HlsError {
    #[error("잘못된 경로")]
    BadPath,
    #[error("cdn_url 디코드 실패")]
    BadCdnUrl,
    #[error("upstream 요청 실패: {0}")]
    Upstream(#[from] reqwest::Error),
    #[error("upstream 비정상 응답: {0}")]
    UpstreamStatus(StatusCode),
    #[error("fallback 해석 실패")]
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
