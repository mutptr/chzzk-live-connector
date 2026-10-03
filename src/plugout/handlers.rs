use axum::{Json, Router, extract::State, middleware, routing::post};
use http::{HeaderName, Method, StatusCode};
use tower_http::cors::{self, CorsLayer};

use super::{
    codec::codec_middleware,
    models::{RequestBody, ResponseBody, ResponseParam},
    session::SessionManager,
};

#[derive(Clone)]
pub struct PlugoutState {
    pub session_manager: SessionManager,
}

impl PlugoutState {
    pub fn new() -> Self {
        Self {
            session_manager: SessionManager::new(),
        }
    }
}

impl Default for PlugoutState {
    fn default() -> Self {
        Self::new()
    }
}

pub fn create_router(key: impl Into<String>) -> Router {
    Router::new()
        .route("/auth", post(auth_handler))
        .route("/reconnect", post(reconnect_handler))
        .route("/ping", post(ping_handler))
        .route("/msg", post(msg_handler))
        .layer(
            CorsLayer::new()
                .allow_origin(cors::Any)
                .allow_headers([
                    HeaderName::from_static("x-plugout-referer"),
                    HeaderName::from_static("x-plugout-window"),
                ])
                .expose_headers([HeaderName::from_static("x-nliveconnector-version")])
                .allow_methods([Method::GET, Method::POST, Method::OPTIONS]),
        )
        .layer(middleware::from_fn_with_state(
            key.into(),
            codec_middleware,
        ))
        .with_state(PlugoutState::new())
}

async fn auth_handler(State(state): State<PlugoutState>) -> Json<ResponseBody> {
    let tab_id = SessionManager::create_tab_id();
    state.session_manager.create_session(tab_id.clone());

    tracing::info!(tab_id, "new tab");

    Json(ResponseBody {
        param: None,
        rslt: "true".to_owned(),
        rt: "auth".to_owned(),
        tab_id,
    })
}

async fn reconnect_handler(
    State(state): State<PlugoutState>,
    Json(payload): Json<RequestBody>,
) -> Json<ResponseBody> {
    let tab_id = payload.tab_id;
    state.session_manager.create_session(tab_id.clone());

    tracing::info!(tab_id, "reconnect");

    Json(ResponseBody {
        param: None,
        rslt: "true".to_owned(),
        rt: "reconnect".to_owned(),
        tab_id,
    })
}

async fn ping_handler(
    State(state): State<PlugoutState>,
    Json(payload): Json<RequestBody>,
) -> Result<Json<ResponseBody>, StatusCode> {
    let Some(mut queue) = state.session_manager.get_session_mut(&payload.tab_id) else {
        tracing::warn!("unknown tab");
        return Err(StatusCode::BAD_REQUEST);
    };

    let span = tracing::info_span!("session", tab_id = payload.tab_id);
    let _enter = span.enter();

    if let Some(msg) = queue.pop_front()
        && let Some(param) = process_message(&msg)
    {
        return Ok(Json(ResponseBody {
            param: Some(param),
            rslt: "true".to_owned(),
            rt: "msg".to_owned(),
            tab_id: payload.tab_id,
        }));
    }

    Ok(Json(ResponseBody {
        param: None,
        rslt: "true".to_owned(),
        rt: "pong".to_owned(),
        tab_id: payload.tab_id,
    }))
}

async fn msg_handler(
    State(state): State<PlugoutState>,
    Json(payload): Json<RequestBody>,
) -> Result<Json<ResponseBody>, StatusCode> {
    let Some(_) = state.session_manager.get_session_mut(&payload.tab_id) else {
        tracing::warn!("unknown tab id");
        return Err(StatusCode::BAD_REQUEST);
    };

    let span = tracing::info_span!("session", tab_id = payload.tab_id);
    let _enter = span.enter();

    if let Some(param) = payload.param {
        if !state
            .session_manager
            .push_message(&payload.tab_id, param.cmd)
        {
            tracing::warn!("enqueue failed");
        }
    } else {
        tracing::warn!("cmd is null");
    }

    Ok(Json(ResponseBody {
        param: None,
        rslt: "true".to_owned(),
        rt: "ok".to_owned(),
        tab_id: payload.tab_id.clone(),
    }))
}

pub(crate) fn process_message(msg: &str) -> Option<ResponseParam> {
    let hls_port;
    let (cmd, rslt) = match msg {
        "isInstall" => ("isInstall", "true"),
        "launchNative" => ("launchNative", "true"),
        "getLiveConnectorStatus" => ("getLiveConnectorStatus", "2"),
        "getHlsPort" => {
            hls_port = crate::config::HLS_ADDRESS.port().to_string();
            ("getHlsPort", hls_port.as_str())
        }
        _ => {
            tracing::warn!("unknown message: {}", msg);
            return None;
        }
    };

    tracing::info!("cmd: {}, rslt: {}", cmd, rslt);

    Some(ResponseParam {
        cmd: cmd.to_owned(),
        rslt: rslt.to_owned(),
        svc: "nliveconnector".to_owned(),
    })
}
