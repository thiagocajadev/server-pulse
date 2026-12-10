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

/// Rounds a percentage to one decimal place.
fn one_decimal(value: f32) -> f32 {
    (value * 10.0).round() / 10.0
}

impl HealthResponse {
    /// The same reading with every percentage at one decimal place, as the API promises.
    /// The server keeps full precision; only the answer is rounded.
    pub fn rounded(&self) -> HealthResponse {
        let round_all = |values: &[f32]| values.iter().copied().map(one_decimal).collect();
        HealthResponse {
            cpu_percent: one_decimal(self.cpu_percent),
            memory_percent: one_decimal(self.memory_percent),
            memory_cache_percent: one_decimal(self.memory_cache_percent),
            cpu_cores_percent: round_all(&self.cpu_cores_percent),
            cpu_steal_percent: one_decimal(self.cpu_steal_percent),
            disk_percent: one_decimal(self.disk_percent),
            load_percent: LoadPercent {
                m1: one_decimal(self.load_percent.m1),
                m5: one_decimal(self.load_percent.m5),
                m15: one_decimal(self.load_percent.m15),
            },
            uptime_days: self.uptime_days,
            cpu_minutes: round_all(&self.cpu_minutes),
        }
    }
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_rounded_keeps_one_decimal() {
        let raw = HealthResponse {
            cpu_percent: 2.3046076,
            memory_percent: 16.317719,
            memory_cache_percent: 73.542,
            cpu_cores_percent: vec![2.6000023, 2.0080328],
            cpu_steal_percent: 0.2004008,
            disk_percent: 50.21363,
            load_percent: LoadPercent {
                m1: 37.0,
                m5: 36.55,
                m15: 34.04,
            },
            uptime_days: 2,
            cpu_minutes: vec![19.96, 24.849],
        };
        let json = serde_json::to_string(&raw.rounded()).unwrap();
        assert_eq!(
            json,
            r#"{"cpu_percent":2.3,"memory_percent":16.3,"memory_cache_percent":73.5,"cpu_cores_percent":[2.6,2.0],"cpu_steal_percent":0.2,"disk_percent":50.2,"load_percent":{"m1":37.0,"m5":36.6,"m15":34.0},"uptime_days":2,"cpu_minutes":[20.0,24.8]}"#
        );
    }
}
