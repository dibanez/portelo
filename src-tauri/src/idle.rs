//! Automatic unloading of idle views, and memory use of Portelo.

use std::{
    collections::{HashMap, HashSet},
    time::{Duration, Instant},
};

use serde::Serialize;
use tauri::{AppHandle, Manager, Runtime};

use crate::{
    config::ConfigStore,
    downloads::{DownloadManager, DownloadState},
    media::MediaRequests,
    views::ViewManager,
};

/// How often idle views are looked for.
const SWEEP_INTERVAL: Duration = Duration::from_secs(60);

/// Services whose view can be unloaded now: loaded, not on screen, idle
/// for at least `threshold`, not pinned and not busy (a download or a
/// microphone request in progress).
pub fn idle_services(
    inactive_since: &HashMap<String, Instant>,
    now: Instant,
    threshold: Duration,
    keep: &HashSet<String>,
) -> Vec<String> {
    let mut idle: Vec<String> = inactive_since
        .iter()
        .filter(|(id, since)| !keep.contains(*id) && now.duration_since(**since) >= threshold)
        .map(|(id, _)| id.clone())
        .collect();
    idle.sort();
    idle
}

/// Services that must stay loaded whatever their idle time.
fn kept_services<R: Runtime>(app: &AppHandle<R>) -> HashSet<String> {
    let mut keep: HashSet<String> = app
        .state::<ConfigStore>()
        .snapshot()
        .services
        .into_iter()
        .filter(|s| s.keep_loaded)
        .map(|s| s.id)
        .collect();
    keep.extend(
        app.state::<DownloadManager>()
            .list()
            .into_iter()
            .filter(|d| d.state == DownloadState::InProgress)
            .map(|d| d.service_id),
    );
    keep.extend(
        app.state::<MediaRequests>()
            .list()
            .into_iter()
            .map(|p| p.service_id),
    );
    keep
}

/// Unloads the views idle for longer than `threshold` (all inactive ones
/// with a zero threshold). Returns how many were unloaded.
pub fn unload_idle<R: Runtime>(app: &AppHandle<R>, threshold: Duration) -> usize {
    let views = app.state::<ViewManager>();
    let idle = idle_services(
        &views.inactive_since(),
        Instant::now(),
        threshold,
        &kept_services(app),
    );
    let mut unloaded = 0;
    for id in idle {
        match views.unload(app, &id) {
            Ok(()) => {
                log::info!("unloaded idle service {id}");
                unloaded += 1;
            }
            Err(e) => log::warn!("cannot unload idle service {id}: {e}"),
        }
    }
    unloaded
}

/// Starts the background sweep that applies the "unload after" setting.
pub fn start<R: Runtime>(app: AppHandle<R>) {
    std::thread::Builder::new()
        .name("idle-views".into())
        .spawn(move || loop {
            std::thread::sleep(SWEEP_INTERVAL);
            let minutes = app.state::<ConfigStore>().snapshot().unload_after_minutes;
            if let Some(minutes) = minutes {
                unload_idle(&app, Duration::from_secs(u64::from(minutes) * 60));
            }
        })
        .expect("cannot start the idle views thread");
}

#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct MemoryUsage {
    /// Memory of Portelo and its web engine processes: proportional memory
    /// (PSS) on Linux, private memory on Windows.
    pub total_bytes: u64,
    /// Engine processes counted.
    pub processes: usize,
}

/// Memory of this process and all its descendants (the web engine runs
/// each profile in its own processes). `None` where it cannot be measured.
#[cfg(target_os = "linux")]
pub fn memory_usage() -> Option<MemoryUsage> {
    let me = std::process::id();
    let mut parents: HashMap<u32, Vec<u32>> = HashMap::new();
    for entry in std::fs::read_dir("/proc").ok()?.flatten() {
        let Some(pid) = entry
            .file_name()
            .to_str()
            .and_then(|n| n.parse::<u32>().ok())
        else {
            continue;
        };
        if let Some(ppid) = std::fs::read_to_string(format!("/proc/{pid}/stat"))
            .ok()
            .and_then(|stat| parent_pid(&stat))
        {
            parents.entry(ppid).or_default().push(pid);
        }
    }
    let tree = descendants(me, &parents);
    let total_bytes = tree
        .iter()
        .chain(std::iter::once(&me))
        .filter_map(|pid| std::fs::read_to_string(format!("/proc/{pid}/smaps_rollup")).ok())
        .filter_map(|rollup| pss_bytes(&rollup))
        .sum();
    Some(MemoryUsage {
        total_bytes,
        processes: tree.len(),
    })
}

/// Memory of this process and all its descendants: WebView2 runs its
/// browser process as a child of Portelo, and that one starts the rest.
#[cfg(target_os = "windows")]
pub fn memory_usage() -> Option<MemoryUsage> {
    use windows::Win32::{
        Foundation::CloseHandle,
        System::{
            Diagnostics::ToolHelp::{
                CreateToolhelp32Snapshot, Process32FirstW, Process32NextW, PROCESSENTRY32W,
                TH32CS_SNAPPROCESS,
            },
            ProcessStatus::{
                GetProcessMemoryInfo, PROCESS_MEMORY_COUNTERS, PROCESS_MEMORY_COUNTERS_EX,
            },
            Threading::{OpenProcess, PROCESS_QUERY_LIMITED_INFORMATION},
        },
    };

    let me = std::process::id();
    let mut parents: HashMap<u32, Vec<u32>> = HashMap::new();
    // SAFETY: a process snapshot walked with a correctly sized entry, then
    // closed.
    unsafe {
        let snapshot = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0).ok()?;
        let mut entry = PROCESSENTRY32W {
            dwSize: std::mem::size_of::<PROCESSENTRY32W>() as u32,
            ..Default::default()
        };
        let mut more = Process32FirstW(snapshot, &mut entry).is_ok();
        while more {
            parents
                .entry(entry.th32ParentProcessID)
                .or_default()
                .push(entry.th32ProcessID);
            more = Process32NextW(snapshot, &mut entry).is_ok();
        }
        let _ = CloseHandle(snapshot);
    }
    let tree = descendants(me, &parents);
    let private_bytes = |pid: u32| -> Option<u64> {
        // SAFETY: the handle is only used to read the counters, then closed.
        unsafe {
            let process = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid).ok()?;
            let mut counters = PROCESS_MEMORY_COUNTERS_EX {
                cb: std::mem::size_of::<PROCESS_MEMORY_COUNTERS_EX>() as u32,
                ..Default::default()
            };
            let read = GetProcessMemoryInfo(
                process,
                (&mut counters as *mut PROCESS_MEMORY_COUNTERS_EX)
                    .cast::<PROCESS_MEMORY_COUNTERS>(),
                counters.cb,
            );
            let _ = CloseHandle(process);
            read.ok().map(|()| counters.PrivateUsage as u64)
        }
    };
    let total_bytes = tree
        .iter()
        .chain(std::iter::once(&me))
        .filter_map(|pid| private_bytes(*pid))
        .sum();
    Some(MemoryUsage {
        total_bytes,
        processes: tree.len(),
    })
}

/// WKWebView runs its web content processes as XPC services that are not
/// children of Portelo, and only a private API tells which ones are its own.
#[cfg(target_os = "macos")]
pub fn memory_usage() -> Option<MemoryUsage> {
    None
}

/// Parent pid from `/proc/<pid>/stat` (the command name may contain spaces
/// and parentheses, so fields are read after the last `)`).
#[cfg_attr(not(target_os = "linux"), allow(dead_code))]
fn parent_pid(stat: &str) -> Option<u32> {
    stat.rsplit_once(')')?
        .1
        .split_whitespace()
        .nth(1)?
        .parse()
        .ok()
}

/// `Pss:` line of `/proc/<pid>/smaps_rollup`, in bytes.
#[cfg_attr(not(target_os = "linux"), allow(dead_code))]
fn pss_bytes(rollup: &str) -> Option<u64> {
    let line = rollup.lines().find(|l| l.starts_with("Pss:"))?;
    let kb: u64 = line.split_whitespace().nth(1)?.parse().ok()?;
    Some(kb * 1024)
}

#[cfg_attr(target_os = "macos", allow(dead_code))]
fn descendants(root: u32, parents: &HashMap<u32, Vec<u32>>) -> Vec<u32> {
    let mut found = Vec::new();
    let mut pending = vec![root];
    while let Some(pid) = pending.pop() {
        for child in parents.get(&pid).into_iter().flatten() {
            if !found.contains(child) {
                found.push(*child);
                pending.push(*child);
            }
        }
    }
    found.sort();
    found
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn picks_views_idle_for_long_enough() {
        let now = Instant::now();
        let ago = |mins: u64| now - Duration::from_secs(mins * 60);
        let inactive: HashMap<String, Instant> = [
            ("old".to_string(), ago(45)),
            ("recent".to_string(), ago(5)),
            ("pinned".to_string(), ago(90)),
            ("exact".to_string(), ago(30)),
        ]
        .into();
        let keep: HashSet<String> = ["pinned".to_string()].into();
        assert_eq!(
            idle_services(&inactive, now, Duration::from_secs(30 * 60), &keep),
            vec!["exact".to_string(), "old".to_string()]
        );
        // A zero threshold ("unload inactive views now") takes every unpinned one.
        assert_eq!(
            idle_services(&inactive, now, Duration::ZERO, &keep).len(),
            3
        );
    }

    #[test]
    fn reads_process_information() {
        let stat = "1234 (Web Content (x)) S 999 1234 1234 0 -1";
        assert_eq!(parent_pid(stat), Some(999));
        assert_eq!(parent_pid("garbage"), None);
        let rollup = "00400000-7fff [rollup]\nRss:  2048 kB\nPss:  1024 kB\nPss_Anon: 10 kB\n";
        assert_eq!(pss_bytes(rollup), Some(1024 * 1024));
        assert_eq!(pss_bytes("Rss: 1 kB"), None);
        let parents: HashMap<u32, Vec<u32>> = [(1, vec![2, 3]), (2, vec![4]), (5, vec![6])].into();
        assert_eq!(descendants(1, &parents), vec![2, 3, 4]);
        assert!(descendants(6, &parents).is_empty());
    }

    #[cfg(not(target_os = "macos"))]
    #[test]
    fn measures_this_process() {
        let usage = memory_usage().expect("readable /proc");
        assert!(usage.total_bytes > 0);
    }
}
