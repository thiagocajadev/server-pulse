use serde::{Deserialize, Serialize};

/// Load average as % of the cores, for the last 1, 5 and 15 minutes.
#[derive(Debug, Clone, Copy, Default, PartialEq, Serialize, Deserialize)]
pub struct LoadPercent {
    pub m1: f32,
    pub m5: f32,
    pub m15: f32,
}

/// Snapshot instantâneo de saúde do servidor — resposta JSON da API
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct HealthResponse {
    pub cpu_percent: f32,
    pub memory_percent: f32,
    pub memory_cache_percent: f32,
    pub cpu_cores_percent: Vec<f32>,
    pub cpu_steal_percent: f32,
    pub disk_percent: f32,
    pub load_percent: LoadPercent,
    pub uptime_days: u32,
    pub cpu_minutes: Vec<f32>,
}

/// Estado do servidor — três casos exclusivos
#[derive(Debug, Clone, PartialEq)]
pub enum ServerState {
    /// Nunca houve leitura boa → 503
    Waiting,
    /// Última leitura boa → 200
    Ready(HealthResponse),
    /// Falha na última leitura → 500 (não volta a Waiting até próxima leitura boa)
    Failed,
}
