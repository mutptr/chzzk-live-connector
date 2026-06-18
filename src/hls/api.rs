use axum::body::Body;
use http::{HeaderMap, StatusCode, header};
use reqwest::Client;

use super::error::HlsError;

#[derive(Clone)]
pub struct ApiClient {
    client: Client,
}

impl ApiClient {
    pub fn new() -> Self {
        Self {
            client: Client::new(),
        }
    }

    pub async fn fetch_content(
        &self,
        url: &str,
        headers: &HeaderMap,
    ) -> Result<(HeaderMap, Body), HlsError> {
        let response = self
            .client
            .get(url)
            .headers(headers.clone())
            .send()
            .await?;

        if !response.status().is_success() {
            let code = StatusCode::from_u16(response.status().as_u16())
                .unwrap_or(StatusCode::BAD_GATEWAY);
            return Err(HlsError::UpstreamStatus(code));
        }

        let content_type = response.headers().get(header::CONTENT_TYPE);

        let mut headers = HeaderMap::new();

        if let Some(content_type) = content_type {
            headers.insert(header::CONTENT_TYPE, content_type.clone());
        }

        let stream = response.bytes_stream();

        Ok((headers, Body::from_stream(stream)))
    }

    pub async fn try_fallback(
        &self,
        path: &str,
        headers: &HeaderMap,
    ) -> Result<(&'static str, (HeaderMap, Body)), HlsError> {
        for base_url in crate::config::FALLBACK_CDN_URLS {
            let full_url = format!("{}{}", base_url, path);
            if let Ok(response) = self.fetch_content(&full_url, headers).await {
                return Ok((base_url, response));
            }
        }

        Err(HlsError::FallbackFailed)
    }
}

impl Default for ApiClient {
    fn default() -> Self {
        Self::new()
    }
}
