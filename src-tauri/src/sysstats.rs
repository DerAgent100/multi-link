//! Systemwerte fürs Overlay: CPU, GPU (Windows-Leistungsindikatoren), RAM
//! und optional FPS über Microsofts PresentMon (keine Eingriffe ins Spiel).

use crate::{games, state::AppState};
use serde::Serialize;
use std::collections::VecDeque;
use std::io::{BufRead, BufReader};
use std::process::{Child, Command, Stdio};
use std::sync::atomic::Ordering;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use sysinfo::{CpuRefreshKind, MemoryRefreshKind, RefreshKind, System};
use tauri::{AppHandle, Emitter, Manager};

#[derive(Serialize, Clone, Default)]
pub struct SysStats {
    pub cpu: f32,
    pub gpu: Option<f32>,
    pub ram_used_gb: f32,
    pub ram_total_gb: f32,
    pub fps: Option<u32>,
}

pub fn start(app: AppHandle) {
    std::thread::spawn(move || {
        let mut sys = System::new_with_specifics(
            RefreshKind::nothing()
                .with_cpu(CpuRefreshKind::nothing().with_cpu_usage())
                .with_memory(MemoryRefreshKind::nothing().with_ram()),
        );
        let mut gpu = gpu::GpuCounter::new();
        let mut fps = FpsReader::default();

        loop {
            let st = app.state::<AppState>();
            if !st.overlay_visible.load(Ordering::SeqCst) {
                fps.stop();
                std::thread::sleep(Duration::from_millis(1000));
                continue;
            }
            sys.refresh_cpu_usage();
            sys.refresh_memory();
            let settings = st.settings();
            let running = st.live().running;

            // FPS nur, wenn PresentMon hinterlegt ist und ein Spiel läuft
            let exe = running
                .as_deref()
                .and_then(games::get)
                .and_then(|g| g.processes.first().copied());
            match (exe, settings.presentmon_path.is_empty()) {
                (Some(exe), false) => fps.ensure(&settings.presentmon_path, exe),
                _ => fps.stop(),
            }

            let stats = SysStats {
                cpu: sys.global_cpu_usage(),
                gpu: gpu.as_mut().and_then(|g| g.read()),
                ram_used_gb: sys.used_memory() as f32 / 1_073_741_824.0,
                ram_total_gb: sys.total_memory() as f32 / 1_073_741_824.0,
                fps: fps.value(),
            };
            let _ = app.emit("sys-stats", stats);
            std::thread::sleep(Duration::from_millis(1000));
        }
    });
}

/// Liest PresentMon-CSV von stdout. Jede Datenzeile = ein Frame.
#[derive(Default)]
struct FpsReader {
    child: Option<Child>,
    exe: String,
    frames: Arc<Mutex<VecDeque<Instant>>>,
    failed: bool,
}

impl FpsReader {
    fn ensure(&mut self, presentmon: &str, exe: &str) {
        if self.exe == exe && (self.child.is_some() || self.failed) {
            return;
        }
        self.stop();
        self.exe = exe.to_string();
        let mut cmd = Command::new(presentmon);
        cmd.args([
            "--process_name",
            exe,
            "--output_stdout",
            "--stop_existing_session",
            "--terminate_on_proc_exit",
            "--session_name",
            "MultiLinkFPS",
        ])
        .stdout(Stdio::piped())
        .stderr(Stdio::null());
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            cmd.creation_flags(0x0800_0000); // CREATE_NO_WINDOW
        }
        match cmd.spawn() {
            Ok(mut child) => {
                let out = child.stdout.take();
                let frames = self.frames.clone();
                std::thread::spawn(move || {
                    let Some(out) = out else { return };
                    for line in BufReader::new(out).lines().map_while(Result::ok).skip(1) {
                        if line.contains(',') {
                            let mut f = frames.lock().unwrap();
                            f.push_back(Instant::now());
                            while f.len() > 2000 {
                                f.pop_front();
                            }
                        }
                    }
                });
                self.child = Some(child);
            }
            Err(_) => self.failed = true,
        }
    }

    fn value(&self) -> Option<u32> {
        self.child.as_ref()?;
        let mut f = self.frames.lock().unwrap();
        let cutoff = Instant::now() - Duration::from_secs(1);
        while f.front().is_some_and(|t| *t < cutoff) {
            f.pop_front();
        }
        Some(f.len() as u32)
    }

    fn stop(&mut self) {
        if let Some(mut c) = self.child.take() {
            let _ = c.kill();
        }
        self.exe.clear();
        self.failed = false;
        self.frames.lock().unwrap().clear();
    }
}

#[cfg(windows)]
mod gpu {
    //! GPU-Auslastung über Windows-Leistungsindikatoren (pdh.dll),
    //! funktioniert herstellerunabhängig (NVIDIA, AMD, Intel).

    #[repr(C)]
    #[derive(Clone, Copy)]
    struct FmtValue {
        status: u32,
        value: f64, // Union im Original, 8-Byte-ausgerichtet
    }

    #[repr(C)]
    #[derive(Clone, Copy)]
    struct Item {
        name: *const u16,
        value: FmtValue,
    }

    #[link(name = "pdh")]
    extern "system" {
        fn PdhOpenQueryW(src: *const u16, user: usize, query: *mut isize) -> u32;
        fn PdhAddEnglishCounterW(query: isize, path: *const u16, user: usize, counter: *mut isize) -> u32;
        fn PdhCollectQueryData(query: isize) -> u32;
        fn PdhGetFormattedCounterArrayW(counter: isize, fmt: u32, size: *mut u32, count: *mut u32, items: *mut Item) -> u32;
    }

    const PDH_FMT_DOUBLE: u32 = 0x0000_0200;
    const PDH_MORE_DATA: u32 = 0x8000_07D2;

    pub struct GpuCounter {
        query: isize,
        counter: isize,
    }

    // Handles werden nur im Monitor-Thread benutzt
    unsafe impl Send for GpuCounter {}

    impl GpuCounter {
        pub fn new() -> Option<Self> {
            unsafe {
                let mut query = 0isize;
                if PdhOpenQueryW(std::ptr::null(), 0, &mut query) != 0 {
                    return None;
                }
                let path: Vec<u16> = "\\GPU Engine(*engtype_3D)\\Utilization Percentage\0".encode_utf16().collect();
                let mut counter = 0isize;
                if PdhAddEnglishCounterW(query, path.as_ptr(), 0, &mut counter) != 0 {
                    return None;
                }
                PdhCollectQueryData(query);
                Some(Self { query, counter })
            }
        }

        pub fn read(&mut self) -> Option<f32> {
            unsafe {
                if PdhCollectQueryData(self.query) != 0 {
                    return None;
                }
                let mut size = 0u32;
                let mut count = 0u32;
                let r = PdhGetFormattedCounterArrayW(self.counter, PDH_FMT_DOUBLE, &mut size, &mut count, std::ptr::null_mut());
                if r != PDH_MORE_DATA || size == 0 {
                    return None;
                }
                // Puffer in Item-Größe ausrichten
                let n = (size as usize).div_ceil(std::mem::size_of::<Item>());
                let mut buf: Vec<Item> = vec![
                    Item { name: std::ptr::null(), value: FmtValue { status: 0, value: 0.0 } };
                    n
                ];
                if PdhGetFormattedCounterArrayW(self.counter, PDH_FMT_DOUBLE, &mut size, &mut count, buf.as_mut_ptr()) != 0 {
                    return None;
                }
                let total: f64 = buf[..count as usize]
                    .iter()
                    .filter(|i| i.value.status == 0)
                    .map(|i| i.value.value)
                    .sum();
                Some(total.clamp(0.0, 100.0) as f32)
            }
        }
    }
}

#[cfg(not(windows))]
mod gpu {
    pub struct GpuCounter;
    impl GpuCounter {
        pub fn new() -> Option<Self> {
            None
        }
        pub fn read(&mut self) -> Option<f32> {
            None
        }
    }
}
