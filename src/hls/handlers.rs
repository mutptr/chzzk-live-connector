use axum::{
    Router,
    extract::{OriginalUri, Request, State},
    middleware::{self, Next},
    response::Response,
    routing::get,
};
use base64::Engine;
use http::{HeaderMap, HeaderName, HeaderValue, StatusCode, header};
use tower_http::cors::{self, CorsLayer};

use super::{api::ApiClient, cache::CdnCache, error::HlsError};

#[derive(Clone)]
pub struct HlsState {
    pub cdn_cache: CdnCache,
    pub api_client: ApiClient,
}

impl HlsState {
    pub fn new() -> Self {
        Self {
            cdn_cache: CdnCache::new(),
            api_client: ApiClient::new(),
        }
    }
}

impl Default for HlsState {
    fn default() -> Self {
        Self::new()
    }
}

async fn version_header_middleware(req: Request, next: Next) -> Response {
    let mut res = next.run(req).await;
    res.headers_mut().insert(
        "x-nliveconnector-version",
        HeaderValue::from_static(crate::config::NLIVECONNECTOR_VERSION),
    );
    res.headers_mut()
        .insert(header::CACHE_CONTROL, HeaderValue::from_static("no-cache"));
    res
}

pub fn create_router() -> Router {
    Router::new()
        .route("/api/v1/qoe", get(qoe_handler))
        .route("/{*path}", get(hls_handler))
        .layer(
            CorsLayer::new()
                .allow_origin(cors::Any)
                .expose_headers([HeaderName::from_static("x-nliveconnector-version")]),
        )
        .layer(middleware::from_fn(version_header_middleware))
        .with_state(HlsState::new())
}

async fn qoe_handler() -> StatusCode {
    StatusCode::NOT_FOUND
}

async fn hls_handler(
    uri: OriginalUri,
    State(state): State<HlsState>,
    req_headers: HeaderMap,
) -> Result<(HeaderMap, axum::body::Body), HlsError> {
    let result = serve(&uri, &state, &req_headers).await;

    if let Err(err) = &result {
        tracing::warn!("{} {}", uri.path(), err);
    }

    result
}

async fn serve(
    uri: &OriginalUri,
    state: &HlsState,
    req_headers: &HeaderMap,
) -> Result<(HeaderMap, axum::body::Body), HlsError> {
    let path = uri.path();
    let query = uri.query();
    let key = cache_key(path).ok_or(HlsError::BadPath)?;
    let headers = forward_headers(req_headers);

    if let Some(cdn_url) = query.and_then(parse_cdn_url) {
        return resolve_cdn_url(&cdn_url, state, key, &headers).await;
    }

    if let Some(base) = state.cdn_cache.get(key) {
        let url = target_url(&base, path, query);
        return state.api_client.fetch_content(&url, &headers).await;
    }

    tracing::debug!("fallback: {path}");
    let (base, response) = state
        .api_client
        .try_fallback(&target_url("", path, query), &headers)
        .await?;
    state.cdn_cache.insert(key.to_owned(), base.to_owned());
    Ok(response)
}

fn cache_key(path: &str) -> Option<&str> {
    path.split('/').filter(|s| !s.is_empty()).nth(2)
}

fn target_url(base: &str, path: &str, query: Option<&str>) -> String {
    match query {
        Some(q) => format!("{base}{path}?{q}"),
        None => format!("{base}{path}"),
    }
}

fn forward_headers(src: &HeaderMap) -> HeaderMap {
    use header::{ORIGIN, RANGE, REFERER, USER_AGENT};

    [RANGE, USER_AGENT, REFERER, ORIGIN]
        .into_iter()
        .filter_map(|name| src.get(&name).map(|value| (name, value.clone())))
        .collect()
}

fn parse_cdn_url(query: &str) -> Option<String> {
    let decoded = urlencoding::decode(query).ok()?;
    serde_urlencoded::from_str::<Vec<(String, String)>>(&decoded)
        .ok()?
        .into_iter()
        .find(|(key, _)| key == "cdn_url")
        .map(|(_, value)| value)
}

async fn resolve_cdn_url(
    cdn_url: &str,
    state: &HlsState,
    key: &str,
    headers: &HeaderMap,
) -> Result<(HeaderMap, axum::body::Body), HlsError> {
    let decoded = base64::engine::general_purpose::STANDARD
        .decode(cdn_url)
        .map_err(|_| HlsError::BadCdnUrl)?;

    let url = String::from_utf8_lossy(&decoded);
    tracing::debug!("resolve cdn_url: {url}");

    let parsed = url.parse::<reqwest::Url>().map_err(|_| HlsError::BadCdnUrl)?;
    let base = format!("{}://{}", parsed.scheme(), parsed.host_str().unwrap_or(""));
    state.cdn_cache.insert(key.to_owned(), base);

    state.api_client.fetch_content(&url, headers).await
}
