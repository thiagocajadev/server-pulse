use std::sync::Arc;
use std::time::Duration;
use tokio::sync::RwLock;
use tokio::time::interval;

use crate::types::{HealthResponse, ServerState};

#[derive(Debug, Clone, Copy, PartialEq)]
struct CpuSnapshot {
    total: u64,
    idle_total: u64,
}

#[derive(Debug)]
enum ParseError {
    InvalidFormat,
    MissingValue,
}

impl std::fmt::Display for ParseError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            ParseError::InvalidFormat => write!(f, "formato inválido"),
            ParseError::MissingValue => write!(f, "valor ausente"),
        }
    }
}

/// Parse /proc/stat first line: "cpu user nice system idle iowait irq softirq steal guest guest_nice"
/// Returns (total, idle_total) where guest/guest_nice are NOT added again (already inside user/nice)
fn parse_cpu(stat_text: &str) -> Result<CpuSnapshot, ParseError> {
    let line = stat_text
        .lines()
        .find(|l| l.starts_with("cpu "))
        .ok_or(ParseError::InvalidFormat)?;

    let parts: Vec<&str> = line.split_whitespace().collect();
    // cpu user nice system idle iowait irq softirq steal guest guest_nice
    if parts.len() < 9 {
        return Err(ParseError::InvalidFormat);
    }

    let user: u64 = parts[1].parse().map_err(|_| ParseError::InvalidFormat)?;
    let nice: u64 = parts[2].parse().map_err(|_| ParseError::InvalidFormat)?;
    let system: u64 = parts[3].parse().map_err(|_| ParseError::InvalidFormat)?;
    let idle: u64 = parts[4].parse().map_err(|_| ParseError::InvalidFormat)?;
    let iowait: u64 = parts[5].parse().map_err(|_| ParseError::InvalidFormat)?;
    let irq: u64 = parts[6].parse().map_err(|_| ParseError::InvalidFormat)?;
    let softirq: u64 = parts[7].parse().map_err(|_| ParseError::InvalidFormat)?;
    let steal: u64 = parts[8].parse().map_err(|_| ParseError::InvalidFormat)?;
    // guest (parts[9]) and guest_nice (parts[10]) are already included in user/nice — ignore

    let total = user + nice + system + idle + iowait + irq + softirq + steal;
    let idle_total = idle + iowait;

    Ok(CpuSnapshot { total, idle_total })
}

/// Parse /proc/meminfo for MemTotal and MemAvailable (fallback: MemFree + Buffers + Cached)
/// Returns memory_percent as f32 (0.0 to 100.0)
fn parse_mem(meminfo_text: &str) -> Result<f32, ParseError> {
    let mut mem_total: Option<u64> = None;
    let mut mem_available: Option<u64> = None;
    let mut mem_free: Option<u64> = None;
    let mut buffers: Option<u64> = None;
    let mut cached: Option<u64> = None;

    for line in meminfo_text.lines() {
        let parts: Vec<&str> = line.split(':').collect();
        if parts.len() != 2 {
            continue;
        }
        let key = parts[0].trim();
        let val_str = parts[1].split_whitespace().next().unwrap_or("");
        let val: u64 = val_str.parse().map_err(|_| ParseError::InvalidFormat)?;

        match key {
            "MemTotal" => mem_total = Some(val),
            "MemAvailable" => mem_available = Some(val),
            "MemFree" => mem_free = Some(val),
            "Buffers" => buffers = Some(val),
            "Cached" => cached = Some(val),
            _ => {}
        }
    }

    let total = mem_total.ok_or(ParseError::MissingValue)?;

    let available = mem_available
        .or_else(|| Some(mem_free.unwrap_or(0) + buffers.unwrap_or(0) + cached.unwrap_or(0)))
        .ok_or(ParseError::MissingValue)?;

    if total == 0 {
        return Err(ParseError::InvalidFormat);
    }

    let percent = 100.0 * (1.0 - (available as f32 / total as f32));
    Ok(percent.clamp(0.0, 100.0))
}

/// Compute CPU percent from two consecutive snapshots
/// Returns None if total_delta == 0 (caller keeps last valid value)
fn compute_cpu_percent(prev: CpuSnapshot, curr: CpuSnapshot) -> Option<f32> {
    let total_delta = curr.total.saturating_sub(prev.total);
    let idle_delta = curr.idle_total.saturating_sub(prev.idle_total);

    if total_delta == 0 {
        return None;
    }

    let percent = 100.0 * (1.0 - (idle_delta as f32 / total_delta as f32));
    Some(percent.clamp(0.0, 100.0))
}

/// Pure function: given current state, last CPU snapshot, and fresh /proc texts,
/// compute the next state and the next last_cpu snapshot.
/// No async, no locks, no side effects.
fn compute_next_state(
    current_state: ServerState,
    last_cpu: Option<CpuSnapshot>,
    stat_text: &str,
    meminfo_text: &str,
) -> (ServerState, Option<CpuSnapshot>) {
    // Try to parse both
    let cpu_snapshot = match parse_cpu(stat_text) {
        Ok(c) => c,
        Err(_) => return (ServerState::Failed, last_cpu),
    };

    let memory_percent = match parse_mem(meminfo_text) {
        Ok(p) => p,
        Err(_) => return (ServerState::Failed, last_cpu),
    };

    // Compute CPU percent from delta
    let cpu_percent = match last_cpu {
        Some(prev) => match compute_cpu_percent(prev, cpu_snapshot) {
            Some(p) => p,
            None => {
                // delta zero — state unchanged, keep last_cpu
                return (current_state, last_cpu);
            }
        },
        None => {
            // First reading — store snapshot, state unchanged (Waiting stays Waiting)
            return (current_state, Some(cpu_snapshot));
        }
    };

    // Good reading with delta — Ready
    let health = HealthResponse {
        cpu_percent,
        memory_percent,
    };
    (ServerState::Ready(health), Some(cpu_snapshot))
}

/// Background reader task state
pub struct ProcReader {
    state: Arc<RwLock<ServerState>>,
    last_cpu: Arc<RwLock<Option<CpuSnapshot>>>,
}

impl ProcReader {
    pub fn new() -> Self {
        Self {
            state: Arc::new(RwLock::new(ServerState::Waiting)),
            last_cpu: Arc::new(RwLock::new(None)),
        }
    }

    pub fn state(&self) -> Arc<RwLock<ServerState>> {
        self.state.clone()
    }

    /// Spawn the background task that reads /proc every 2 seconds
    pub fn spawn(self) {
        tokio::spawn(async move {
            let mut tick = interval(Duration::from_secs(2));
            loop {
                tick.tick().await;
                self.read_once().await;
            }
        });
    }

    async fn read_once(&self) {
        // Read both files
        let stat_result = tokio::fs::read_to_string("/proc/stat").await;
        let meminfo_result = tokio::fs::read_to_string("/proc/meminfo").await;

        let (stat_text, meminfo_text) = match (stat_result, meminfo_result) {
            (Ok(s), Ok(m)) => (s, m),
            _ => {
                eprintln!("Falha ao ler métricas do sistema");
                let mut state = self.state.write().await;
                *state = ServerState::Failed;
                return;
            }
        };

        // Snapshot current state and last_cpu under read locks
        let current_state = self.state.read().await.clone();
        let last_cpu = *self.last_cpu.read().await;

        // Pure computation
        let (new_state, new_last_cpu) =
            compute_next_state(current_state, last_cpu, &stat_text, &meminfo_text);

        // Single write
        *self.state.write().await = new_state;
        *self.last_cpu.write().await = new_last_cpu;
    }
}

impl Default for ProcReader {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // Invented /proc/stat format for testing
    const STAT_1: &str = "cpu 100 200 300 400 50 60 70 80 90 100\ncpu0 10 20 30 40 5 6 7 8 9 10\n";
    const STAT_2: &str = "cpu 110 220 330 440 55 66 77 88 99 110\ncpu0 11 22 33 44 5 6 7 8 9 10\n";
    const STAT_SAME: &str =
        "cpu 100 200 300 400 50 60 70 80 90 100\ncpu0 10 20 30 40 5 6 7 8 9 10\n";
    const STAT_INVALID: &str = "not a cpu line\n";

    // Invented /proc/meminfo format for testing
    const MEMINFO_NORMAL: &str = "MemTotal: 1000000 kB\nMemFree: 200000 kB\nMemAvailable: 400000 kB\nBuffers: 50000 kB\nCached: 100000 kB\n";
    const MEMINFO_ZERO_TOTAL: &str =
        "MemTotal: 0 kB\nMemFree: 0 kB\nMemAvailable: 0 kB\nBuffers: 0 kB\nCached: 0 kB\n";
    const MEMINFO_FALLBACK: &str =
        "MemTotal: 1000000 kB\nMemFree: 200000 kB\nBuffers: 50000 kB\nCached: 100000 kB\n";
    const MEMINFO_INVALID: &str = "not valid\n";

    #[test]
    fn test_parse_cpu_basic() {
        let snap = parse_cpu(STAT_1).expect("parse cpu");
        // user=100, nice=200, system=300, idle=400, iowait=50, irq=60, softirq=70, steal=80
        // total = 100+200+300+400+50+60+70+80 = 1260
        // idle_total = 400+50 = 450
        assert_eq!(snap.total, 1260);
        assert_eq!(snap.idle_total, 450);
    }

    #[test]
    fn test_parse_cpu_guest_not_double_counted() {
        // guest=90, guest_nice=100 are in positions 9 and 10 — must be ignored
        let snap = parse_cpu(STAT_1).expect("parse cpu");
        // If guest were added, total would be 1260+90+100=1450
        // Our parse returns 1260, confirming guest not added
        assert_eq!(snap.total, 1260);
    }

    #[test]
    fn test_compute_cpu_percent() {
        let prev = parse_cpu(STAT_1).unwrap();
        let curr = parse_cpu(STAT_2).unwrap();
        // STAT_1: total=1260, idle=450
        // STAT_2: total=1386, idle=495
        // delta_total=126, delta_idle=45
        // cpu = 100 * (1 - 45/126) = 100 * (81/126) = 64.2857...%
        let pct = compute_cpu_percent(prev, curr).expect("cpu percent");
        assert!((pct - 64.2857).abs() < 0.01);
    }

    #[test]
    fn test_compute_cpu_percent_delta_zero() {
        let prev = parse_cpu(STAT_1).unwrap();
        let curr = parse_cpu(STAT_SAME).unwrap();
        let pct = compute_cpu_percent(prev, curr);
        assert_eq!(pct, None);
    }

    #[test]
    fn test_parse_mem_normal() {
        let pct = parse_mem(MEMINFO_NORMAL).expect("parse mem");
        // MemTotal=1000000, MemAvailable=400000
        // 100 * (1 - 400000/1000000) = 60%
        assert!((pct - 60.0).abs() < 0.01);
    }

    #[test]
    fn test_parse_mem_fallback() {
        let pct = parse_mem(MEMINFO_FALLBACK).expect("parse mem fallback");
        // MemTotal=1000000, MemFree=200000, Buffers=50000, Cached=100000
        // available = 200000+50000+100000 = 350000
        // 100 * (1 - 350000/1000000) = 65%
        assert!((pct - 65.0).abs() < 0.01);
    }

    #[test]
    fn test_parse_mem_zero_total() {
        let result = parse_mem(MEMINFO_ZERO_TOTAL);
        assert!(result.is_err());
    }

    // --- compute_next_state tests ---

    #[test]
    fn test_first_reading_stays_waiting() {
        let (state, last_cpu) =
            compute_next_state(ServerState::Waiting, None, STAT_1, MEMINFO_NORMAL);
        assert!(matches!(state, ServerState::Waiting));
        assert!(last_cpu.is_some());
    }

    #[test]
    fn test_second_reading_becomes_ready() {
        let (_, last_cpu) = compute_next_state(ServerState::Waiting, None, STAT_1, MEMINFO_NORMAL);
        let (state, _) = compute_next_state(ServerState::Waiting, last_cpu, STAT_2, MEMINFO_NORMAL);
        assert!(matches!(state, ServerState::Ready(_)));
    }

    #[test]
    fn test_invalid_stat_becomes_failed() {
        let (state, _) =
            compute_next_state(ServerState::Waiting, None, STAT_INVALID, MEMINFO_NORMAL);
        assert!(matches!(state, ServerState::Failed));
    }

    #[test]
    fn test_invalid_meminfo_becomes_failed() {
        let (state, _) = compute_next_state(ServerState::Waiting, None, STAT_1, MEMINFO_INVALID);
        assert!(matches!(state, ServerState::Failed));
    }

    #[test]
    fn test_mem_total_zero_becomes_failed() {
        let (state, _) = compute_next_state(ServerState::Waiting, None, STAT_1, MEMINFO_ZERO_TOTAL);
        assert!(matches!(state, ServerState::Failed));
    }

    #[test]
    fn test_delta_zero_after_failed_stays_failed() {
        let (_, last_cpu) = compute_next_state(ServerState::Waiting, None, STAT_1, MEMINFO_NORMAL);
        let (state, _) =
            compute_next_state(ServerState::Failed, last_cpu, STAT_SAME, MEMINFO_NORMAL);
        assert!(matches!(state, ServerState::Failed));
    }

    #[test]
    fn test_good_reading_after_failed_becomes_ready() {
        let (_, last_cpu) = compute_next_state(ServerState::Waiting, None, STAT_1, MEMINFO_NORMAL);
        let (state, _) = compute_next_state(ServerState::Failed, last_cpu, STAT_2, MEMINFO_NORMAL);
        assert!(matches!(state, ServerState::Ready(_)));
    }
}
