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
    std::env::var("MANA_FULL_POWER_HOURS")
        .ok()
        .and_then(|s| parse_hour_window(&s))
        .is_some()
}

/// True when `MANA_FULL_POWER_HOURS` (e.g. `"1-9"`) is set and current local wall-clock hour falls inside it.
pub fn is_night_full_power() -> bool {
    let Some((start, end)) = std::env::var("MANA_FULL_POWER_HOURS")
        .ok()
        .and_then(|s| parse_hour_window(&s))
    else {
        return false;
    };
    local_hour().is_some_and(|h| in_hour_window(h, start, end))
}

/// True when `MANA_FULL_POWER_HOURS` is configured and we are outside the full-power window (daytime whisper mode).
pub fn is_day_low_priority() -> bool {
    has_power_schedule() && !is_night_full_power()
}

/// Returns the active thread count for the next unit given `MANA_FULL_POWER_HOURS`, `MANA_DAY_JOBS`, `MANA_NIGHT_JOBS`.
pub fn scheduled_jobs(configured: usize) -> usize {
    if !has_power_schedule() {
        return configured.max(1);
    }
    if is_night_full_power() {
        std::env::var("MANA_NIGHT_JOBS")
            .ok()
            .and_then(|v| v.trim().parse().ok())
            .unwrap_or(configured)
            .max(1)
    } else {
        std::env::var("MANA_DAY_JOBS")
            .ok()
            .and_then(|v| v.trim().parse().ok())
            .unwrap_or(2)
            .max(1)
    }
}

#[cfg(not(windows))]
fn sh(cmd: &str, args: &[&str]) -> String {
    Command::new(cmd).args(args).output().map(|o| String::from_utf8_lossy(&o.stdout).to_string()).unwrap_or_default()
}

#[cfg(windows)]
mod win_idle {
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
            let mut lii = LASTINPUTINFO {
                cb_size: std::mem::size_of::<LASTINPUTINFO>() as u32,
                dw_time: 0,
            };
            if GetLastInputInfo(&mut lii) != 0 {
                let elapsed_ms = GetTickCount().wrapping_sub(lii.dw_time);
                Some((elapsed_ms / 1000) as u64)
            } else {
                None
            }
        }
    }

    fn read_times() -> Option<(u64, u64, u64)> {
        unsafe {
            let (mut idle, mut kern, mut user) = (FILETIME::default(), FILETIME::default(), FILETIME::default());
            if GetSystemTimes(&mut idle, &mut kern, &mut user) == 0 {
                return None;
            }
            let (mut c, mut e, mut pk, mut pu) = (
                FILETIME::default(),
                FILETIME::default(),
                FILETIME::default(),
                FILETIME::default(),
            );
            let self_tot = if GetProcessTimes(GetCurrentProcess(), &mut c, &mut e, &mut pk, &mut pu) != 0 {
                pk.to_u64().saturating_add(pu.to_u64())
            } else {
                0
            };
            let idle_u = idle.to_u64();
            let tot_u = kern.to_u64().saturating_add(user.to_u64());
            Some((idle_u, tot_u, self_tot))
        }
    }

    static PREV_CPU: Mutex<Option<(Instant, u64, u64, u64)>> = Mutex::new(None);

    pub fn other_cpu_pct() -> f64 {
        let Some((idle1, tot1, self1)) = read_times() else {
            return 0.0;
        };
        let now = Instant::now();
        let prev = {
            let mut g = PREV_CPU.lock().unwrap();
            let old = *g;
            if old.is_some_and(|(t0, _, _, _)| now.duration_since(t0) >= Duration::from_millis(500)) {
                *g = Some((now, idle1, tot1, self1));
                old
            } else if old.is_none() {
                drop(g);
                std::thread::sleep(Duration::from_millis(150));
                let Some((idle2, tot2, self2)) = read_times() else {
                    return 0.0;
                };
                let mut g2 = PREV_CPU.lock().unwrap();
                *g2 = Some((Instant::now(), idle2, tot2, self2));
                let d_tot = tot2.saturating_sub(tot1);
                if d_tot == 0 {
                    return 0.0;
                }
                let d_busy = d_tot.saturating_sub(idle2.saturating_sub(idle1));
                let d_other = d_busy.saturating_sub(self2.saturating_sub(self1));
                return (100.0 * (d_other as f64) / (d_tot as f64)).clamp(0.0, 100.0);
            } else {
                return 0.0;
            }
        };
        let Some((_, idle0, tot0, self0)) = prev else {
            return 0.0;
        };
        let d_tot = tot1.saturating_sub(tot0);
        if d_tot == 0 {
            return 0.0;
        }
        let d_busy = d_tot.saturating_sub(idle1.saturating_sub(idle0));
        let d_other = d_busy.saturating_sub(self1.saturating_sub(self0));
        (100.0 * (d_other as f64) / (d_tot as f64)).clamp(0.0, 100.0)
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
        return None;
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
                if playing { 20 } else { 120 }
            } else if playing {
                15
            } else {
                600
            };
            if idle_s < min_idle_s {
                return Some(format!("in use ({idle_s} s since the last input)"));
            }
        }
        let other = win_idle::other_cpu_pct();
        let max_other = if day_low {
            if playing { 25.0 } else { 20.0 }
        } else if night_turbo {
            if playing { 60.0 } else { 45.0 }
        } else {
            CPU_OTHER_MAX
        };
        if other > max_other {
            return Some(format!("other processes use {other:.0}% CPU"));
        }
        return None;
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
