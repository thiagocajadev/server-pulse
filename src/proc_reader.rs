use std::collections::VecDeque;
use std::sync::Arc;
use std::time::Duration;
use tokio::sync::RwLock;
use tokio::time::interval;

use crate::types::{HealthResponse, LoadPercent, ServerState};
use rustix::fs;

/// Seconds between two readings of /proc.
const TICK_SECONDS: u64 = 5;
/// Readings that make one minute.
const TICKS_PER_MINUTE: u32 = (60 / TICK_SECONDS) as u32;
/// Minutes kept for the last-hour map.
const MINUTES_KEPT: usize = 60;

#[derive(Debug, Clone, Copy, PartialEq)]
struct CpuSnapshot {
    total: u64,
    idle_total: u64,
    steal: u64,
}

#[derive(Debug, Clone, PartialEq)]
struct CpuReading {
    all: CpuSnapshot,
    cores: Vec<CpuSnapshot>,
}

#[derive(Debug, Clone, Copy, PartialEq)]
struct MemReading {
    used_percent: f32,
    cache_percent: f32,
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

/// Parse a single cpu line (aggregate "cpu " or per-core "cpuN") into CpuSnapshot
fn parse_cpu_line(line: &str) -> Result<CpuSnapshot, ParseError> {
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

    Ok(CpuSnapshot {
        total,
        idle_total,
        steal,
    })
}

/// Parse /proc/stat into aggregate (all) and per-core snapshots
/// Returns CpuReading with all from the "cpu " line and cores from "cpuN" lines in order
fn parse_cpu(stat_text: &str) -> Result<CpuReading, ParseError> {
    let mut all: Option<CpuSnapshot> = None;
    let mut cores = Vec::new();

    for line in stat_text.lines() {
        if line.starts_with("cpu ") {
            all = Some(parse_cpu_line(line)?);
        } else if line.starts_with("cpu")
            && line[3..].chars().next().is_some_and(|c| c.is_ascii_digit())
        {
            cores.push(parse_cpu_line(line)?);
        }
    }

    let all = all.ok_or(ParseError::InvalidFormat)?;

    Ok(CpuReading { all, cores })
}

/// Parse /proc/meminfo for MemTotal, MemAvailable (fallback: MemFree + Buffers + Cached),
/// and Buffers + Cached for cache percent.
/// Returns MemReading with used_percent and cache_percent (both 0.0 to 100.0).
fn parse_mem(meminfo_text: &str) -> Result<MemReading, ParseError> {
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

    let used_percent = 100.0 * (1.0 - (available as f32 / total as f32));
    let used_percent = used_percent.clamp(0.0, 100.0);

    let buffers_val = buffers.unwrap_or(0);
    let cached_val = cached.unwrap_or(0);
    let cache_percent = 100.0 * ((buffers_val + cached_val) as f32 / total as f32);
    let cache_percent = cache_percent.clamp(0.0, 100.0 - used_percent);

    Ok(MemReading {
        used_percent,
        cache_percent,
    })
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

/// Compute steal percent from two aggregate snapshots
/// Returns None if total_delta == 0
fn compute_steal_percent(prev: CpuSnapshot, curr: CpuSnapshot) -> Option<f32> {
    let total_delta = curr.total.saturating_sub(prev.total);
    let steal_delta = curr.steal.saturating_sub(prev.steal);

    if total_delta == 0 {
        return None;
    }

    let percent = 100.0 * (steal_delta as f32 / total_delta as f32);
    Some(percent.clamp(0.0, 100.0))
}

/// Compute per-core percent from two consecutive core snapshot slices
/// Returns empty vec if lengths differ
fn compute_cores_percent(prev: &[CpuSnapshot], curr: &[CpuSnapshot]) -> Vec<f32> {
    if prev.len() != curr.len() {
        return Vec::new();
    }
    prev.iter()
        .zip(curr.iter())
        .map(|(p, c)| compute_cpu_percent(*p, *c).unwrap_or(0.0))
        .collect()
}

/// Pure function: compute disk usage percent from statvfs fields
/// usado = blocks - bfree (saturating_sub)
/// Returns 100 * usado / (usado + bavail), clamped 0 to 100
/// Returns None when usado + bavail == 0
fn compute_disk_percent(blocks: u64, bfree: u64, bavail: u64) -> Option<f32> {
    let used = blocks.saturating_sub(bfree);
    let total = used.saturating_add(bavail);
    if total == 0 {
        return None;
    }
    let percent = 100.0 * (used as f32 / total as f32);
    Some(percent.clamp(0.0, 100.0))
}

/// Read disk usage percent for root filesystem
fn read_disk_percent() -> Option<f32> {
    let stat = fs::statvfs("/").ok()?;
    compute_disk_percent(stat.f_blocks, stat.f_bfree, stat.f_bavail)
}

/// CPU averages per minute for the last hour, oldest first.
#[derive(Debug, Default)]
struct MinuteHistory {
    sum: f32,
    count: u32,
    minutes: VecDeque<f32>,
}

impl MinuteHistory {
    fn push(&mut self, cpu_percent: f32) {
        self.sum += cpu_percent;
        self.count += 1;
        if self.count == TICKS_PER_MINUTE {
            let avg = self.sum / self.count as f32;
            self.minutes.push_back(avg);
            if self.minutes.len() > MINUTES_KEPT {
                self.minutes.pop_front();
            }
            self.sum = 0.0;
            self.count = 0;
        }
    }

    fn minutes(&self) -> Vec<f32> {
        self.minutes.iter().copied().collect()
    }
}

/// Pure function: compute the next state and attach minute history.
fn with_history(state: ServerState, history: &mut MinuteHistory) -> ServerState {
    if let ServerState::Ready(mut health) = state {
        history.push(health.cpu_percent);
        health.cpu_minutes = history.minutes();
        ServerState::Ready(health)
    } else {
        state
    }
}

/// Parse /proc/loadavg for the 1, 5, 15 minute load averages.
/// Returns LoadPercent with each value as percentage of cores (0.0 to 100.0).
/// Formula: 100 * load / cores, clamped to 100.0 max.
/// Uses cores.max(1) to avoid division by zero.
fn parse_load(loadavg_text: &str, cores: usize) -> Result<LoadPercent, ParseError> {
    let parts: Vec<&str> = loadavg_text.split_whitespace().collect();
    if parts.len() < 3 {
        return Err(ParseError::InvalidFormat);
    }

    let cores = cores.max(1) as f32;

    let m1: f32 = parts[0].parse().map_err(|_| ParseError::InvalidFormat)?;
    let m5: f32 = parts[1].parse().map_err(|_| ParseError::InvalidFormat)?;
    let m15: f32 = parts[2].parse().map_err(|_| ParseError::InvalidFormat)?;

    let to_percent = |load: f32| (100.0 * load / cores).clamp(0.0, 100.0);

    Ok(LoadPercent {
        m1: to_percent(m1),
        m5: to_percent(m5),
        m15: to_percent(m15),
    })
}

/// Parse /proc/uptime for the uptime in seconds.
/// Returns whole days (seconds / 86400) floored to u32.
fn parse_uptime_days(uptime_text: &str) -> Result<u32, ParseError> {
    let parts: Vec<&str> = uptime_text.split_whitespace().collect();
    if parts.is_empty() {
        return Err(ParseError::InvalidFormat);
    }

    let seconds: f64 = parts[0].parse().map_err(|_| ParseError::InvalidFormat)?;
    if seconds < 0.0 {
        return Err(ParseError::InvalidFormat);
    }

    let days = (seconds / 86400.0).floor() as u32;
    Ok(days)
}

/// Everything read from the system in one tick.
struct ProcTexts<'a> {
    stat: &'a str,
    meminfo: &'a str,
    loadavg: &'a str,
    uptime: &'a str,
    disk_percent: Option<f32>,
}

/// Pure function: given current state, last CPU reading, and fresh /proc texts,
/// compute the next state and the next last_cpu reading.
/// No async, no locks, no side effects.
fn compute_next_state(
    current_state: ServerState,
    last_cpu: Option<CpuReading>,
    texts: &ProcTexts,
) -> (ServerState, Option<CpuReading>) {
    // Try to parse both
    let cpu_reading = match parse_cpu(texts.stat) {
        Ok(c) => c,
        Err(_) => return (ServerState::Failed, last_cpu),
    };

    let mem_reading = match parse_mem(texts.meminfo) {
        Ok(p) => p,
        Err(_) => return (ServerState::Failed, last_cpu),
    };

    // Disk percent: if None, treat as read failure (like other reads)
    let disk_percent = match texts.disk_percent {
        Some(p) => p,
        None => return (ServerState::Failed, last_cpu),
    };

    // Parse load average
    let load_percent = match parse_load(texts.loadavg, cpu_reading.cores.len()) {
        Ok(l) => l,
        Err(_) => return (ServerState::Failed, last_cpu),
    };

    // Parse uptime days
    let uptime_days = match parse_uptime_days(texts.uptime) {
        Ok(d) => d,
        Err(_) => return (ServerState::Failed, last_cpu),
    };

    // Compute CPU percent from delta
    let cpu_percent = match last_cpu {
        Some(ref prev) => match compute_cpu_percent(prev.all, cpu_reading.all) {
            Some(p) => p,
            None => {
                // delta zero — state unchanged, keep last_cpu
                return (current_state, last_cpu);
            }
        },
        None => {
            // First reading — store snapshot, state unchanged (Waiting stays Waiting)
            return (current_state, Some(cpu_reading));
        }
    };

    // Compute new fields from deltas
    let cpu_cores_percent = match &last_cpu {
        Some(prev) => compute_cores_percent(&prev.cores, &cpu_reading.cores),
        None => Vec::new(),
    };
    let cpu_steal_percent = match &last_cpu {
        Some(prev) => compute_steal_percent(prev.all, cpu_reading.all).unwrap_or(0.0),
        None => 0.0,
    };

    // Good reading with delta — Ready
    let health = HealthResponse {
        cpu_percent,
        memory_percent: mem_reading.used_percent,
        memory_cache_percent: mem_reading.cache_percent,
        cpu_cores_percent,
        cpu_steal_percent,
        disk_percent,
        load_percent,
        uptime_days,
        cpu_minutes: Vec::new(),
    };
    (ServerState::Ready(health), Some(cpu_reading))
}

/// Background reader task state
pub struct ProcReader {
    state: Arc<RwLock<ServerState>>,
    last_cpu: Arc<RwLock<Option<CpuReading>>>,
    history: MinuteHistory,
}

impl ProcReader {
    pub fn new() -> Self {
        Self {
            state: Arc::new(RwLock::new(ServerState::Waiting)),
            last_cpu: Arc::new(RwLock::new(None)),
            history: MinuteHistory::default(),
        }
    }

    pub fn state(&self) -> Arc<RwLock<ServerState>> {
        self.state.clone()
    }

    /// Spawn the background task that reads /proc every 5 seconds
    pub fn spawn(mut self) {
        tokio::spawn(async move {
            let mut tick = interval(Duration::from_secs(TICK_SECONDS));
            loop {
                tick.tick().await;
                self.read_once().await;
            }
        });
    }

    async fn read_once(&mut self) {
        // Read all four files
        let stat_result = tokio::fs::read_to_string("/proc/stat").await;
        let meminfo_result = tokio::fs::read_to_string("/proc/meminfo").await;
        let loadavg_result = tokio::fs::read_to_string("/proc/loadavg").await;
        let uptime_result = tokio::fs::read_to_string("/proc/uptime").await;

        let (Ok(stat_text), Ok(meminfo_text), Ok(loadavg_text), Ok(uptime_text)) =
            (stat_result, meminfo_result, loadavg_result, uptime_result)
        else {
            eprintln!("Falha ao ler métricas do sistema");
            let mut state = self.state.write().await;
            *state = ServerState::Failed;
            return;
        };

        // Read disk percent
        let disk_percent = read_disk_percent();

        // Snapshot current state and last_cpu under read locks
        let current_state = self.state.read().await.clone();
        let last_cpu = self.last_cpu.read().await.clone();

        // Build texts and do pure computation
        let texts = ProcTexts {
            stat: &stat_text,
            meminfo: &meminfo_text,
            loadavg: &loadavg_text,
            uptime: &uptime_text,
            disk_percent,
        };
        let (new_state, new_last_cpu) = compute_next_state(current_state, last_cpu, &texts);
        let new_state = with_history(new_state, &mut self.history);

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

    // Two-core test data
    const STAT_2CORES_A: &str = "cpu 200 0 100 600 100 0 0 0 0 0\ncpu0 100 0 50 300 50 0 0 0 0 0\ncpu1 100 0 50 300 50 0 0 0 0 0\n";
    const STAT_2CORES_B: &str = "cpu 300 0 150 700 100 0 0 50 0 0\ncpu0 180 0 70 300 50 0 0 0 0 0\ncpu1 120 0 80 400 50 0 0 50 0 0\n";
    const STAT_2CORES_C: &str = "cpu 200 0 100 600 100 0 0 0 0 0\ncpu0 100 0 50 300 50 0 0 0 0 0\n";

    // Invented /proc/meminfo format for testing
    const MEMINFO_NORMAL: &str = "MemTotal: 1000000 kB\nMemFree: 200000 kB\nMemAvailable: 400000 kB\nBuffers: 50000 kB\nCached: 100000 kB\n";
    const MEMINFO_ZERO_TOTAL: &str =
        "MemTotal: 0 kB\nMemFree: 0 kB\nMemAvailable: 0 kB\nBuffers: 0 kB\nCached: 0 kB\n";
    const MEMINFO_FALLBACK: &str =
        "MemTotal: 1000000 kB\nMemFree: 200000 kB\nBuffers: 50000 kB\nCached: 100000 kB\n";
    const MEMINFO_INVALID: &str = "not valid\n";

    // Invented /proc/loadavg and /proc/uptime for testing
    const LOADAVG_NORMAL: &str = "0.50 1.00 3.00 2/345 12345\n";
    const UPTIME_NORMAL: &str = "169013.15 315326.58\n";

    #[test]
    fn test_parse_cpu_basic() {
        let reading = parse_cpu(STAT_1).expect("parse cpu");
        // user=100, nice=200, system=300, idle=400, iowait=50, irq=60, softirq=70, steal=80
        // total = 100+200+300+400+50+60+70+80 = 1260
        // idle_total = 400+50 = 450
        assert_eq!(reading.all.total, 1260);
        assert_eq!(reading.all.idle_total, 450);
    }

    #[test]
    fn test_parse_cpu_guest_not_double_counted() {
        // guest=90, guest_nice=100 are in positions 9 and 10 — must be ignored
        let reading = parse_cpu(STAT_1).expect("parse cpu");
        // If guest were added, total would be 1260+90+100=1450
        // Our parse returns 1260, confirming guest not added
        assert_eq!(reading.all.total, 1260);
    }

    #[test]
    fn test_parse_cpu_cores() {
        let reading = parse_cpu(STAT_2CORES_A).expect("parse cpu 2 cores");
        // A has 2 cores, cores[1].total is 500 (100+0+50+300+50+0+0+0)
        assert_eq!(reading.cores.len(), 2);
        assert_eq!(reading.cores[1].total, 500);
    }

    #[test]
    fn test_compute_cpu_percent() {
        let prev = parse_cpu(STAT_1).unwrap().all;
        let curr = parse_cpu(STAT_2).unwrap().all;
        // STAT_1: total=1260, idle=450
        // STAT_2: total=1386, idle=495
        // delta_total=126, delta_idle=45
        // cpu = 100 * (1 - 45/126) = 100 * (81/126) = 64.2857...%
        let pct = compute_cpu_percent(prev, curr).expect("cpu percent");
        assert!((pct - 64.2857).abs() < 0.01);
    }

    #[test]
    fn test_compute_cpu_percent_delta_zero() {
        let prev = parse_cpu(STAT_1).unwrap().all;
        let curr = parse_cpu(STAT_SAME).unwrap().all;
        let pct = compute_cpu_percent(prev, curr);
        assert_eq!(pct, None);
    }

    #[test]
    fn test_cores_percent() {
        let prev = parse_cpu(STAT_2CORES_A).unwrap();
        let curr = parse_cpu(STAT_2CORES_B).unwrap();
        // From A to B, cores give 100.0 and 50.0
        let cores_pct = compute_cores_percent(&prev.cores, &curr.cores);
        assert_eq!(cores_pct.len(), 2);
        assert!((cores_pct[0] - 100.0).abs() < 0.01);
        assert!((cores_pct[1] - 50.0).abs() < 0.01);
    }

    #[test]
    fn test_steal_percent() {
        let prev = parse_cpu(STAT_2CORES_A).unwrap().all;
        let curr = parse_cpu(STAT_2CORES_B).unwrap().all;
        // From A to B, steal gives 16.67 (50 of 300)
        let steal_pct = compute_steal_percent(prev, curr).expect("steal percent");
        assert!((steal_pct - 16.67).abs() < 0.01);
    }

    #[test]
    fn test_cores_count_change_gives_empty() {
        let prev = parse_cpu(STAT_2CORES_A).unwrap();
        let curr = parse_cpu(STAT_2CORES_C).unwrap();
        // From A (2 cores) to C (1 core), list comes out empty
        let cores_pct = compute_cores_percent(&prev.cores, &curr.cores);
        assert!(cores_pct.is_empty());
    }

    #[test]
    fn test_parse_mem_normal() {
        let reading = parse_mem(MEMINFO_NORMAL).expect("parse mem");
        // MemTotal=1000000, MemAvailable=400000
        // 100 * (1 - 400000/1000000) = 60%
        assert!((reading.used_percent - 60.0).abs() < 0.01);
    }

    #[test]
    fn test_parse_mem_fallback() {
        let reading = parse_mem(MEMINFO_FALLBACK).expect("parse mem fallback");
        // MemTotal=1000000, MemFree=200000, Buffers=50000, Cached=100000
        // available = 200000+50000+100000 = 350000
        // 100 * (1 - 350000/1000000) = 65%
        assert!((reading.used_percent - 65.0).abs() < 0.01);
    }

    #[test]
    fn test_parse_mem_zero_total() {
        let result = parse_mem(MEMINFO_ZERO_TOTAL);
        assert!(result.is_err());
    }

    #[test]
    fn test_parse_mem_cache() {
        let reading = parse_mem(MEMINFO_NORMAL).expect("parse mem");
        // Buffers=50000, Cached=100000, MemTotal=1000000
        // cache = 100 * (50000+100000)/1000000 = 15%
        assert!((reading.cache_percent - 15.0).abs() < 0.01);
    }

    const MEMINFO_BIG_CACHE: &str = "MemTotal: 1000000 kB\nMemFree: 50000 kB\nMemAvailable: 100000 kB\nBuffers: 0 kB\nCached: 300000 kB\n";

    #[test]
    fn test_mem_cache_capped() {
        let reading = parse_mem(MEMINFO_BIG_CACHE).expect("parse mem big cache");
        // MemTotal=1000000, MemAvailable=100000
        // used = 100 * (1 - 100000/1000000) = 90%
        // Buffers=0, Cached=300000, raw cache = 30%
        // capped to 100 - 90 = 10%
        assert!((reading.used_percent - 90.0).abs() < 0.01);
        assert!((reading.cache_percent - 10.0).abs() < 0.01);
    }

    // --- compute_next_state tests ---

    fn texts<'a>(stat: &'a str, meminfo: &'a str) -> ProcTexts<'a> {
        ProcTexts {
            stat,
            meminfo,
            loadavg: LOADAVG_NORMAL,
            uptime: UPTIME_NORMAL,
            disk_percent: Some(46.0),
        }
    }

    #[test]
    fn test_first_reading_stays_waiting() {
        let (state, last_cpu) =
            compute_next_state(ServerState::Waiting, None, &texts(STAT_1, MEMINFO_NORMAL));
        assert!(matches!(state, ServerState::Waiting));
        assert!(last_cpu.is_some());
    }

    #[test]
    fn test_second_reading_becomes_ready() {
        let (_, last_cpu) =
            compute_next_state(ServerState::Waiting, None, &texts(STAT_1, MEMINFO_NORMAL));
        let (state, _) = compute_next_state(
            ServerState::Waiting,
            last_cpu,
            &texts(STAT_2, MEMINFO_NORMAL),
        );
        assert!(matches!(state, ServerState::Ready(_)));
    }

    #[test]
    fn test_invalid_stat_becomes_failed() {
        let (state, _) = compute_next_state(
            ServerState::Waiting,
            None,
            &texts(STAT_INVALID, MEMINFO_NORMAL),
        );
        assert!(matches!(state, ServerState::Failed));
    }

    #[test]
    fn test_invalid_meminfo_becomes_failed() {
        let (state, _) =
            compute_next_state(ServerState::Waiting, None, &texts(STAT_1, MEMINFO_INVALID));
        assert!(matches!(state, ServerState::Failed));
    }

    #[test]
    fn test_mem_total_zero_becomes_failed() {
        let (state, _) = compute_next_state(
            ServerState::Waiting,
            None,
            &texts(STAT_1, MEMINFO_ZERO_TOTAL),
        );
        assert!(matches!(state, ServerState::Failed));
    }

    #[test]
    fn test_delta_zero_after_failed_stays_failed() {
        let (_, last_cpu) =
            compute_next_state(ServerState::Waiting, None, &texts(STAT_1, MEMINFO_NORMAL));
        let (state, _) = compute_next_state(
            ServerState::Failed,
            last_cpu,
            &texts(STAT_SAME, MEMINFO_NORMAL),
        );
        assert!(matches!(state, ServerState::Failed));
    }

    #[test]
    fn test_good_reading_after_failed_becomes_ready() {
        let (_, last_cpu) =
            compute_next_state(ServerState::Waiting, None, &texts(STAT_1, MEMINFO_NORMAL));
        let (state, _) = compute_next_state(
            ServerState::Failed,
            last_cpu,
            &texts(STAT_2, MEMINFO_NORMAL),
        );
        assert!(matches!(state, ServerState::Ready(_)));
    }

    #[test]
    fn test_ready_has_cores_and_steal() {
        let (_, last_cpu) = compute_next_state(
            ServerState::Waiting,
            None,
            &texts(STAT_2CORES_A, MEMINFO_NORMAL),
        );
        let (state, _) = compute_next_state(
            ServerState::Waiting,
            last_cpu,
            &texts(STAT_2CORES_B, MEMINFO_NORMAL),
        );
        match state {
            ServerState::Ready(health) => {
                assert_eq!(health.cpu_cores_percent.len(), 2);
                assert!((health.cpu_steal_percent - 16.67).abs() < 0.01);
                assert!((health.memory_cache_percent - 15.0).abs() < 0.01);
                assert!((health.disk_percent - 46.0).abs() < 0.01);
                assert!((health.load_percent.m1 - 25.0).abs() < 0.01);
                assert_eq!(health.uptime_days, 1);
            }
            _ => panic!("expected Ready"),
        }
    }

    // --- Disk tests ---

    #[test]
    fn test_disk_percent() {
        // blocks=1000, bfree=400, bavail=300
        // used = 1000 - 400 = 600
        // total = 600 + 300 = 900
        // percent = 100 * 600/900 = 66.67%
        let pct = compute_disk_percent(1000, 400, 300).expect("disk percent");
        assert!((pct - 66.67).abs() < 0.01);
    }

    #[test]
    fn test_disk_percent_empty() {
        // blocks=0, bfree=0, bavail=0 => used + bavail = 0 => None
        let pct = compute_disk_percent(0, 0, 0);
        assert_eq!(pct, None);
    }

    #[test]
    fn test_disk_missing_becomes_failed() {
        // None disk_percent should become Failed
        let (state, _) = compute_next_state(
            ServerState::Waiting,
            None,
            &ProcTexts {
                disk_percent: None,
                ..texts(STAT_1, MEMINFO_NORMAL)
            },
        );
        assert!(matches!(state, ServerState::Failed));
    }

    #[test]
    fn test_read_disk_real() {
        // Real disk read should return Some value between 0 and 100
        let pct = read_disk_percent();
        assert!(pct.is_some());
        let val = pct.unwrap();
        assert!((0.0..=100.0).contains(&val));
    }

    // --- Load and uptime tests ---

    #[test]
    fn test_parse_load() {
        let result = parse_load(LOADAVG_NORMAL, 2).expect("parse load");
        // 0.50 load on 2 cores = 25%
        assert!((result.m1 - 25.0).abs() < 0.01);
        // 1.00 load on 2 cores = 50%
        assert!((result.m5 - 50.0).abs() < 0.01);
        // 3.00 load on 2 cores = 150% clamped to 100%
        assert!((result.m15 - 100.0).abs() < 0.01);
    }

    #[test]
    fn test_parse_load_invalid() {
        let result = parse_load("abc", 2);
        assert!(result.is_err());
    }

    #[test]
    fn test_parse_uptime_days() {
        // 169013.15 seconds = 1.956 days -> floor = 1
        assert_eq!(parse_uptime_days(UPTIME_NORMAL).expect("parse uptime"), 1);
        // 86399.99 seconds = 0.999 days -> floor = 0
        assert_eq!(parse_uptime_days("86399.99 0").expect("parse uptime"), 0);
    }

    #[test]
    fn test_parse_uptime_invalid() {
        let result = parse_uptime_days("abc");
        assert!(result.is_err());
    }

    // --- Minute history tests ---

    #[test]
    fn test_history_averages_a_minute() {
        let mut history = MinuteHistory::default();
        for _ in 0..(TICKS_PER_MINUTE / 2) {
            history.push(10.0);
        }
        for _ in 0..(TICKS_PER_MINUTE / 2) {
            history.push(20.0);
        }
        assert_eq!(history.minutes(), vec![15.0]);
    }

    #[test]
    fn test_history_partial_minute_not_shown() {
        let mut history = MinuteHistory::default();
        for _ in 0..(TICKS_PER_MINUTE - 1) {
            history.push(10.0);
        }
        assert!(history.minutes().is_empty());
    }

    #[test]
    fn test_history_keeps_60_minutes() {
        let mut history = MinuteHistory::default();
        for m in 1..=61 {
            for _ in 0..TICKS_PER_MINUTE {
                history.push(m as f32);
            }
        }
        let minutes = history.minutes();
        assert_eq!(minutes.len(), 60);
        assert!((minutes[0] - 2.0).abs() < 0.01);
        assert!((minutes[59] - 61.0).abs() < 0.01);
    }

    #[test]
    fn test_with_history_only_counts_ready() {
        let mut history = MinuteHistory::default();

        // Failed state should pass through unchanged
        let state = with_history(ServerState::Failed, &mut history);
        assert!(matches!(state, ServerState::Failed));

        // 12 Ready readings with cpu_percent 30.0
        for i in 0..12 {
            let health = HealthResponse {
                cpu_percent: 30.0,
                ..Default::default()
            };
            let state = with_history(ServerState::Ready(health), &mut history);
            if let ServerState::Ready(h) = state {
                // Only the 12th (index 11) completes a full minute
                if i == 11 {
                    assert_eq!(h.cpu_minutes, vec![30.0]);
                } else {
                    assert!(h.cpu_minutes.is_empty());
                }
            } else {
                panic!("expected Ready");
            }
        }
    }
}
