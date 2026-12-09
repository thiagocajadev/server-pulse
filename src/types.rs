use serde::{Deserialize, Serialize};

/// Snapshot instantâneo de saúde do servidor — resposta JSON da API
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct HealthResponse {
    pub cpu_percent: f32,
    pub memory_percent: f32,
    pub memory_cache_percent: f32,
    pub cpu_cores_percent: Vec<f32>,
    pub cpu_steal_percent: f32,
    pub disk_percent: f32,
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
