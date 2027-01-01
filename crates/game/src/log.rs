//! `log.txt`, next to the program: how well it runs on this computer, and what went wrong.
//!
//! It is made to be sent to somebody, so nothing personal may ever go into it: no user or computer
//! names, and no folders. Whoever adds a line has to keep it that way.

use cubit_render::{Hardware, Sifted, Stats, STAGES};
use std::fs::{self, File};
use std::io::Write;
use std::path::PathBuf;
use std::sync::Mutex;
use std::time::Instant;

static LOG: Mutex<Option<(File, Instant)>> = Mutex::new(None);

/// Where the program is. Its files are kept beside it.
pub fn folder() -> Option<PathBuf> {
    Some(std::env::current_exe().ok()?.parent()?.to_owned())
}

/// Starts a new log and keeps the last one. False if the folder cannot be written to.
pub fn open() -> bool {
    let Some(folder) = folder() else { return false };
    let path = folder.join("log.txt");
    let _ = fs::rename(&path, folder.join("log-previous.txt"));
    let Ok(file) = File::create(path) else { return false };
    *LOG.lock().unwrap() = Some((file, Instant::now()));
    write(&format!(
        "cubit {} ({})\r\nThis says how the game runs here. It holds no names, no folders and nothing about what else is on this computer.\r\n",
        env!("CARGO_PKG_VERSION"),
        env!("CUBIT_COMMIT"),
    ));
    let cores = std::thread::available_parallelism().map_or(0, |n| n.get());
    write(&format!("System:     {}\r\nProcessor:  {}, {cores} threads\r\n", system(), processor()));
    std::panic::set_hook(Box::new(|info| {
        let what = info.payload();
        let what = what.downcast_ref::<String>().map(|s| s.as_str()).or(what.downcast_ref::<&str>().copied());
        // Only the name of the file: its folder can be anybody's.
        let place = info.location().map_or(String::new(), |l| {
            format!(" ({}:{})", l.file().rsplit(['/', '\\']).next().unwrap_or(""), l.line())
        });
        line(&format!("CRASHED: {}{place}", what.unwrap_or("for no known reason")));
        eprintln!("{info}");
    }));
    true
}

fn write(text: &str) {
    // A crash while writing must not stop the crash from being written.
    let mut log = LOG.lock().unwrap_or_else(|e| e.into_inner());
    if let Some((file, _)) = &mut *log {
        let _ = file.write_all(text.as_bytes());
    }
}

/// Adds a line, with the time since the start.
pub fn line(text: &str) {
    let since = LOG.lock().unwrap_or_else(|e| e.into_inner()).as_ref().map(|l| l.1.elapsed().as_secs_f32());
    if let Some(since) = since {
        write(&format!("[{since:7.1} s] {text}\r\n"));
    }
}

pub fn hardware(h: &Hardware) {
    write(&format!(
        "Graphics:   {} ({}), {} MB\r\nDriver:     {}, Vulkan {}\r\n\r\n",
        h.name, h.kind, h.memory, h.driver, h.vulkan
    ));
}

/// Frames gathered up to be described in a line.
#[derive(Default)]
pub struct Tally {
    /// Milliseconds from one frame to the next.
    frames: Vec<f32>,
    busy: f32,
    gpu: f32,
    shadows: usize,
    stages: [f32; STAGES.len()],
    /// Triangles of the city in view, and what hiding left of them, in the frames that did hide.
    city: f64,
    left: [f64; 3],
    hid: u32,
    last: Stats,
}

impl Tally {
    pub fn add(&mut self, ms: f32, stats: &Stats) {
        self.frames.push(ms);
        self.busy += (ms - stats.wait_ms).max(0.0);
        self.gpu += stats.gpu_ms;
        self.shadows += stats.shadows;
        for (sum, s) in self.stages.iter_mut().zip(stats.stages) {
            *sum += s;
        }
        if let Some(Sifted { triangles, hidden, wall_triangles, .. }) = stats.sifted {
            self.hid += 1;
            self.city += stats.city as f64;
            for (sum, s) in self.left.iter_mut().zip([triangles, hidden, wall_triangles]) {
                *sum += s as f64;
            }
        }
        self.last = *stats;
    }

    /// Milliseconds the GPU needed for a frame.
    pub fn gpu(&self) -> f32 {
        self.gpu / self.frames.len().max(1) as f32
    }

    pub fn describe(&self) -> String {
        let n = self.frames.len() as f32;
        if n == 0.0 {
            return "no frames".into();
        }
        let mut sorted = self.frames.clone();
        sorted.sort_by(f32::total_cmp);
        let slowest = &sorted[sorted.len() - sorted.len().div_ceil(100)..];
        let low = slowest.iter().sum::<f32>() / slowest.len() as f32;
        let stages: Vec<_> = STAGES.iter().zip(self.stages).map(|(name, s)| format!("{name} {:.2}", s / n)).collect();
        let hid = self.hid.max(1) as f64;
        let [triangles, hidden, walls] = self.left.map(|s| s / hid);
        let hiding = match self.hid {
            0 => String::new(),
            _ => format!(
                " | city {:.2}M of {:.2}M triangles, {hidden:.0} pieces hidden, walls {:.2}M",
                triangles / 1e6,
                self.city / hid / 1e6,
                walls / 1e6
            ),
        };
        format!(
            "{:.1} fps, slowest 1% {:.1} fps, longest frame {:.1} ms | GPU {:.2} ms ({}) | CPU {:.2} ms | {} pieces, {:.1}M triangles, {} draws, {:.2} shadow maps{hiding}",
            1000.0 * n / self.frames.iter().sum::<f32>(),
            1000.0 / low,
            sorted.last().unwrap(),
            self.gpu / n,
            stages.join(", "),
            self.busy / n,
            self.last.pieces,
            self.last.triangles as f64 / 1e6,
            self.last.draws,
            self.shadows as f32 / n,
        )
    }

    /// Whether a frame took much longer than those before it, and long enough to be felt.
    pub fn is_hitch(&self, ms: f32) -> bool {
        let usual = self.frames.iter().sum::<f32>() / self.frames.len().max(1) as f32;
        self.frames.len() > 5 && ms > 50.0 && ms > usual * 3.0
    }
}

fn processor() -> String {
    #[cfg(target_arch = "x86_64")]
    {
        use std::arch::x86_64::__cpuid;
        // Every 64-bit processor can be asked this. Older toolchains call it unsafe.
        #[allow(unused_unsafe)]
        let ask = |leaf| unsafe { __cpuid(leaf) };
        if ask(0x8000_0000).eax >= 0x8000_0004 {
            let parts = [0x8000_0002, 0x8000_0003, 0x8000_0004].map(ask);
            let bytes: Vec<u8> = parts.iter().flat_map(|r| [r.eax, r.ebx, r.ecx, r.edx]).flat_map(u32::to_le_bytes).collect();
            let name = String::from_utf8_lossy(&bytes);
            return name.trim_matches(['\0', ' ']).split_whitespace().collect::<Vec<_>>().join(" ");
        }
    }
    std::env::consts::ARCH.into()
}

#[cfg(not(windows))]
fn system() -> String {
    std::env::consts::OS.into()
}

#[cfg(windows)]
fn system() -> String {
    #[repr(C)]
    struct Version {
        size: u32,
        major: u32,
        minor: u32,
        build: u32,
        platform: u32,
        service_pack: [u16; 128],
    }
    #[repr(C)]
    #[derive(Default)]
    struct Memory {
        size: u32,
        load: u32,
        /// Total and free: memory, page file, address space, and one that is always zero.
        bytes: [u64; 7],
    }
    #[link(name = "ntdll")]
    extern "system" {
        fn RtlGetVersion(version: *mut Version) -> i32;
    }
    #[link(name = "kernel32")]
    extern "system" {
        fn GlobalMemoryStatusEx(memory: *mut Memory) -> i32;
    }
    let mut v = Version { size: size_of::<Version>() as u32, major: 0, minor: 0, build: 0, platform: 0, service_pack: [0; 128] };
    let mut m = Memory { size: size_of::<Memory>() as u32, ..Memory::default() };
    // SAFETY: both structures have the layout Windows expects, and say how big they are.
    unsafe {
        RtlGetVersion(&mut v);
        GlobalMemoryStatusEx(&mut m);
    }
    // Windows 11 still calls itself 10.
    let name = if v.major == 10 && v.build >= 22000 { 11 } else { v.major };
    format!("Windows {name} (build {}), {:.0} GB of memory", v.build, m.bytes[0] as f64 / (1u64 << 30) as f64)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_tally_tells_slow_frames_from_usual_ones() {
        let mut t = Tally::default();
        for i in 0..200 {
            t.add(if i == 77 { 100.0 } else { 10.0 }, &Stats { wait_ms: 6.0, gpu_ms: 5.0, ..Stats::default() });
        }
        let text = t.describe();
        assert!(text.starts_with("95.7 fps, slowest 1% 18.2 fps, longest frame 100.0 ms | GPU 5.00 ms"), "{text}");
    }
}
