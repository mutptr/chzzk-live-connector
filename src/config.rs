pub const PLUGOUT_ADDRESS: &str = "127.0.0.1:36528";
pub const HLS_HOST: &str = "127.0.0.1";
pub const HLS_PORT: &str = "17080";

pub const ENCRYPT_KEY: &str = "8EDD7B56DB9540E6BE7487A6D3FE196E";

pub const NLIVECONNECTOR_VERSION: &str = "2.2.0.5";

pub const FALLBACK_CDN_URLS: &[&str] = &[
    "https://livecloud.akamaized.net",
    "https://livecloud.pstatic.net",
    "https://ex-nlive-streaming.navercdn.com",
    "https://nvelop-livecloud.pstatic.net",
];

pub const MAX_CDN_CACHE: usize = 256;
pub const MAX_SESSIONS: usize = 256;

pub const MAX_BODY_BYTES: usize = 4096;
