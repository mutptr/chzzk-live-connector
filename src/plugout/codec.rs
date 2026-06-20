use axum::{
    body::{Body, to_bytes},
    extract::{Request, State},
    middleware::Next,
    response::Response,
};
use base64::{Engine, engine::general_purpose};
use http::{HeaderValue, Method, header};
use reqwest::StatusCode;

#[derive(Clone)]
pub struct XorCodec {
    key: String,
}

impl XorCodec {
    pub fn new(key: impl Into<String>) -> Self {
        XorCodec { key: key.into() }
    }

    fn xor_bytes(&self, data: &[u8]) -> Vec<u8> {
        let key_bytes = self.key.as_bytes();
        data.iter()
            .zip(key_bytes.iter().cycle())
            .map(|(&data_byte, &key_byte)| data_byte ^ key_byte)
            .collect()
    }

    fn encode(&self, data: &[u8]) -> String {
        let encoded_bytes = self.xor_bytes(data);
        general_purpose::STANDARD.encode(encoded_bytes)
    }

    fn decode(&self, data: &[u8]) -> Result<Vec<u8>, base64::DecodeError> {
        let decoded = general_purpose::STANDARD.decode(data)?;
        Ok(self.xor_bytes(&decoded))
    }
}

pub async fn codec_middleware(
    State(key): State<String>,
    request: Request,
    next: Next,
) -> Result<Response, StatusCode> {
    let codec = XorCodec::new(key);

    let (mut parts, body) = request.into_parts();
    let bytes = to_bytes(body, crate::config::MAX_BODY_BYTES)
        .await
        .map_err(|_| StatusCode::BAD_REQUEST)?;

    let (parts, request_body) = if parts.method == Method::POST {
        match codec.decode(&bytes) {
            Ok(decoded) => {
                parts.headers.insert(
                    header::CONTENT_TYPE,
                    HeaderValue::from_static("application/json; charset=utf-8"),
                );
                (parts, Body::from(decoded))
            }
            Err(_) => return Err(StatusCode::BAD_REQUEST),
        }
    } else {
        (parts, Body::from(bytes))
    };

    let request = Request::from_parts(parts, request_body);
    let response = next.run(request).await;

    let (parts, body) = response.into_parts();
    let bytes = to_bytes(body, crate::config::MAX_BODY_BYTES)
        .await
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
    let encoded_body = codec.encode(&bytes);

    Ok(Response::from_parts(parts, Body::from(encoded_body)))
}
