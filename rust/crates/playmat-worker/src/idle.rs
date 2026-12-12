//! When a contributor's machine counts as idle (docs/swarm/Design.md, "Worker platforms"), plus optional wall-clock
//! day/night power scheduling (`MANA_FULL_POWER_HOURS="1-9"`, `MANA_DAY_JOBS=2`, `MANA_NIGHT_JOBS=12`).
//!
//! - macOS: no keyboard or mouse input for 10 minutes (1 minute while playing) and low load.
//! - Windows: AC power, native Win32 `GetLastInputInfo` keyboard/mouse inactivity (10 minutes during the day,
//!   2 minutes during the night full-power window; stops within 2 s of user input), and native `GetSystemTimes`
//!   non-worker CPU check (zero `powershell.exe` / WMI process spawns).
//! - Linux: mains power, no Steam game running, and low load.

#[cfg(not(windows))]
use std::process::Command;

#[cfg(target_os = "macos")]
const IDLE_MAC_S: u64 = 600;
#[cfg(not(windows))]
const LOAD_MAX: f64 = 0.35;
#[cfg(windows)]
const CPU_OTHER_MAX: f64 = 40.0;

pub fn parse_hour_window(spec: &str) -> Option<(u32, u32)> {
    let (a, b) = spec.trim().split_once('-')?;
    let start: u32 = a.trim().parse().ok()?;
    let end: u32 = b.trim().parse().ok()?;
    if start <= 23 && end <= 24 && start != end {
        Some((start, end % 24))
    } else {
        None
    }
}

pub fn in_hour_window(hour: u32, start: u32, end: u32) -> bool {
    if start < end {
        hour >= start && hour < end
    } else {
        hour >= start || hour < end
    }
}

pub fn local_hour() -> Option<u32> {
    #[cfg(unix)]
    unsafe {
        let now = libc::time(std::ptr::null_mut());
        if now < 0 {
            return None;
        }
        let mut tm: libc::tm = std::mem::zeroed();
        if libc::localtime_r(&now, &mut tm).is_null() {
            return None;
        }
        return Some(tm.tm_hour as u32);
    }
    #[cfg(windows)]
    unsafe {
        #[repr(C)]
        struct SYSTEMTIME {
            w_year: u16,
            w_month: u16,
            w_day_of_week: u16,
            w_day: u16,
            w_hour: u16,
            w_minute: u16,
            w_second: u16,
            w_milliseconds: u16,
        }
        #[link(name = "kernel32")]
        extern "system" {
            fn GetLocalTime(lp_system_time: *mut SYSTEMTIME);
        }
        let mut st: SYSTEMTIME = std::mem::zeroed();
        GetLocalTime(&mut st);
        return Some(st.w_hour as u32);
    }
    #[allow(unreachable_code)]
    None
}

pub fn has_power_schedule() -> bool {
    std::env::var("MANA_FULL_POWER_HOURS").ok().and_then(|s| parse_hour_window(&s)).is_some()
}

/// True when `MANA_FULL_POWER_HOURS` (e.g. `"1-9"`) is set and current local wall-clock hour falls inside it.
pub fn is_night_full_power() -> bool {
    let Some((start, end)) = std::env::var("MANA_FULL_POWER_HOURS").ok().and_then(|s| parse_hour_window(&s)) else {
        return false;
    };
    local_hour().is_some_and(|h| in_hour_window(h, start, end))
}

/// True when `MANA_FULL_POWER_HOURS` is configured and we are outside the full-power window (daytime whisper mode).
pub fn is_day_low_priority() -> bool {
    has_power_schedule() && !is_night_full_power()
}

/// Optional daytime ramp for dedicated NVIDIA hosts. Other machines keep the fixed schedule.
pub fn adaptive_day() -> bool {
    std::env::var("MANA_DAY_ADAPTIVE").as_deref() == Ok("1")
}

fn day_capacity(limit: usize, target: usize, sample: &str) -> usize {
    let mut metrics = sample.trim().split(',').map(|v| v.trim().parse::<f64>().ok());
    let safe = matches!((metrics.next(), metrics.next(), metrics.next()),
        (Some(Some(temp)), Some(Some(free)), Some(Some(load)))
            if (0.0..76.0).contains(&temp) && free >= 4096.0 && (0.0..85.0).contains(&load));
    limit.min(if safe { target } else { 2 }).max(1)
}

pub fn adaptive_jobs(limit: usize, target: usize) -> usize {
    let mut cmd = std::process::Command::new("nvidia-smi");
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x0800_0000);
    }
    let sample = cmd
        .args(["-i", "0", "--query-gpu=temperature.gpu,memory.free,utilization.gpu", "--format=csv,noheader,nounits"])
        .output()
        .ok()
        .filter(|out| out.status.success())
        .and_then(|out| String::from_utf8(out.stdout).ok())
        .unwrap_or_default();
    day_capacity(limit, target, &sample)
}

#[test]
fn day_capacity_respects_limits_and_gpu_pressure() {
    assert_eq!(day_capacity(6, 4, "52.16, 11926, 15"), 4);
    assert_eq!(day_capacity(6, 7, "52, 11926, 15"), 6);
    for sample in ["", "N/A, 5000, 10", "76, 5000, 10", "55, 4000, 10", "55, 8000, 90"] {
        assert_eq!(day_capacity(6, 4, sample), 2);
        assert_eq!(day_capacity(1, 4, sample), 1);
    }
}

/// Returns the active thread count for the next unit given `MANA_FULL_POWER_HOURS`, `MANA_DAY_JOBS`, `MANA_NIGHT_JOBS`.
pub fn scheduled_jobs(configured: usize) -> usize {
    if !has_power_schedule() {
        return configured.max(1);
    }
    if is_night_full_power() {
        std::env::var("MANA_NIGHT_JOBS").ok().and_then(|v| v.trim().parse().ok()).unwrap_or(configured).max(1)
    } else {
        std::env::var("MANA_DAY_JOBS").ok().and_then(|v| v.trim().parse().ok()).unwrap_or(2).max(1)
    }
}

#[cfg(target_os = "macos")]
fn sh(cmd: &str, args: &[&str]) -> String {
    Command::new(cmd).args(args).output().map(|o| String::from_utf8_lossy(&o.stdout).to_string()).unwrap_or_default()
}

#[cfg(windows)]
pub(crate) mod win_idle {
    use std::os::windows::io::{AsHandle, AsRawHandle, OwnedHandle};
    use std::sync::Mutex;
    use std::time::{Duration, Instant};

    #[repr(C)]
    struct LASTINPUTINFO {
        cb_size: u32,
        dw_time: u32,
    }

    #[repr(C)]
    #[derive(Clone, Copy, Default)]
    struct FILETIME {
        low: u32,
        high: u32,
    }

    impl FILETIME {
        fn to_u64(self) -> u64 {
            ((self.high as u64) << 32) | (self.low as u64)
        }
    }

    #[repr(C)]
    struct SYSTEM_POWER_STATUS {
        ac_line_status: u8,
        battery_flag: u8,
        battery_life_percent: u8,
        system_status_flag: u8,
        battery_life_time: u32,
        battery_full_life_time: u32,
    }

    #[link(name = "user32")]
    extern "system" {
        fn GetLastInputInfo(plii: *mut LASTINPUTINFO) -> i32;
    }

    #[link(name = "kernel32")]
    extern "system" {
        fn GetTickCount() -> u32;
        fn GetSystemPowerStatus(lpsps: *mut SYSTEM_POWER_STATUS) -> i32;
        fn GetSystemTimes(
            lp_idle_time: *mut FILETIME,
            lp_kernel_time: *mut FILETIME,
            lp_user_time: *mut FILETIME,
        ) -> i32;
        fn GetCurrentProcess() -> isize;
        fn GetProcessTimes(
            h_process: isize,
            lp_creation_time: *mut FILETIME,
            lp_exit_time: *mut FILETIME,
            lp_kernel_time: *mut FILETIME,
            lp_user_time: *mut FILETIME,
        ) -> i32;
    }

    pub fn on_battery() -> bool {
        unsafe {
            let mut sps: SYSTEM_POWER_STATUS = std::mem::zeroed();
            if GetSystemPowerStatus(&mut sps) != 0 {
                sps.ac_line_status == 0
            } else {
                false
            }
        }
    }

    pub fn input_idle_secs() -> Option<u64> {
        unsafe {
            let mut lii = LASTINPUTINFO { cb_size: std::mem::size_of::<LASTINPUTINFO>() as u32, dw_time: 0 };
            if GetLastInputInfo(&mut lii) != 0 {
                let elapsed_ms = GetTickCount().wrapping_sub(lii.dw_time);
                Some((elapsed_ms / 1000) as u64)
            } else {
                None
            }
        }
    }

    // One inference pool per worker. Own a duplicate handle so a recycled PID cannot
    // charge an unrelated application to the worker.
    static SIDECAR: Mutex<Option<OwnedHandle>> = Mutex::new(None);
    static PREV_CPU: Mutex<Option<(Instant, Times)>> = Mutex::new(None);

    pub fn track(child: Option<&std::process::Child>) {
        *SIDECAR.lock().unwrap() = child.and_then(|c| c.as_handle().try_clone_to_owned().ok());
        *PREV_CPU.lock().unwrap() = None;
    }

    fn process_ticks(handle: isize) -> u64 {
        let (mut c, mut e, mut k, mut u) =
            (FILETIME::default(), FILETIME::default(), FILETIME::default(), FILETIME::default());
        if unsafe { GetProcessTimes(handle, &mut c, &mut e, &mut k, &mut u) } == 0 {
            return 0;
        }
        k.to_u64() + u.to_u64()
    }

    #[derive(Clone, Copy)]
    struct Times {
        idle: u64,
        total: u64,
        worker: u64,
        inference: u64,
    }

    fn read_times() -> Option<Times> {
        let (mut idle, mut kern, mut user) = (FILETIME::default(), FILETIME::default(), FILETIME::default());
        if unsafe { GetSystemTimes(&mut idle, &mut kern, &mut user) } == 0 {
            return None;
        }
        let inference = SIDECAR.lock().unwrap().as_ref().map_or(0, |h| process_ticks(h.as_raw_handle() as isize));
        Some(Times {
            idle: idle.to_u64(),
            total: kern.to_u64() + user.to_u64(),
            worker: process_ticks(unsafe { GetCurrentProcess() }),
            inference,
        })
    }

    pub fn cpu_pct() -> (f64, f64, f64) {
        let Some(mut end) = read_times() else { return (0., 0., 0.) };
        let mut prev = PREV_CPU.lock().unwrap();
        let start = match *prev {
            Some((t, old)) if t.elapsed() >= Duration::from_millis(500) => old,
            _ => {
                let first = end;
                std::thread::sleep(Duration::from_millis(150));
                end = read_times().unwrap_or(first);
                first
            }
        };
        *prev = Some((Instant::now(), end));
        let total = end.total.saturating_sub(start.total).max(1);
        let busy = total.saturating_sub(end.idle.saturating_sub(start.idle));
        let worker = end.worker.saturating_sub(start.worker);
        let inference = end.inference.saturating_sub(start.inference);
        let pct = |ticks: u64| 100.0 * ticks as f64 / total as f64;
        (pct(busy.saturating_sub(worker).saturating_sub(inference)), pct(worker), pct(inference))
    }
}

/// Why the machine isn't idle, or `None`
pub fn busy(playing: bool) -> Option<String> {
    #[cfg(target_os = "macos")]
    {
        let idle_s = sh("ioreg", &["-c", "IOHIDSystem"])
            .lines()
            .find(|l| l.contains("HIDIdleTime"))
            .and_then(|l| l.rsplit(' ').next()?.trim().parse::<u64>().ok())
            .map(|ns| ns / 1_000_000_000)
            .unwrap_or(u64::MAX);
        if idle_s < if playing { 60 } else { IDLE_MAC_S } {
            return Some(format!("in use ({idle_s} s since the last input)"));
        }
        let load: f64 =
            sh("sysctl", &["-n", "vm.loadavg"]).split_whitespace().nth(1).and_then(|v| v.parse().ok()).unwrap_or(0.0);
        let cores = std::thread::available_parallelism().map_or(1, |n| n.get()) as f64;
        if !playing && load / cores > LOAD_MAX {
            return Some(format!("load {load:.1} on {cores} cores"));
        }
        None
    }
    #[cfg(windows)]
    {
        if win_idle::on_battery() {
            return Some("on battery".into());
        }
        let day_low = is_day_low_priority();
        let night_turbo = is_night_full_power();
        if let Some(idle_s) = win_idle::input_idle_secs() {
            let min_idle_s = if night_turbo {
                if playing {
                    20
                } else {
                    120
                }
            } else if playing {
                15
            } else {
                600
            };
            if idle_s < min_idle_s {
                return Some(format!("in use ({idle_s} s since the last input)"));
            }
        }
        let (other, worker, inference) = win_idle::cpu_pct();
        let max_other = if day_low {
            if playing {
                25.0
            } else {
                20.0
            }
        } else if night_turbo {
            if playing {
                60.0
            } else {
                45.0
            }
        } else {
            CPU_OTHER_MAX
        };
        if other > max_other {
            return Some(format!(
                "other processes use {other:.0}% CPU (worker {worker:.0}%, inference {inference:.0}%)"
            ));
        }
        None
    }
    #[cfg(all(not(target_os = "macos"), not(windows)))]
    {
        // Linux: mains power, no Steam game (Steam starts every game under `reaper SteamLaunch`), a low load
        let on_battery = std::fs::read_dir("/sys/class/power_supply").ok().is_some_and(|dir| {
            dir.flatten().any(|e| {
                e.file_name().to_string_lossy().starts_with("AC")
                    && std::fs::read_to_string(e.path().join("online")).is_ok_and(|v| v.trim() == "0")
            })
        });
        if on_battery {
            return Some("on battery".into());
        }
        if Command::new("pgrep").args(["-f", "[r]eaper SteamLaunch"]).status().is_ok_and(|s| s.success()) {
            return Some("a Steam game is running".into());
        }
        let load: f64 = std::fs::read_to_string("/proc/loadavg")
            .ok()
            .and_then(|v| v.split_whitespace().next()?.parse().ok())
            .unwrap_or(0.0);
        let cores = std::thread::available_parallelism().map_or(1, |n| n.get()) as f64;
        if !playing && load / cores > LOAD_MAX {
            return Some(format!("load {load:.1} on {cores} cores"));
        }
        None
    }
}

/// Applies OS scheduling priority: `IDLE_PRIORITY_CLASS` (`nice 19`) during daytime whisper mode,
/// `BELOW_NORMAL_PRIORITY_CLASS` (`nice 15`) during night full-power mode or unscheduled runs.
pub fn apply_schedule_priority(day_low: bool) {
    #[cfg(unix)]
    unsafe {
        libc::setpriority(libc::PRIO_PROCESS, 0, if day_low { 19 } else { 15 });
    }
    #[cfg(windows)]
    unsafe {
        use windows_sys::Win32::System::Threading::{
            GetCurrentProcess, SetPriorityClass, BELOW_NORMAL_PRIORITY_CLASS, IDLE_PRIORITY_CLASS,
        };
        let cls = if day_low { IDLE_PRIORITY_CLASS } else { BELOW_NORMAL_PRIORITY_CLASS };
        SetPriorityClass(GetCurrentProcess(), cls);
    }
}

/// Runs the worker below other programs: nice 15/19 on Unix, below-normal or idle priority on Windows
pub fn lower_priority() {
    apply_schedule_priority(is_day_low_priority());
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hour_window_parsing_and_matching() {
        assert_eq!(parse_hour_window("1-9"), Some((1, 9)));
        assert_eq!(parse_hour_window("23-7"), Some((23, 7)));
        assert_eq!(parse_hour_window("5-5"), None);
        assert!(!in_hour_window(0, 1, 9));
        assert!(in_hour_window(1, 1, 9));
        assert!(in_hour_window(8, 1, 9));
        assert!(!in_hour_window(9, 1, 9));
        assert!(!in_hour_window(22, 23, 7));
        assert!(in_hour_window(23, 23, 7));
        assert!(in_hour_window(0, 23, 7));
        assert!(in_hour_window(6, 23, 7));
        assert!(!in_hour_window(7, 23, 7));
        assert!(local_hour().is_some_and(|h| h < 24));
    }
}
