use serde::{Deserialize, Serialize};

#[derive(Serialize)]
pub struct ResponseParam {
    pub cmd: String,
    pub rslt: String,
    pub svc: String,
}

#[derive(Deserialize)]
pub struct RequestParam {
    pub cmd: String,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ResponseBody {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub param: Option<ResponseParam>,
    pub rslt: String,
    pub rt: String,
    pub tab_id: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RequestBody {
    pub param: Option<RequestParam>,
    pub tab_id: String,
}
