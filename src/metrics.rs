//! Sampled process metrics for the HUD: CPU %, working-set RAM and GPU %.
//!
//! `read` never blocks. A background thread samples every 500 ms and
//! publishes values through atomics; metrics that cannot be sampled are
//! reported as `n/a`.

use std::ffi::c_void;
use std::sync::Once;
use std::sync::atomic::{AtomicU32, Ordering};
use std::thread;
use std::time::{Duration, Instant};

const SAMPLE_INTERVAL: Duration = Duration::from_millis(500);
const UNAVAILABLE: u32 = 0x7fc0_0000; // quiet NaN marks a missing sample

type Handle = *mut c_void;
type Dword = u32;
type Bool = i32;
type DwordPtr = usize;
type PcWstr = *const u16;
type PdhHQuery = *mut c_void;
type PdhHCounter = *mut c_void;

const ALL_PROCESSOR_GROUPS: u16 = 0xFFFF;
const PDH_FMT_DOUBLE: Dword = 0x0000_0200;
const PDH_FMT_NOCAP100: Dword = 0x0000_8000;
const PDH_MORE_DATA: Dword = 0x8000_07D2;
const PDH_CSTATUS_NO_INSTANCE: Dword = 0x8000_07D1;
const PDH_CSTATUS_VALID_DATA: Dword = 0x0000_0000;
const PDH_CSTATUS_NEW_DATA: Dword = 0x0000_0001;

static CPU: AtomicU32 = AtomicU32::new(UNAVAILABLE);
static RAM: AtomicU32 = AtomicU32::new(UNAVAILABLE);
static GPU: AtomicU32 = AtomicU32::new(UNAVAILABLE);
static START: Once = Once::new();

#[link(name = "kernel32")]
unsafe extern "system" {
    fn GetCurrentProcess() -> Handle;
    fn GetProcessTimes(
        process: Handle,
        creation_time: *mut u64,
        exit_time: *mut u64,
        kernel_time: *mut u64,
        user_time: *mut u64,
    ) -> Bool;
    fn K32GetProcessMemoryInfo(
        process: Handle,
        counters: *mut ProcessMemoryCounters,
        cb: Dword,
    ) -> Bool;
    fn GetActiveProcessorCount(group_number: u16) -> Dword;
}

#[link(name = "pdh")]
unsafe extern "system" {
    fn PdhOpenQueryW(data_source: PcWstr, user_data: DwordPtr, query: *mut PdhHQuery) -> Dword;
    fn PdhAddEnglishCounterW(
        query: PdhHQuery,
        path: PcWstr,
        user_data: DwordPtr,
        counter: *mut PdhHCounter,
    ) -> Dword;
    fn PdhCollectQueryData(query: PdhHQuery) -> Dword;
    fn PdhCloseQuery(query: PdhHQuery) -> Dword;
    fn PdhGetFormattedCounterArrayW(
        counter: PdhHCounter,
        format: Dword,
        buffer_size: *mut Dword,
        item_count: *mut Dword,
        item_buffer: *mut PdhFmtCounterValueItem,
    ) -> Dword;
}

#[repr(C)]
#[allow(dead_code)]
struct ProcessMemoryCounters {
    cb: Dword,
    page_fault_count: Dword,
    peak_working_set_size: usize,
    working_set_size: usize,
    quota_peak_paged_pool_usage: usize,
    quota_paged_pool_usage: usize,
    quota_peak_non_paged_pool_usage: usize,
    quota_non_paged_pool_usage: usize,
    pagefile_usage: usize,
    peak_pagefile_usage: usize,
}

/// `PDH_FMT_COUNTERVALUE` as laid out on 64-bit Windows: status plus an
/// 8-byte union whose `doubleValue` arm we read.
#[repr(C)]
struct PdhFmtCounterValue {
    status: Dword,
    double_value: f64,
}

#[repr(C)]
struct PdhFmtCounterValueItem {
    name: *mut u16,
    value: PdhFmtCounterValue,
}

/// Latest sampled metrics as one labeled line, for example
/// `CPU: 12.3% | RAM: 256.4 MiB | GPU: 4.1%`. Anything not yet sampled,
/// or not available on this machine, reads `n/a`. Never blocks.
pub fn read() -> String {
    START.call_once(|| {
        let _ = thread::Builder::new()
            .name("nesos-metrics".to_owned())
            .spawn(sampler);
    });
    format!(
        "CPU: {} | RAM: {} | GPU: {}",
        format_percent(load(&CPU)),
        format_mib(load(&RAM)),
        format_percent(load(&GPU)),
    )
}

fn load(slot: &AtomicU32) -> f32 {
    f32::from_bits(slot.load(Ordering::Relaxed))
}

fn store(slot: &AtomicU32, value: Option<f32>) {
    let bits = match value {
        Some(v) if v.is_finite() => v.max(0.0).to_bits(),
        _ => UNAVAILABLE,
    };
    slot.store(bits, Ordering::Relaxed);
}

fn format_percent(value: f32) -> String {
    if value.is_finite() {
        format!("{value:.1}%")
    } else {
        "n/a".to_owned()
    }
}

fn format_mib(value: f32) -> String {
    if value.is_finite() {
        format!("{value:.1} MiB")
    } else {
        "n/a".to_owned()
    }
}

fn sampler() {
    let mut cpu = CpuSampler::new();
    let mut gpu = GpuSampler::new();
    let mut gpu_failures: u32 = 0;

    loop {
        thread::sleep(SAMPLE_INTERVAL);

        let cpu_value = match cpu.as_mut() {
            Some(s) => s.sample(),
            None => {
                cpu = CpuSampler::new();
                None
            }
        };
        store(&CPU, cpu_value);
        store(&RAM, working_set_mib());

        let mut gpu_value = None;
        if let Some(s) = gpu.as_mut() {
            gpu_value = s.sample();
            if gpu_value.is_some() {
                gpu_failures = 0;
            } else {
                gpu_failures += 1;
                if gpu_failures >= 5 {
                    gpu = None;
                    gpu_failures = 0;
                }
            }
        }
        if gpu.is_none() {
            gpu = GpuSampler::new();
        }
        store(&GPU, gpu_value);
    }
}

/// Process CPU time as a share of total machine capacity: 100% means every
/// logical processor is busy. Normalizing by the logical processor count
/// keeps the number comparable across core counts.
struct CpuSampler {
    last_process_100ns: u64,
    last_wall: Instant,
    logical_cpus: f64,
}

impl CpuSampler {
    fn new() -> Option<Self> {
        let last_process_100ns = process_time_100ns()?;
        let count = unsafe { GetActiveProcessorCount(ALL_PROCESSOR_GROUPS) };
        Some(Self {
            last_process_100ns,
            last_wall: Instant::now(),
            logical_cpus: if count == 0 { 1.0 } else { f64::from(count) },
        })
    }

    fn sample(&mut self) -> Option<f32> {
        let now_process = process_time_100ns()?;
        let now_wall = Instant::now();
        let elapsed = now_wall.duration_since(self.last_wall).as_secs_f64();
        let delta_proc = now_process.saturating_sub(self.last_process_100ns) as f64;
        self.last_process_100ns = now_process;
        self.last_wall = now_wall;
        if elapsed <= 0.0 {
            return None;
        }
        let percent = delta_proc / (elapsed * 10_000_000.0) / self.logical_cpus * 100.0;
        Some(percent.clamp(0.0, 100.0) as f32)
    }
}

fn process_time_100ns() -> Option<u64> {
    let mut creation = 0u64;
    let mut exit = 0u64;
    let mut kernel = 0u64;
    let mut user = 0u64;
    let ok = unsafe {
        GetProcessTimes(
            GetCurrentProcess(),
            &mut creation,
            &mut exit,
            &mut kernel,
            &mut user,
        )
    };
    if ok == 0 {
        return None;
    }
    Some(kernel.wrapping_add(user))
}

fn working_set_mib() -> Option<f32> {
    let mut counters: ProcessMemoryCounters = unsafe { std::mem::zeroed() };
    counters.cb = std::mem::size_of::<ProcessMemoryCounters>() as Dword;
    let ok = unsafe { K32GetProcessMemoryInfo(GetCurrentProcess(), &mut counters, counters.cb) };
    if ok == 0 {
        return None;
    }
    Some((counters.working_set_size as f64 / (1024.0 * 1024.0)) as f32)
}

/// Sums `\GPU Engine(*)\Utilization Percentage` over the engine instances
/// belonging to this process. The wildcard instance names look like
/// `pid_1234_luid_0x..._phys_0_eng_0_engtype_3D`.
struct GpuSampler {
    query: PdhHQuery,
    counter: PdhHCounter,
    pid_prefix: Vec<u16>,
    buffer: Vec<u64>,
}

impl GpuSampler {
    fn new() -> Option<Self> {
        let path = to_wide(r"\GPU Engine(*)\Utilization Percentage");
        let mut query: PdhHQuery = std::ptr::null_mut();
        if unsafe { PdhOpenQueryW(std::ptr::null(), 0, &mut query) } != 0 || query.is_null() {
            return None;
        }
        let mut counter: PdhHCounter = std::ptr::null_mut();
        let status = unsafe { PdhAddEnglishCounterW(query, path.as_ptr(), 0, &mut counter) };
        if status != 0 || counter.is_null() || unsafe { PdhCollectQueryData(query) } != 0 {
            unsafe { PdhCloseQuery(query) };
            return None;
        }
        Some(Self {
            query,
            counter,
            pid_prefix: format!("pid_{}_", std::process::id())
                .encode_utf16()
                .collect(),
            buffer: Vec::new(),
        })
    }

    fn sample(&mut self) -> Option<f32> {
        if unsafe { PdhCollectQueryData(self.query) } != 0 {
            return None;
        }
        let (bytes, count) = self.read_array()?;
        let items = self.buffer.as_ptr() as *const PdhFmtCounterValueItem;
        let item_size = std::mem::size_of::<PdhFmtCounterValueItem>();
        let mut total = 0.0f64;
        let mut found = false;

        for i in 0..count as usize {
            if (i + 1) * item_size > bytes {
                break;
            }
            let item = unsafe { &*items.add(i) };
            if item.name.is_null() || !name_matches(item.name, &self.pid_prefix) {
                continue;
            }
            let status = item.value.status;
            if status != PDH_CSTATUS_VALID_DATA && status != PDH_CSTATUS_NEW_DATA {
                continue;
            }
            let value = item.value.double_value;
            if value.is_finite() {
                total += value;
                found = true;
            }
        }

        let percent = if found { total.clamp(0.0, 100.0) } else { 0.0 };
        Some(percent as f32)
    }

    /// Fetches the formatted counter array into `self.buffer`, growing it
    /// when PDH reports that more room is needed. Returns (bytes, item count).
    fn read_array(&mut self) -> Option<(usize, u32)> {
        const FORMAT: Dword = PDH_FMT_DOUBLE | PDH_FMT_NOCAP100;

        let mut size: Dword = 0;
        let mut count: Dword = 0;
        let mut status = unsafe {
            PdhGetFormattedCounterArrayW(
                self.counter,
                FORMAT,
                &mut size,
                &mut count,
                std::ptr::null_mut(),
            )
        };
        if status == PDH_CSTATUS_NO_INSTANCE {
            return Some((0, 0));
        }
        if status == 0 && (count == 0 || size == 0) {
            return Some((0, 0));
        }
        if (status != PDH_MORE_DATA && status != 0) || size == 0 {
            return None;
        }

        for _ in 0..4 {
            let words = (size as usize).div_ceil(8).max(1);
            if self.buffer.len() < words {
                self.buffer.resize(words, 0);
            }
            let capacity = (self.buffer.len() * 8).min(Dword::MAX as usize) as Dword;
            let mut used = capacity;
            let mut items = 0u32;
            status = unsafe {
                PdhGetFormattedCounterArrayW(
                    self.counter,
                    FORMAT,
                    &mut used,
                    &mut items,
                    self.buffer.as_mut_ptr() as *mut PdhFmtCounterValueItem,
                )
            };
            if status == 0 {
                let bytes = (used as usize).min(capacity as usize);
                return Some((bytes, items));
            }
            if status == PDH_CSTATUS_NO_INSTANCE {
                return Some((0, 0));
            }
            if status != PDH_MORE_DATA || used == 0 {
                return None;
            }
            size = used;
        }
        None
    }
}

fn to_wide(text: &str) -> Vec<u16> {
    text.encode_utf16().chain(std::iter::once(0)).collect()
}

/// True when the NUL-terminated UTF-16 `name` starts with `prefix`.
/// `prefix` never contains NUL, so a short name mismatches at its terminator.
fn name_matches(name: *const u16, prefix: &[u16]) -> bool {
    prefix
        .iter()
        .enumerate()
        .all(|(i, &want)| unsafe { *name.add(i) } == want)
}
