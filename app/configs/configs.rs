use anyhow::Ok;
use serde::Deserialize;
use std::sync::OnceLock;


#[derive(Clone, Deserialize)]
pub struct  Settings  {
    pub postgres_user: String,
    pub postgres_password: String,
    pub postgres_db: String,
    pub postgres_port: u16,

    pub database_url: String,

    #[serde(default = "default_host")]
    pub app_host: String,

    #[serde(default = "default_port")]
    pub app_port: u16,
    
    pub rust_log: String,

    pub jwt_secret: String,
    pub app_secret_key: String,

}

fn default_host() -> String {"0.0.0.0".into()}
fn default_port() -> u16 { 8000 }


impl Settings {
    pub fn load() -> anyhow::Result<Self> {
        dotenvy::dotenv().ok();
        Ok(envy::from_env()?)
    }

    pub fn addr(&self) -> String {
        format!("{}:{}", self.app_host, self.app_port)
    }
}

static SETTINGS: OnceLock<Settings> = OnceLock::new();

pub fn settings() -> &'static Settings {
    SETTINGS.get_or_init(|| Settings::load().expect("failed to load settings from .env"))
}