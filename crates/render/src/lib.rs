//! Draws the city. The game hands over chunks of pieces and a point of view; everything else
//! about graphics stays in here.
//!
//! A frame: shadows -> hiding, if it is on -> scene (4x MSAA, HDR) -> glass -> ambient occlusion -> bloom -> air -> the page over it.
//! Styles without a sun or glass skip those steps.

#[cfg(test)]
mod clash;
mod cull;
mod gpu;
mod hands;
mod masonry;
mod meshes;
mod output;
mod page;
mod pool;
mod sculpt;
mod shadows;
mod styles;
mod targets;
#[cfg(test)]
mod tests;

pub use cull::Sifted;
pub use hands::{HandPose, Hands, SEAMS};
pub use meshes::{solid_shapes, Corner};

pub use gpu::{Fallible, Hardware};
pub use page::{wrapped, Align, Face, Page, DIM, GOLD, PALE};

use ash::vk;
use bytemuck::{Pod, Zeroable};
use cubit_world::power::Near;
use cubit_world::{ChunkGeometry, ChunkId, Piece, Shape, Style, TIERS};
use glam::{DVec3, Mat3, Mat4, Vec3};
use cull::{Cut, Hiding, With};
use gpu::{vk_err, whole, Buffer, Gpu, Image};
use gpu_allocator::MemoryLocation;
use hands::{HandModel, HandVertex};
use meshes::{Meshes, ShapeSet};
use output::{Output, Window};
use page::{Press, SHEET};
use pool::RangePool;
use raw_window_handle::{RawDisplayHandle, RawWindowHandle};
use std::collections::{HashMap, VecDeque};
use std::ops::Range;
use std::sync::Arc;
use styles::look;
use shadows::Shadows;
use targets::{Pipelines, Shadow, Targets, CASCADES, LAMP_LAYER, PUSH_STAGES};

const FRAMES: usize = 2;
/// Moments timed in every frame: the start, and the end of each stage.
const TICKS: u32 = STAGES.len() as u32 + 1;
/// Room for two styles at once, while one replaces the other.
const MAX_INSTANCES: u32 = 2_500_000;
const MAX_DRAWS: usize = 65_536;
/// Most geometry copied to the GPU in one frame, so that streaming cannot cause a hitch.
const UPLOAD_BYTES: usize = 4 << 20;
const NEAR: f32 = 0.05;
/// How many pieces can move, and how many small lights there can be at once.
pub const MOST_ACTORS: usize = 512;
pub const GLOWS: usize = 4;
/// The material of whatever gives light. See `props` in `cubit_world`.
const SHINES: u8 = 11;
/// Nothing that moves ever shrinks with its distance.
const NEVER_SHRINKS: f32 = 1.0e7;
/// The quads of a page. Its letters come after them.
const PAGE_BYTES: usize = page::MOST_QUADS * size_of::<page::Quad>();
/// Also written in shaders/common.glsl, with the reason.
const HAND_SCALE: f32 = 0.3;
/// Hands are seen through a longer lens than the city, or the wide view would stretch them.
const HAND_FOV: f32 = 0.96;
/// Beyond this distance a tier uses the far version of its shapes.
const FAR_SHAPES: [f32; TIERS.len()] = [1500.0, 700.0, 200.0];
/// Carved shapes choose piece by piece instead: how many times its own radius away each finer version ends.
const CARVED: [f32; 2] = [6.0, 30.0];

/// A light that shines one way, like a torch. Both are relative to the camera.
#[derive(Clone, Copy, Debug)]
pub struct Lamp {
    pub at: Vec3,
    pub aim: Vec3,
}

/// How wide the lamp's own view is, and how far it throws shadows. Both must cover what `lampOn` in
/// shadow.glsl lights.
const LAMP_VIEW: f32 = 1.34;
const LAMP_REACH: f32 = 260.0;

/// How much wider than it is a hand is drawn, for its longer lens. Whatever it holds has to be as well.
pub fn hand_width(fov_y: f32) -> f32 {
    (fov_y * 0.5).tan() / (HAND_FOV * 0.5).tan()
}

/// A small light without shadows. `at` is relative to the camera, and after `reach` metres there is
/// nothing left of it.
#[derive(Clone, Copy, Debug, Default)]
pub struct Glow {
    pub at: Vec3,
    pub reach: f32,
    pub color: Vec3,
}

/// A point of view.
#[derive(Clone, Copy, Debug)]
pub struct View<'a> {
    pub style: Style,
    pub position: DVec3,
    pub forward: Vec3,
    /// Vertical field of view in radians.
    pub fov_y: f32,
    pub time: f32,
    pub exposure: f32,
    /// The light you carry, if it is lit.
    pub lamp: Option<Lamp>,
    /// How the camera turns (radians per second around each axis) and moves (metres per second).
    pub turn: Vec3,
    pub velocity: Vec3,
    pub hands: Option<Hands>,
    /// 1 when the eyes are shut.
    pub closed: f32,
    /// How the districts around are doing.
    pub districts: Near,
    /// Whatever moves or can be taken, relative to the camera. Only as many as `MOST_ACTORS`.
    pub actors: &'a [Piece],
    pub glows: [Glow; GLOWS],
    /// How much of the colour red is gone.
    pub faded: f32,
}

/// What the stages timed in `Stats` are.
pub const STAGES: [&str; 8] = ["shadows", "hiding", "hands", "city", "occlusion", "haze", "glow", "finish"];

#[derive(Clone, Copy, Debug, Default)]
pub struct Stats {
    pub draws: usize,
    pub pieces: usize,
    pub triangles: usize,
    /// How many of these triangles are not for shadows, before anything is hidden.
    pub city: usize,
    /// What was left of them in a recent frame. `None` if nothing was hidden.
    pub sifted: Option<Sifted>,
    /// How many shadow maps had to be drawn again.
    pub shadows: usize,
    /// Time the GPU spent on a recent frame, in milliseconds. Zero if it cannot tell.
    pub gpu_ms: f32,
    /// The same, for each of `STAGES`.
    pub stages: [f32; STAGES.len()],
    /// Time spent waiting for the GPU or the screen before this frame could start, in milliseconds.
    pub wait_ms: f32,
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct Instance {
    pos: [f32; 3],
    half: [f32; 3],
    rot: [i16; 4],
    tag: u32,
}

/// Mirrors `Frame` in shaders/common.glsl.
#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct FrameData {
    view_proj: [f32; 16],
    right: [f32; 3],
    tan_x: f32,
    up: [f32; 3],
    tan_y: f32,
    forward: [f32; 3],
    near: f32,
    height: f32,
    inward: f32,
    across: f32,
    time: f32,
    size: [f32; 2],
    exposure: f32,
    lamp: f32,
    vertices: u64,
    instances: u64,
    draws: u64,
    hands: u64,
    sun: [f32; 3],
    has_sun: f32,
    shadow_texel: [f32; CASCADES],
    shadow_proj: [[f32; 16]; CASCADES],
    turn: [f32; 3],
    velocity: [f32; 3],
    closed: f32,
    seam_state: [[f32; 2]; SEAMS],
    seams: [[[f32; 4]; 24]; SEAMS],
    lamp_at: [f32; 3],
    lamp_aim: [f32; 3],
    lamp_proj: [f32; 16],
    /// Keeps the size a multiple of eight, too.
    phase: [f32; 3],
    batches: u64,
    visible: u64,
    districts: [[f32; 4]; cubit_world::power::NEAR],
    first_district: f32,
    worn: f32,
    /// Where each is and how far it reaches, and then its colour.
    glows: [[[f32; 4]; 2]; GLOWS],
    faded: f32,
    /// Keeps the size a multiple of eight.
    spare: f32,
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct DrawData {
    origin: [f32; 3],
    radius: f32,
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct Indirect {
    index_count: u32,
    instance_count: u32,
    first_index: u32,
    vertex_offset: i32,
    first_instance: u32,
}

/// What one frame in flight owns.
struct Frame {
    pool: vk::CommandPool,
    cmd: vk::CommandBuffer,
    done: vk::Fence,
    acquired: vk::Semaphore,
    data: Buffer,
    draws: Buffer,
    indirect: Buffer,
    staging: Buffer,
    hands: Buffer,
    /// The quads of the page, then its letters, and which version of them.
    page: Buffer,
    printed: u64,
    timer: vk::QueryPool,
    timed: bool,
}

/// Consecutive entries in a frame's draw list.
type DrawRange = Range<u32>;

/// Everything one frame draws, by pass.
struct DrawList {
    opaque: DrawRange,
    glass: DrawRange,
    /// The same two in batches, if hiding is on. Then these are drawn.
    cut: Option<Cut>,
    /// The shadow maps to draw again.
    shadows: Vec<(usize, DrawRange)>,
}

struct Loaded {
    origin: DVec3,
    start: u32,
    len: u32,
    ranges: [Range<u32>; Shape::COUNT],
    min: Vec3,
    max: Vec3,
    /// The same as on the GPU, for looking at pieces one by one.
    pieces: Arc<[Instance]>,
    /// False until its instances have reached the GPU.
    ready: bool,
}

/// A chunk on its way to the GPU.
type Waiting = ((Style, ChunkId), Arc<[Instance]>);

/// The pieces of a range that are worth drawing, as runs of neighbours. `keep` gets the middle of a
/// piece and a radius around all of it. Each run is a draw of its own, so small gaps are bridged:
/// drawing a few pieces nobody sees costs less.
fn runs(pieces: &[Instance], range: Range<u32>, keep: impl FnMut(Vec3, f32) -> bool) -> Vec<Range<u32>> {
    runs_over(4, pieces, range, keep)
}

/// The same without the others in between, for what would otherwise be drawn twice.
fn exact_runs(pieces: &[Instance], range: Range<u32>, keep: impl FnMut(Vec3, f32) -> bool) -> Vec<Range<u32>> {
    runs_over(0, pieces, range, keep)
}

fn runs_over(gap: u32, pieces: &[Instance], range: Range<u32>, mut keep: impl FnMut(Vec3, f32) -> bool) -> Vec<Range<u32>> {
    let mut out: Vec<Range<u32>> = Vec::new();
    for i in range {
        let p = &pieces[i as usize];
        // Shapes may reach a little over the edge of their box.
        if !keep(p.pos.into(), Vec3::from(p.half).length() * 1.002) {
            continue;
        }
        match out.last_mut() {
            Some(last) if i - last.end <= gap => last.end = i + 1,
            _ => out.push(i..i + 1),
        }
    }
    out
}

pub struct Renderer {
    // Taken only in `drop`.
    targets: Option<Targets>,
    pipelines: Pipelines,
    output: Option<Output>,
    /// Where the moving pieces of each frame in flight are kept among all the others.
    actors: u32,
    /// Made when it is first switched on.
    hiding: Option<Hiding>,
    hides: bool,
    frames: Vec<Frame>,
    count: u64,
    vertices: Option<Buffer>,
    indices: Option<Buffer>,
    instances: Option<Buffer>,
    shadow: Option<Shadow>,
    shadows: Shadows,
    /// What has reached the GPU since the last frame.
    arrived: Vec<(Style, ChunkId)>,
    /// In the order of `Style::ALL`, like the two below.
    shapes: Vec<ShapeSet>,
    suns: Vec<Option<Vec3>>,
    glass: Vec<&'static [Shape]>,
    press: Press,
    hands: HandModel,
    hand_indices: Range<u32>,
    pool: RangePool,
    chunks: HashMap<(Style, ChunkId), Loaded>,
    uploads: VecDeque<Waiting>,
    /// Ranges the GPU may still be reading, with the frame they were given up in.
    retired: Vec<(u64, u32, u32)>,
    wanted: vk::Extent2D,
    /// How large the picture is drawn, as a share of the window.
    share: f32,
    stale: bool,
    warned_full: bool,
    warned_draws: bool,
    crowded: bool,
    timing: Stats,
    /// How long it took to hand over the last frame, which some drivers use for waiting.
    showing: f32,
    pub stats: Stats,
    gpu: Gpu,
}

impl Instance {
    fn new(p: &Piece) -> Instance {
        Instance {
            pos: p.pos.into(),
            half: p.half.into(),
            rot: p.rot.to_array().map(|v| (v * 32767.0).round() as i16),
            tag: p.shape.0 as u32 | (p.material as u32) << 8 | (p.seed as u32) << 16,
        }
    }
}

impl Renderer {
    /// Draws to a window. The handles must stay valid for as long as the renderer lives.
    pub fn for_window(display: RawDisplayHandle, window: RawWindowHandle, width: u32, height: u32) -> Fallible<Self> {
        let gpu = Gpu::new(Some((display, window)))?;
        let output = Output::Window(Window::new(&gpu)?);
        Self::new(gpu, output, vk::Extent2D { width, height })
    }

    /// Draws to memory, with no window system at all.
    pub fn offscreen(width: u32, height: u32) -> Fallible<Self> {
        let mut gpu = Gpu::new(None)?;
        let extent = vk::Extent2D { width, height };
        let output = Output::offscreen(&mut gpu, extent)?;
        Self::new(gpu, output, extent)
    }

    fn new(mut gpu: Gpu, output: Output, wanted: vk::Extent2D) -> Fallible<Self> {
        use vk::BufferUsageFlags as U;
        let pipelines = Pipelines::new(&gpu, output.format())?;
        let shadow = Shadow::new(&mut gpu)?;
        let mut meshes = Meshes::default();
        let common = meshes.common();
        let (mut shapes, mut suns, mut glass) = (Vec::new(), Vec::new(), Vec::new());
        for style in Style::ALL {
            let look = look(style);
            let mut set = common.clone();
            (look.shapes)(&mut meshes, &mut set);
            shapes.push(set);
            suns.push(look.sun.map(Vec3::normalize));
            glass.push(look.glass.map_or(&[][..], |g| g.shapes));
        }

        let hands = HandModel::new();
        let start = meshes.indices.len() as u32;
        meshes.indices.extend(&hands.indices);
        let hand_indices = start..meshes.indices.len() as u32;

        // Small and read every frame, but never written again.
        let bytes: &[u8] = bytemuck::cast_slice(&meshes.vertices);
        let mut vertices = gpu.buffer("vertices", bytes.len() as u64, U::STORAGE_BUFFER, MemoryLocation::CpuToGpu)?;
        vertices.mapped()[..bytes.len()].copy_from_slice(bytes);
        let bytes: &[u8] = bytemuck::cast_slice(&meshes.indices);
        let mut indices = gpu.buffer("indices", bytes.len() as u64, U::INDEX_BUFFER, MemoryLocation::CpuToGpu)?;
        indices.mapped()[..bytes.len()].copy_from_slice(bytes);

        let instances = gpu.buffer(
            "instances",
            MAX_INSTANCES as u64 * size_of::<Instance>() as u64,
            U::STORAGE_BUFFER | U::TRANSFER_DST,
            MemoryLocation::GpuOnly,
        )?;

        let mut frames = Vec::new();
        for _ in 0..FRAMES {
            // SAFETY: plain object creation.
            let (pool, cmd, done, acquired, timer) = unsafe {
                let d = &gpu.device;
                let pool = d
                    .create_command_pool(&vk::CommandPoolCreateInfo::default().queue_family_index(gpu.family), None)
                    .map_err(vk_err("command pool"))?;
                let cmd = d
                    .allocate_command_buffers(
                        &vk::CommandBufferAllocateInfo::default().command_pool(pool).command_buffer_count(1),
                    )
                    .map_err(vk_err("command buffer"))?[0];
                let done = d
                    .create_fence(&vk::FenceCreateInfo::default().flags(vk::FenceCreateFlags::SIGNALED), None)
                    .map_err(vk_err("fence"))?;
                let acquired = d.create_semaphore(&Default::default(), None).map_err(vk_err("semaphore"))?;
                let info = vk::QueryPoolCreateInfo::default().query_type(vk::QueryType::TIMESTAMP).query_count(TICKS);
                (pool, cmd, done, acquired, d.create_query_pool(&info, None).map_err(vk_err("timer"))?)
            };
            let host = MemoryLocation::CpuToGpu;
            frames.push(Frame {
                pool,
                cmd,
                done,
                acquired,
                data: gpu.buffer("frame data", size_of::<FrameData>() as u64, U::STORAGE_BUFFER, host)?,
                draws: gpu.buffer("draws", (MAX_DRAWS * size_of::<DrawData>()) as u64, U::STORAGE_BUFFER, host)?,
                indirect: gpu.buffer("indirect", (MAX_DRAWS * size_of::<Indirect>()) as u64, U::INDIRECT_BUFFER, host)?,
                staging: gpu.buffer("staging", (UPLOAD_BYTES + MOST_ACTORS * size_of::<Instance>()) as u64, U::TRANSFER_SRC, host)?,
                hands: gpu.buffer("hands", (hands.len() * size_of::<HandVertex>()) as u64, U::STORAGE_BUFFER, host)?,
                page: gpu.buffer("page", (PAGE_BYTES + SHEET * SHEET) as u64, U::STORAGE_BUFFER, host)?,
                printed: 0,
                timer,
                timed: false,
            });
        }

        let mut pool = RangePool::new(MAX_INSTANCES);
        let actors = pool.alloc((FRAMES * MOST_ACTORS) as u32).expect("it is empty");
        Ok(Renderer {
            targets: None,
            actors,
            pipelines,
            output: Some(output),
            hiding: None,
            hides: false,
            frames,
            count: 0,
            vertices: Some(vertices),
            indices: Some(indices),
            instances: Some(instances),
            shadow: Some(shadow),
            shadows: Shadows::new(),
            arrived: Vec::new(),
            shapes,
            suns,
            glass,
            press: Press::new(),
            hands,
            hand_indices,
            pool,
            chunks: HashMap::new(),
            uploads: VecDeque::new(),
            retired: Vec::new(),
            wanted,
            share: 1.0,
            stale: true,
            warned_full: false,
            warned_draws: false,
            crowded: false,
            timing: Stats::default(),
            showing: 0.0,
            stats: Stats::default(),
            gpu,
        })
    }

    pub fn device_name(&self) -> &str {
        &self.gpu.hardware.name
    }

    pub fn hardware(&self) -> &Hardware {
        &self.gpu.hardware
    }

    /// Whether frames wait for the screen. Without that they come as fast as they can, for measuring.
    pub fn set_paced(&mut self, paced: bool) {
        if let Some(Output::Window(w)) = &mut self.output {
            self.stale |= w.paced != paced;
            w.paced = paced;
        }
    }

    /// How large the picture is drawn, as a share of the window on each side. It is stretched to fit.
    pub fn set_resolution(&mut self, share: f32) {
        self.stale |= self.share != share;
        self.share = share;
    }

    /// Whether to leave out what is behind walls. It changes how long a picture takes, and never what
    /// is in it. If the graphics card cannot do it, this says why, and it stays off.
    pub fn set_hiding(&mut self, on: bool) -> Fallible<()> {
        if on && self.hiding.is_none() {
            self.hiding = Some(Hiding::new(&mut self.gpu, &self.pipelines)?);
        }
        self.stale |= self.hides != on;
        self.hides = on;
        Ok(())
    }

    /// Whether it is on. Frames with more in view than it has room for hide nothing even so, and
    /// have no `Stats::sifted`.
    pub fn is_hiding(&self) -> bool {
        self.hides
    }

    /// The size of the window, and how pictures reach the screen.
    pub fn screen(&self) -> (u32, u32, String) {
        let Some(output) = &self.output else { return (0, 0, String::new()) };
        let mode = match output {
            Output::Window(w) => format!("{:?}", w.mode),
            Output::Offscreen { .. } => "no window".into(),
        };
        (output.extent().width, output.extent().height, mode)
    }

    /// Graphics memory in use, in MB.
    pub fn memory(&self) -> u64 {
        self.gpu.allocator.generate_report().total_allocated_bytes >> 20
    }

    pub fn resize(&mut self, width: u32, height: u32) {
        self.wanted = vk::Extent2D { width, height };
        self.stale = true;
    }

    /// True if some of the city had to be left out for lack of room.
    pub fn is_full(&self) -> bool {
        self.warned_full || self.warned_draws
    }

    /// True if there was once more in view than hiding has room for. Those frames hide nothing.
    pub fn is_crowded(&self) -> bool {
        self.crowded
    }

    /// True once everything handed over has reached the GPU.
    pub fn is_settled(&self) -> bool {
        self.uploads.is_empty()
    }

    /// False if there was no room, in which case the chunk can be offered again later.
    pub fn add_chunk(&mut self, style: Style, id: ChunkId, geometry: &ChunkGeometry) -> bool {
        self.remove_chunk(style, id);
        let len = geometry.pieces.len() as u32;
        if len == 0 {
            return true;
        }
        assert!(len as usize * size_of::<Instance>() <= UPLOAD_BYTES, "{id:?} is too detailed to upload");
        let Some(start) = self.pool.alloc(len) else {
            if !self.warned_full {
                eprintln!("The instance buffer is full; some of the city will be missing.");
                self.warned_full = true;
            }
            return false;
        };
        let packed: Arc<[Instance]> = geometry
            .pieces
            .iter()
            .map(Instance::new)
            .collect();
        self.uploads.push_back(((style, id), packed.clone()));
        self.chunks.insert(
            (style, id),
            Loaded {
                origin: id.origin(),
                start,
                len,
                ranges: geometry.ranges.clone(),
                min: geometry.min,
                max: geometry.max,
                pieces: packed,
                ready: false,
            },
        );
        true
    }

    /// Puts a new version of a chunk in the place of the old one, without a frame in which it is
    /// missing. False if there was no room, in which case the old one stays.
    pub fn replace_chunk(&mut self, style: Style, id: ChunkId, geometry: &ChunkGeometry) -> bool {
        let key = (style, id);
        let old = self.chunks.remove(&key);
        // Still waiting, it would be written over the new one, or over its neighbour.
        let waiting = self.uploads.iter().position(|(u, _)| *u == key).and_then(|i| self.uploads.remove(i));
        if !self.add_chunk(style, id, geometry) {
            self.chunks.extend(old.map(|c| (key, c)));
            self.uploads.extend(waiting);
            return false;
        }
        // It goes first, so that it is there before the next picture is drawn.
        if let Some(i) = self.uploads.iter().position(|(u, _)| *u == key) {
            let new = self.uploads.remove(i).unwrap();
            self.uploads.push_front(new);
        }
        if let Some(old) = old {
            if let Some(new) = self.chunks.get_mut(&key) {
                // What is gone has to leave its shadow maps too, so the bounds still hold it.
                (new.min, new.max) = (new.min.min(old.min), new.max.max(old.max));
            }
            self.retired.push((self.count, old.start, old.len));
        }
        true
    }

    /// Forgets everything belonging to a style.
    pub fn clear_style(&mut self, style: Style) {
        let ids: Vec<_> = self.chunks.keys().filter(|(s, _)| *s == style).map(|(_, id)| *id).collect();
        for id in ids {
            self.remove_chunk(style, id);
        }
    }

    pub fn remove_chunk(&mut self, style: Style, id: ChunkId) {
        if let Some(c) = self.chunks.remove(&(style, id)) {
            if !c.ready {
                self.uploads.retain(|(u, _)| *u != (style, id));
            }
            self.retired.push((self.count, c.start, c.len));
        }
    }

    /// Draws one frame, with a page laid over it. Does nothing while the window has no area.
    pub fn render(&mut self, view: &View, page: &Page) -> Fallible<()> {
        if self.stale && !self.rebuild()? {
            return Ok(());
        }
        let slot = (self.count % FRAMES as u64) as usize;
        let d = self.gpu.device.clone();
        // SAFETY: this frame's fence has been waited on, so nothing it owns is in use, and
        // `record` only refers to resources that live until the next `wait_idle`.
        unsafe {
            let f = &self.frames[slot];
            let (cmd, done, acquired) = (f.cmd, f.done, f.acquired);
            let waiting = std::time::Instant::now();
            d.wait_for_fences(&[done], true, u64::MAX).map_err(vk_err("waiting for the GPU"))?;
            if f.timed {
                let mut ticks = [0u64; TICKS as usize];
                if d.get_query_pool_results(f.timer, 0, &mut ticks, vk::QueryResultFlags::TYPE_64).is_ok() {
                    let ms = |a: u64, b: u64| b.wrapping_sub(a) as f32 * self.gpu.tick * 1e-6;
                    self.timing.gpu_ms = ms(ticks[0], ticks[STAGES.len()]);
                    self.timing.stages = std::array::from_fn(|i| ms(ticks[i], ticks[i + 1]));
                }
            }
            self.timing.sifted = self.hiding.as_mut().filter(|_| self.hides).and_then(|h| h.result(slot));

            let mut index = 0;
            if let Some(Output::Window(w)) = &self.output {
                match w.swap_fn.acquire_next_image(w.swapchain, u64::MAX, acquired, vk::Fence::null()) {
                    Ok((i, suboptimal)) => {
                        index = i;
                        self.stale |= suboptimal;
                    }
                    Err(vk::Result::ERROR_OUT_OF_DATE_KHR) => {
                        self.stale = true;
                        return Ok(());
                    }
                    Err(e) => return Err(format!("getting the next frame: {e}")),
                }
            }
            self.timing.wait_ms = waiting.elapsed().as_secs_f32() * 1e3 + self.showing;
            d.reset_fences(&[done]).map_err(vk_err("fence"))?;

            let count = self.count;
            let pool = &mut self.pool;
            self.retired.retain(|&(when, start, len)| {
                let busy = when + FRAMES as u64 > count;
                if !busy {
                    pool.release(start, len);
                }
                busy
            });

            d.reset_command_pool(self.frames[slot].pool, Default::default()).map_err(vk_err("commands"))?;
            let begin = vk::CommandBufferBeginInfo::default().flags(vk::CommandBufferUsageFlags::ONE_TIME_SUBMIT);
            d.begin_command_buffer(cmd, &begin).map_err(vk_err("commands"))?;
            let timer = self.frames[slot].timer;
            let timed = self.gpu.tick > 0.0;
            if timed {
                d.cmd_reset_query_pool(cmd, timer, 0, TICKS);
                // Starts once the frame before has finished, or its work would be counted here too.
                d.cmd_write_timestamp2(cmd, vk::PipelineStageFlags2::ALL_COMMANDS, timer, 0);
            }
            self.upload(cmd, slot, view.actors);
            let draws = self.prepare(view, slot);
            let quads = self.print(page, slot);
            self.record(cmd, slot, index as usize, view, &draws, quads);
            self.frames[slot].timed = timed;
            d.end_command_buffer(cmd).map_err(vk_err("commands"))?;

            let cmds = [vk::CommandBufferSubmitInfo::default().command_buffer(cmd)];
            let submit = vk::SubmitInfo2::default().command_buffer_infos(&cmds);
            if let Some(Output::Window(w)) = &self.output {
                let finished = w.finished[index as usize];
                let wait = [vk::SemaphoreSubmitInfo::default()
                    .semaphore(acquired)
                    .stage_mask(vk::PipelineStageFlags2::COLOR_ATTACHMENT_OUTPUT)];
                let signal = [vk::SemaphoreSubmitInfo::default()
                    .semaphore(finished)
                    .stage_mask(vk::PipelineStageFlags2::ALL_COMMANDS)];
                let submit = submit.wait_semaphore_infos(&wait).signal_semaphore_infos(&signal);
                d.queue_submit2(self.gpu.queue, &[submit], done).map_err(vk_err("submitting work"))?;
                let showing = std::time::Instant::now();
                let present = w.swap_fn.queue_present(
                    self.gpu.queue,
                    &vk::PresentInfoKHR::default()
                        .wait_semaphores(&[finished])
                        .swapchains(&[w.swapchain])
                        .image_indices(&[index]),
                );
                self.showing = showing.elapsed().as_secs_f32() * 1e3;
                match present {
                    Ok(suboptimal) => self.stale |= suboptimal,
                    Err(vk::Result::ERROR_OUT_OF_DATE_KHR) => self.stale = true,
                    Err(e) => return Err(format!("showing a frame: {e}")),
                }
            } else {
                d.queue_submit2(self.gpu.queue, &[submit], done).map_err(vk_err("submitting work"))?;
            }
        }
        self.count += 1;
        Ok(())
    }

    /// The last offscreen frame as tightly packed RGBA. `None` when drawing to a window.
    pub fn capture(&mut self) -> Option<Vec<u8>> {
        self.gpu.wait_idle();
        let last = (self.count.wrapping_sub(1) % FRAMES as u64) as usize;
        self.stats.sifted = self.hiding.as_mut().filter(|_| self.hides).and_then(|h| h.result(last));
        match self.output.as_mut()? {
            Output::Offscreen { image, readback } => {
                let len = (image.extent.width * image.extent.height * 4) as usize;
                Some(readback.mapped()[..len].to_vec())
            }
            Output::Window(_) => None,
        }
    }

    fn rebuild(&mut self) -> Fallible<bool> {
        self.gpu.wait_idle();
        let output = self.output.as_mut().unwrap();
        if let Output::Window(w) = output {
            if !w.rebuild(&self.gpu, self.wanted)? {
                return Ok(false);
            }
        }
        let (window, format) = (output.extent(), output.format());
        let small = |side: u32| ((side as f32 * self.share).round() as u32).clamp(1, side);
        let extent = vk::Extent2D { width: small(window.width), height: small(window.height) };
        let stretched = (extent != window).then_some(format);
        let fits = |t: &Targets| t.extent == extent && t.picture.is_some() == stretched.is_some() && t.readable == self.hides;
        if !self.targets.as_ref().is_some_and(fits) {
            if let Some(h) = &mut self.hiding {
                h.let_go(&mut self.gpu);
            }
            if let Some(old) = self.targets.take() {
                old.destroy(&mut self.gpu);
            }
            let shadow = self.shadow.as_ref().unwrap();
            let targets = Targets::new(&mut self.gpu, &self.pipelines, shadow, extent, stretched, self.hides)?;
            if let (Some(h), true) = (&mut self.hiding, self.hides) {
                h.fit(&mut self.gpu, &targets)?;
            }
            self.targets = Some(targets);
        }
        self.stale = false;
        Ok(true)
    }

    unsafe fn upload(&mut self, cmd: vk::CommandBuffer, slot: usize, actors: &[Piece]) {
        let mut used = 0;
        let mut copies = Vec::new();
        while let Some((id, data)) = self.uploads.front() {
            let bytes: &[u8] = bytemuck::cast_slice(data);
            if used + bytes.len() > UPLOAD_BYTES {
                break;
            }
            self.frames[slot].staging.mapped()[used..used + bytes.len()].copy_from_slice(bytes);
            let chunk = self.chunks.get_mut(id).expect("queued chunks are loaded");
            chunk.ready = true;
            self.arrived.push(*id);
            copies.push(vk::BufferCopy {
                src_offset: used as u64,
                dst_offset: chunk.start as u64 * size_of::<Instance>() as u64,
                size: bytes.len() as u64,
            });
            used += bytes.len();
            self.uploads.pop_front();
        }
        if !actors.is_empty() {
            let moving: Vec<Instance> = actors.iter().take(MOST_ACTORS).map(Instance::new).collect();
            let bytes: &[u8] = bytemuck::cast_slice(&moving);
            self.frames[slot].staging.mapped()[UPLOAD_BYTES..UPLOAD_BYTES + bytes.len()].copy_from_slice(bytes);
            copies.push(vk::BufferCopy {
                src_offset: UPLOAD_BYTES as u64,
                dst_offset: (self.actors as usize + slot * MOST_ACTORS) as u64 * size_of::<Instance>() as u64,
                size: bytes.len() as u64,
            });
        }
        if copies.is_empty() {
            return;
        }
        let d = &self.gpu.device;
        let instances = self.instances.as_ref().unwrap().raw;
        d.cmd_copy_buffer(cmd, self.frames[slot].staging.raw, instances, &copies);
        let barrier = [vk::MemoryBarrier2::default()
            .src_stage_mask(vk::PipelineStageFlags2::COPY)
            .src_access_mask(vk::AccessFlags2::TRANSFER_WRITE)
            .dst_stage_mask(vk::PipelineStageFlags2::VERTEX_SHADER | vk::PipelineStageFlags2::COMPUTE_SHADER)
            .dst_access_mask(vk::AccessFlags2::SHADER_STORAGE_READ)];
        d.cmd_pipeline_barrier2(cmd, &vk::DependencyInfo::default().memory_barriers(&barrier));
    }

    /// Writes down what this frame's page looks like, and returns how many quads that is.
    fn print(&mut self, page: &Page, slot: usize) -> u32 {
        let quads = self.press.print(page);
        let f = &mut self.frames[slot];
        let bytes: &[u8] = bytemuck::cast_slice(&quads);
        f.page.mapped()[..bytes.len()].copy_from_slice(bytes);
        if f.printed != self.press.version {
            f.printed = self.press.version;
            f.page.mapped()[PAGE_BYTES..PAGE_BYTES + SHEET * SHEET].copy_from_slice(&self.press.sheet);
        }
        quads.len() as u32
    }

    /// Chooses what each pass draws and writes this frame's data.
    fn prepare(&mut self, view: &View, slot: usize) -> DrawList {
        let extent = self.targets.as_ref().unwrap().extent;
        let aspect = extent.width as f32 / extent.height as f32;
        let tan_y = (view.fov_y * 0.5).tan();
        let tan_x = tan_y * aspect;
        let forward = view.forward.normalize();
        let right = forward.cross(Vec3::Y).normalize();
        let up = right.cross(forward);
        let style = view.style as usize;

        struct Near<'a> {
            distance: f32,
            origin: Vec3,
            mid: Vec3,
            half: Vec3,
            id: ChunkId,
            tier: usize,
            chunk: &'a Loaded,
        }
        let mut near: Vec<Near> = self
            .chunks
            .iter()
            .filter(|((s, _), c)| *s == view.style && c.ready)
            .filter_map(|((_, id), chunk)| {
                // The one place where world positions become f32: after subtracting the camera.
                let origin = (chunk.origin - view.position).as_vec3();
                let (lo, hi) = (origin + chunk.min, origin + chunk.max);
                let distance = Vec3::ZERO.clamp(lo, hi).length();
                let tier = id.tier as usize;
                let (mid, half) = ((lo + hi) * 0.5, (hi - lo) * 0.5);
                (distance < TIERS[tier].radius as f32).then_some(Near { distance, origin, mid, half, id: *id, tier, chunk })
            })
            .collect();
        // Nearest first, so that hidden surfaces are rejected before they are shaded. Ties always fall
        // the same way, or pixels where two pieces touch would blink whenever something loads.
        let order = |n: &Near| (n.id.tier, n.id.coord.to_array());
        near.sort_by(|a, b| a.distance.total_cmp(&b.distance).then_with(|| order(a).cmp(&order(b))));

        let (shapes, glass) = (&self.shapes[style], self.glass[style]);
        let mut draws: Vec<DrawData> = Vec::new();
        let mut indirect: Vec<Indirect> = Vec::new();
        let mut stats = self.timing;
        let mut full = false;
        // With `each`, pieces are looked at one by one. That pays where a view is much smaller than a chunk.
        type Each<'a> = Option<&'a dyn Fn(Vec3, f32) -> bool>;
        let first_actor = self.actors + (slot * MOST_ACTORS) as u32;
        let mut pass = |seen: &dyn Fn(&Near) -> bool, each: Each, wanted: &dyn Fn(usize) -> bool, far: bool, slack: f32, moving: bool| -> DrawRange {
            let start = draws.len() as u32;
            for (i, p) in view.actors.iter().take(MOST_ACTORS).enumerate().filter(|_| moving) {
                // What shines throws no shadow.
                if each.is_some() && p.material & 15 == SHINES {
                    continue;
                }
                let (shape, away, radius) = (p.shape.0 as usize, p.pos.length(), p.half.length());
                let mesh = match CARVED.iter().filter(|c| away > radius * **c).count() {
                    0 if shapes.is_carved(shape) => &shapes.close[shape],
                    0 | 1 => &shapes.near[shape],
                    _ => &shapes.far[shape],
                };
                draws.push(DrawData { origin: [0.0; 3], radius: NEVER_SHRINKS });
                let (index_count, first_index) = (mesh.len() as u32, mesh.start);
                indirect.push(Indirect { index_count, instance_count: 1, first_index, vertex_offset: 0, first_instance: first_actor + i as u32 });
                stats.pieces += 1;
                stats.triangles += mesh.len() / 3;
            }
            // Pieces begin to shrink at 0.8 of this. See scene.vert.
            let radius = |tier: usize| TIERS[tier].radius as f32 - slack / 0.8;
            for n in near.iter().filter(|n| seen(n)) {
                let meshes = if far || n.distance > FAR_SHAPES[n.tier] { &shapes.far } else { &shapes.near };
                // What is carved has one more version, and looks for itself how far away it is.
                let level = |mid: Vec3, radius: f32| CARVED.iter().filter(|c| mid.length() > radius * **c).count();
                for (shape, range) in n.chunk.ranges.iter().enumerate() {
                    if range.is_empty() || !wanted(shape) {
                        continue;
                    }
                    let pieces = &n.chunk.pieces;
                    let shown = |mid: Vec3, radius: f32| each.is_none_or(|keep| keep(mid, radius));
                    let parts: Vec<(&Range<u32>, Range<u32>)> = if !far && shapes.is_carved(shape) {
                        let levels = [&shapes.close[shape], &shapes.near[shape], &shapes.far[shape]].into_iter().enumerate();
                        let own = |(i, mesh)| {
                            let here = |mid: Vec3, radius: f32| level(n.origin + mid, radius) == i && shown(n.origin + mid, radius);
                            exact_runs(pieces, range.clone(), here).into_iter().map(move |r| (mesh, r))
                        };
                        levels.flat_map(own).collect()
                    } else if each.is_some() {
                        let here = |mid: Vec3, radius: f32| shown(n.origin + mid, radius);
                        runs(pieces, range.clone(), here).into_iter().map(|r| (&meshes[shape], r)).collect()
                    } else {
                        vec![(&meshes[shape], range.clone())]
                    };
                    for (mesh, range) in parts {
                        if draws.len() == MAX_DRAWS {
                            full = true;
                            break;
                        }
                        draws.push(DrawData { origin: n.origin.into(), radius: radius(n.tier) });
                        indirect.push(Indirect {
                            index_count: mesh.len() as u32,
                            instance_count: range.len() as u32,
                            first_index: mesh.start,
                            vertex_offset: 0,
                            first_instance: n.chunk.start + range.start,
                        });
                        stats.pieces += range.len();
                        stats.triangles += range.len() * mesh.len() / 3;
                    }
                }
            }
            start..draws.len() as u32
        };

        // Inward-facing planes of the view. They all pass through the camera, which is the origin.
        let planes = [forward * tan_x - right, forward * tan_x + right, forward * tan_y - up, forward * tan_y + up];
        let in_view = |n: &Near| planes.iter().all(|p| n.mid.dot(*p) + n.half.dot(p.abs()) > 0.0);
        let is_glass = |shape: usize| glass.iter().any(|g| g.0 as usize == shape);
        let mut list = DrawList {
            opaque: pass(&in_view, None, &|s| !is_glass(s), false, 0.0, true),
            glass: pass(&in_view, None, &is_glass, false, 0.0, false),
            cut: None,
            shadows: Vec::new(),
        };
        let city = list.glass.end as usize;

        let sun = self.suns[style];
        if let Some(sun) = sun {
            // Details are smaller than a texel in the wide maps.
            let fits = |n: &Near, i: usize| n.tier + i < CASCADES;
            self.shadows.follow(view.style, sun, view.position);
            for n in near.iter().filter(|n| self.arrived.contains(&(view.style, n.id))) {
                (0..CASCADES).filter(|i| fits(n, *i)).for_each(|i| self.shadows.change(i, n.mid, n.half));
            }
            for i in self.shadows.choose(forward).into_iter().enumerate().filter_map(|(i, chosen)| chosen.then_some(i)) {
                let in_light = |n: &Near| fits(n, i) && self.shadows.covers(i, n.mid, n.half);
                let each = |mid: Vec3, radius: f32| self.shadows.covers(i, mid, Vec3::splat(radius));
                // The wide maps cover nearly all of every chunk.
                let each: Each = if i < 2 { Some(&each) } else { None };
                // Glass casts no shadow.
                let range = pass(&in_light, each, &|s| !is_glass(s), i > 0, shadows::slack(i), false);
                list.shadows.push((i, range));
            }
        } else {
            self.shadows.clear();
        }
        // The lamp moves with you, so its map is new in every frame. Without a lamp it is only wiped.
        let mut lamp_proj = Mat4::IDENTITY;
        if sun.is_some() && view.lamp.is_none() {
            list.shadows.push((LAMP_LAYER, 0..0));
        }
        if let (Some(lamp), Some(_)) = (view.lamp, sun) {
            let over = if lamp.aim.y.abs() > 0.99 { Vec3::X } else { Vec3::Y };
            lamp_proj = Mat4::perspective_rh(LAMP_VIEW, 1.0, 0.1, LAMP_REACH) * Mat4::look_to_rh(lamp.at, lamp.aim, over);
            let (side, tan) = (lamp.aim.cross(over).normalize(), (LAMP_VIEW * 0.5).tan());
            let top = side.cross(lamp.aim);
            let planes = [lamp.aim * tan - side, lamp.aim * tan + side, lamp.aim * tan - top, lamp.aim * tan + top];
            let in_light = |n: &Near| {
                n.distance < LAMP_REACH && planes.iter().all(|p| (n.mid - lamp.at).dot(*p) + n.half.dot(p.abs()) > 0.0)
            };
            // The planes are not of length 1, but all of the same length.
            let long = planes[0].length();
            let each = |mid: Vec3, radius: f32| {
                let mid = mid - lamp.at;
                mid.length() - radius < LAMP_REACH && planes.iter().all(|p| mid.dot(*p) + radius * long > 0.0)
            };
            let range = pass(&in_light, Some(&each), &|s| !is_glass(s), false, 0.0, true);
            list.shadows.push((LAMP_LAYER, range));
        }
        self.arrived.clear();
        if full && !self.warned_draws {
            eprintln!("More to draw than fits in one frame; some of it will be missing.");
            self.warned_draws = true;
        }
        stats.shadows = list.shadows.iter().filter(|s| s.0 != LAMP_LAYER).count();
        stats.draws = draws.len();
        stats.city = indirect[..city].iter().map(|i| (i.instance_count * (i.index_count / 3)) as usize).sum();
        self.stats = stats;
        if let Some(h) = &mut self.hiding {
            let blocks = [&shapes.near, &shapes.far].map(|s| s[Shape::BLOCK.0 as usize].start);
            if self.hides {
                list.cut = h.prepare(slot, &draws, &indirect, (&list.opaque, &list.glass), |i| blocks.contains(&i.first_index));
                self.crowded |= list.cut.is_none();
            }
            if list.cut.is_none() {
                h.skip(slot);
            }
        }

        let projection = Mat4::perspective_infinite_reverse_rh(view.fov_y, aspect, NEAR);
        let f = &mut self.frames[slot];
        if let Some(hands) = &view.hands {
            let wide = hand_width(view.fov_y);
            let place = |p: Vec3| (right * p.x * wide + up * p.y * wide - forward * p.z) * HAND_SCALE;
            let out = bytemuck::cast_slice_mut(&mut f.hands.mapped()[..self.hands.len() * size_of::<HandVertex>()]);
            self.hands.pose(hands, out, place, Mat3::from_cols(right, up, -forward));
        }
        let shade = cubit_world::city::shade(view.position);
        // Without hiding nobody looks there, but it should still be somewhere.
        let [batches, visible] = self.hiding.as_ref().map_or([f.draws.address; 2], |h| h.addresses(slot));
        let data = FrameData {
            phase: shade.phase,
            districts: view.districts.all,
            first_district: view.districts.first as f32,
            worn: view.districts.worn as u8 as f32,
            view_proj: (projection * Mat4::look_to_rh(Vec3::ZERO, forward, up)).to_cols_array(),
            right: right.into(),
            tan_x,
            up: up.into(),
            tan_y,
            forward: forward.into(),
            near: NEAR,
            height: shade.height,
            inward: shade.inward,
            across: shade.across,
            time: view.time,
            size: [extent.width as f32, extent.height as f32],
            exposure: view.exposure,
            lamp: view.lamp.is_some() as u32 as f32,
            vertices: self.vertices.as_ref().unwrap().address,
            instances: self.instances.as_ref().unwrap().address,
            draws: f.draws.address,
            hands: f.hands.address,
            sun: sun.unwrap_or(Vec3::Y).into(),
            has_sun: sun.is_some() as u32 as f32,
            shadow_texel: std::array::from_fn(shadows::texel),
            shadow_proj: std::array::from_fn(|i| self.shadows.projection(i).to_cols_array()),
            turn: view.turn.into(),
            velocity: view.velocity.into(),
            closed: view.closed,
            seam_state: view.hands.map_or([[0.0; 2]; SEAMS], |h| h.seams),
            seams: self.hands.seams,
            lamp_at: view.lamp.map_or(Vec3::ZERO, |l| l.at).into(),
            lamp_aim: view.lamp.map_or(forward, |l| l.aim).into(),
            lamp_proj: lamp_proj.to_cols_array(),
            batches,
            visible,
            glows: view.glows.map(|g| [g.at.extend(g.reach).into(), g.color.extend(0.0).into()]),
            faded: view.faded,
            spare: 0.0,
        };
        f.data.mapped()[..size_of::<FrameData>()].copy_from_slice(bytemuck::bytes_of(&data));
        let bytes: &[u8] = bytemuck::cast_slice(&draws);
        f.draws.mapped()[..bytes.len()].copy_from_slice(bytes);
        let bytes: &[u8] = bytemuck::cast_slice(&indirect);
        f.indirect.mapped()[..bytes.len()].copy_from_slice(bytes);
        list
    }

    unsafe fn record(&mut self, cmd: vk::CommandBuffer, slot: usize, index: usize, view: &View, draws: &DrawList, quads: u32) {
        use vk::{AccessFlags2 as A, ImageLayout as L, PipelineStageFlags2 as S};
        const COLOR: vk::ImageAspectFlags = vk::ImageAspectFlags::COLOR;
        const DEPTH: vk::ImageAspectFlags = vk::ImageAspectFlags::DEPTH;
        let d = &self.gpu.device;
        let t = self.targets.as_ref().unwrap();
        let p = &self.pipelines;
        let look = &p.styles[view.style as usize];
        let shadow = self.shadow.as_ref().unwrap();
        let f = &self.frames[slot];
        let graphics = vk::PipelineBindPoint::GRAPHICS;
        let barriers = |b: &[vk::ImageMemoryBarrier2]| {
            d.cmd_pipeline_barrier2(cmd, &vk::DependencyInfo::default().image_memory_barriers(b));
        };

        // How images are used. A depth resolve happens in the colour output stage, so depth images
        // always name both.
        let depth_stages = S::EARLY_FRAGMENT_TESTS | S::LATE_FRAGMENT_TESTS | S::COLOR_ATTACHMENT_OUTPUT;
        let depth_writes = A::DEPTH_STENCIL_ATTACHMENT_WRITE | A::COLOR_ATTACHMENT_WRITE;
        let read: Use = (S::FRAGMENT_SHADER, A::SHADER_SAMPLED_READ, L::READ_ONLY_OPTIMAL);
        let written: Use = (S::COLOR_ATTACHMENT_OUTPUT, A::COLOR_ATTACHMENT_WRITE, L::ATTACHMENT_OPTIMAL);
        let depth_written: Use = (depth_stages, depth_writes, L::ATTACHMENT_OPTIMAL);
        // Earlier contents are never needed, but the previous frame may still be reading them.
        let old_color: Use = (S::FRAGMENT_SHADER | written.0, written.1, L::UNDEFINED);
        let old_depth: Use = (S::FRAGMENT_SHADER | depth_stages, depth_writes, L::UNDEFINED);
        let to_color: Use = (written.0, written.1 | A::COLOR_ATTACHMENT_READ, L::ATTACHMENT_OPTIMAL);
        let to_depth: Use = (depth_stages, depth_writes | A::DEPTH_STENCIL_ATTACHMENT_READ, L::ATTACHMENT_OPTIMAL);

        // Batches are drawn with the commands that the GPU wrote itself.
        let scene = |pipeline: vk::Pipeline, camera: usize, range: &DrawRange, batches: bool| {
            if range.is_empty() {
                return;
            }
            let stride = size_of::<Indirect>() as u32;
            push(d, cmd, p, f.data.address, [camera as f32, range.start as f32, batches as u32 as f32]);
            d.cmd_bind_pipeline(cmd, graphics, pipeline);
            d.cmd_bind_index_buffer(cmd, self.indices.as_ref().unwrap().raw, 0, vk::IndexType::UINT32);
            d.cmd_draw_indexed_indirect(
                cmd,
                if batches { self.hiding.as_ref().unwrap().commands() } else { f.indirect.raw },
                range.start as u64 * stride as u64,
                range.len() as u32,
                stride,
            );
        };
        d.cmd_bind_descriptor_sets(cmd, graphics, p.layout, 0, &[t.glass_set], &[]);
        // Called at the end of every stage.
        let stage = std::cell::Cell::new(0);
        let tick = || {
            stage.set(stage.get() + 1);
            if self.gpu.tick > 0.0 {
                d.cmd_write_timestamp2(cmd, S::ALL_COMMANDS, f.timer, stage.get());
            }
        };

        if !draws.shadows.is_empty() {
            let layers = |from: Use, to: Use| {
                let one = |(i, _): &(usize, DrawRange)| {
                    let layer = whole(DEPTH).base_array_layer(*i as u32).layer_count(1);
                    barrier(shadow.image.raw, DEPTH, from, to).subresource_range(layer)
                };
                barriers(&draws.shadows.iter().map(one).collect::<Vec<_>>());
            };
            layers(old_depth, to_depth);
            let area = vk::Rect2D { offset: vk::Offset2D::default(), extent: shadow.image.extent };
            for (i, range) in &draws.shadows {
                let depth = vk::RenderingAttachmentInfo::default()
                    .image_view(shadow.layers[*i])
                    .image_layout(L::ATTACHMENT_OPTIMAL)
                    .load_op(vk::AttachmentLoadOp::CLEAR)
                    .store_op(vk::AttachmentStoreOp::STORE)
                    .clear_value(vk::ClearValue {
                        depth_stencil: vk::ClearDepthStencilValue { depth: 1.0, stencil: 0 },
                    });
                let info = vk::RenderingInfo::default().render_area(area).layer_count(1).depth_attachment(&depth);
                d.cmd_begin_rendering(cmd, &info);
                d.cmd_set_viewport(cmd, 0, &[viewport(area.extent, false)]);
                d.cmd_set_scissor(cmd, 0, &[area]);
                scene(p.shadow, i + 1, range, false);
                d.cmd_end_rendering(cmd);
            }
            layers(depth_written, read);
        }

        tick();

        let (mut opaque, mut glassy, mut old_depth_ms) = (&draws.opaque, &draws.glass, old_depth);
        if let (Some(cut), Some(hiding)) = (&draws.cut, &self.hiding) {
            let with = With { frame: f.data.address, targets: t, pipelines: p, indices: self.indices.as_ref().unwrap().raw };
            hiding.record(d, cmd, slot, cut, &with);
            (opaque, glassy) = (&cut.opaque, &cut.glass);
            old_depth_ms.0 |= S::COMPUTE_SHADER;
        }

        tick();

        barriers(&[
            barrier(t.color_ms.raw, COLOR, old_color, to_color),
            barrier(t.normal_ms.raw, COLOR, old_color, to_color),
            barrier(t.color.raw, COLOR, old_color, to_color),
            barrier(t.normal.raw, COLOR, old_color, to_color),
            barrier(t.depth_ms.raw, DEPTH, old_depth_ms, to_depth),
            barrier(t.depth.raw, DEPTH, old_depth, to_depth),
        ]);
        let area = vk::Rect2D { offset: vk::Offset2D::default(), extent: t.extent };
        // Draws to the multisampled images, then averages them into plain ones. Clear values are
        // all zero: black, no normal, and infinitely far away.
        let draw = |pipeline, range: &DrawRange, color: &Image, depth: &Image, first: bool, last: bool| {
            let attachment = |from: &Image, to: &Image, mode| {
                vk::RenderingAttachmentInfo::default()
                    .image_view(from.view)
                    .image_layout(L::ATTACHMENT_OPTIMAL)
                    .resolve_mode(mode)
                    .resolve_image_view(to.view)
                    .resolve_image_layout(L::ATTACHMENT_OPTIMAL)
                    .load_op(if first { vk::AttachmentLoadOp::CLEAR } else { vk::AttachmentLoadOp::LOAD })
                    .store_op(if last { vk::AttachmentStoreOp::DONT_CARE } else { vk::AttachmentStoreOp::STORE })
            };
            let colors = [
                attachment(&t.color_ms, color, vk::ResolveModeFlags::AVERAGE),
                attachment(&t.normal_ms, &t.normal, vk::ResolveModeFlags::AVERAGE),
            ];
            let depth = attachment(&t.depth_ms, depth, vk::ResolveModeFlags::SAMPLE_ZERO);
            let info = vk::RenderingInfo::default()
                .render_area(area)
                .layer_count(1)
                .color_attachments(&colors)
                .depth_attachment(&depth);
            d.cmd_begin_rendering(cmd, &info);
            d.cmd_set_viewport(cmd, 0, &[viewport(area.extent, true)]);
            d.cmd_set_scissor(cmd, 0, &[area]);
            if let (true, Some(hand), Some(_)) = (first, look.hand, &view.hands) {
                // First, because nothing is nearer: whatever they cover is never shaded.
                push(d, cmd, p, f.data.address, [0.0; 2]);
                d.cmd_bind_pipeline(cmd, graphics, hand);
                d.cmd_bind_index_buffer(cmd, self.indices.as_ref().unwrap().raw, 0, vk::IndexType::UINT32);
                d.cmd_draw_indexed(cmd, self.hand_indices.len() as u32, 1, self.hand_indices.start, 0, 0);
            }
            if first {
                tick();
            }
            scene(pipeline, 0, range, draws.cut.is_some());
            d.cmd_end_rendering(cmd);
        };
        match look.glass {
            None => draw(look.surface, opaque, &t.color, &t.depth, true, true),
            Some(glass) => {
                // Glass is drawn second and looks through at a copy of everything opaque.
                barriers(&[
                    barrier(t.behind_color.raw, COLOR, old_color, to_color),
                    barrier(t.behind_depth.raw, DEPTH, old_depth, to_depth),
                ]);
                draw(look.surface, opaque, &t.behind_color, &t.behind_depth, true, false);
                barriers(&[
                    barrier(t.behind_color.raw, COLOR, written, read),
                    barrier(t.behind_depth.raw, DEPTH, depth_written, read),
                    barrier(t.color_ms.raw, COLOR, written, to_color),
                    barrier(t.normal_ms.raw, COLOR, written, to_color),
                    barrier(t.normal.raw, COLOR, written, to_color),
                    barrier(t.depth_ms.raw, DEPTH, depth_written, to_depth),
                ]);
                draw(glass, glassy, &t.color, &t.depth, false, true);
            }
        }
        barriers(&[
            barrier(t.color.raw, COLOR, written, read),
            barrier(t.normal.raw, COLOR, written, read),
            barrier(t.depth.raw, DEPTH, depth_written, read),
        ]);

        tick();

        let pass = |pipeline, set, target: (vk::Image, vk::ImageView, vk::Extent2D), add: bool, param: f32| {
            let from = if add {
                (S::FRAGMENT_SHADER, A::empty(), L::READ_ONLY_OPTIMAL)
            } else {
                (S::FRAGMENT_SHADER | S::COLOR_ATTACHMENT_OUTPUT, A::COLOR_ATTACHMENT_WRITE, L::UNDEFINED)
            };
            let to = (
                S::COLOR_ATTACHMENT_OUTPUT,
                A::COLOR_ATTACHMENT_WRITE | A::COLOR_ATTACHMENT_READ,
                L::ATTACHMENT_OPTIMAL,
            );
            let before = [barrier(target.0, vk::ImageAspectFlags::COLOR, from, to)];
            d.cmd_pipeline_barrier2(cmd, &vk::DependencyInfo::default().image_memory_barriers(&before));
            let attachment = [vk::RenderingAttachmentInfo::default()
                .image_view(target.1)
                .image_layout(L::ATTACHMENT_OPTIMAL)
                .load_op(if add { vk::AttachmentLoadOp::LOAD } else { vk::AttachmentLoadOp::DONT_CARE })
                .store_op(vk::AttachmentStoreOp::STORE)];
            let area = vk::Rect2D { offset: vk::Offset2D::default(), extent: target.2 };
            d.cmd_begin_rendering(
                cmd,
                &vk::RenderingInfo::default().render_area(area).layer_count(1).color_attachments(&attachment),
            );
            d.cmd_set_viewport(cmd, 0, &[viewport(target.2, false)]);
            d.cmd_set_scissor(cmd, 0, &[area]);
            d.cmd_bind_pipeline(cmd, vk::PipelineBindPoint::GRAPHICS, pipeline);
            d.cmd_bind_descriptor_sets(cmd, vk::PipelineBindPoint::GRAPHICS, p.layout, 0, &[set], &[]);
            push(d, cmd, p, f.data.address, [param, 0.0]);
            d.cmd_draw(cmd, 3, 1, 0, 0);
            d.cmd_end_rendering(cmd);
        };
        let readable = |image: vk::Image| {
            let b = [barrier(image, vk::ImageAspectFlags::COLOR, written, read)];
            d.cmd_pipeline_barrier2(cmd, &vk::DependencyInfo::default().image_memory_barriers(&b));
        };
        let of = |i: &Image| (i.raw, i.view, i.extent);

        pass(p.occlusion, t.occlusion_set, of(&t.ao), false, 0.0);
        readable(t.ao.raw);
        tick();
        let composite = match look.shafts {
            Some(shafts) => {
                pass(shafts, t.occlusion_set, of(&t.shafts), false, 0.0);
                readable(t.shafts.raw);
                t.shafts_set
            }
            None => t.composite_set,
        };
        tick();
        let bright = if look.gilded { 2.0 } else { 1.0 };
        for i in 0..t.bloom.len() {
            let source = if i == 0 { t.color_set } else { t.bloom_sets[i - 1] };
            pass(p.bloom_down, source, of(&t.bloom[i]), false, if i == 0 { bright } else { 0.0 });
            readable(t.bloom[i].raw);
        }
        for i in (0..t.bloom.len() - 1).rev() {
            pass(p.bloom_up, t.bloom_sets[i + 1], of(&t.bloom[i]), true, 0.0);
            readable(t.bloom[i].raw);
        }

        tick();

        let finish = |target: (vk::Image, vk::ImageView, vk::Extent2D)| {
            match &t.picture {
                None => pass(look.air, composite, target, false, 0.0),
                Some((picture, set)) => {
                    pass(look.air, composite, of(picture), false, 0.0);
                    readable(picture.raw);
                    pass(p.stretch, *set, target, false, 0.0);
                }
            }
            if quads == 0 {
                return;
            }
            // Always in the window's own pixels, however small the picture is.
            barriers(&[barrier(target.0, COLOR, written, to_color)]);
            let attachment = [vk::RenderingAttachmentInfo::default()
                .image_view(target.1)
                .image_layout(L::ATTACHMENT_OPTIMAL)
                .load_op(vk::AttachmentLoadOp::LOAD)
                .store_op(vk::AttachmentStoreOp::STORE)];
            let area = vk::Rect2D { offset: vk::Offset2D::default(), extent: target.2 };
            let info = vk::RenderingInfo::default().render_area(area).layer_count(1).color_attachments(&attachment);
            d.cmd_begin_rendering(cmd, &info);
            d.cmd_set_viewport(cmd, 0, &[viewport(target.2, false)]);
            d.cmd_set_scissor(cmd, 0, &[area]);
            d.cmd_bind_pipeline(cmd, graphics, p.page);
            push(d, cmd, p, f.page.address, [target.2.width as f32, target.2.height as f32]);
            let sheet = f.page.address + PAGE_BYTES as u64;
            d.cmd_push_constants(cmd, p.layout, PUSH_STAGES, 16, &sheet.to_ne_bytes());
            d.cmd_draw(cmd, quads * 6, 1, 0, 0);
            d.cmd_end_rendering(cmd);
        };
        match self.output.as_ref().unwrap() {
            Output::Window(w) => {
                let image = w.images[index];
                finish((image, w.views[index], w.extent));
                let b = [barrier(
                    image,
                    vk::ImageAspectFlags::COLOR,
                    written,
                    (S::ALL_COMMANDS, A::empty(), L::PRESENT_SRC_KHR),
                )];
                d.cmd_pipeline_barrier2(cmd, &vk::DependencyInfo::default().image_memory_barriers(&b));
            }
            Output::Offscreen { image, readback } => {
                finish(of(image));
                let b = [barrier(
                    image.raw,
                    vk::ImageAspectFlags::COLOR,
                    written,
                    (S::COPY, A::TRANSFER_READ, L::TRANSFER_SRC_OPTIMAL),
                )];
                d.cmd_pipeline_barrier2(cmd, &vk::DependencyInfo::default().image_memory_barriers(&b));
                let region = vk::BufferImageCopy::default()
                    .image_subresource(vk::ImageSubresourceLayers {
                        aspect_mask: vk::ImageAspectFlags::COLOR,
                        mip_level: 0,
                        base_array_layer: 0,
                        layer_count: 1,
                    })
                    .image_extent(vk::Extent3D { width: image.extent.width, height: image.extent.height, depth: 1 });
                d.cmd_copy_image_to_buffer(cmd, image.raw, L::TRANSFER_SRC_OPTIMAL, readback.raw, &[region]);
                // The next frame draws to the same image, and copies it to the same place.
                let host = [vk::MemoryBarrier2::default()
                    .src_stage_mask(S::COPY)
                    .src_access_mask(A::TRANSFER_WRITE)
                    .dst_stage_mask(S::HOST | S::COPY | S::COLOR_ATTACHMENT_OUTPUT)
                    .dst_access_mask(A::HOST_READ | A::TRANSFER_WRITE)];
                d.cmd_pipeline_barrier2(cmd, &vk::DependencyInfo::default().memory_barriers(&host));
            }
        }
        tick();
    }
}

impl Drop for Renderer {
    fn drop(&mut self) {
        self.gpu.wait_idle();
        if let Some(h) = self.hiding.take() {
            h.destroy(&mut self.gpu);
        }
        if let Some(t) = self.targets.take() {
            t.destroy(&mut self.gpu);
        }
        if let Some(s) = self.shadow.take() {
            s.destroy(&mut self.gpu);
        }
        match self.output.take() {
            Some(Output::Window(mut w)) => w.destroy(&self.gpu),
            Some(Output::Offscreen { image, readback }) => {
                self.gpu.free_image(image);
                self.gpu.free_buffer(readback);
            }
            None => {}
        }
        for f in self.frames.drain(..) {
            // SAFETY: the GPU is idle.
            unsafe {
                self.gpu.device.destroy_command_pool(f.pool, None);
                self.gpu.device.destroy_fence(f.done, None);
                self.gpu.device.destroy_semaphore(f.acquired, None);
                self.gpu.device.destroy_query_pool(f.timer, None);
            }
            for b in [f.data, f.draws, f.indirect, f.staging, f.hands, f.page] {
                self.gpu.free_buffer(b);
            }
        }
        for b in [self.vertices.take(), self.indices.take(), self.instances.take()].into_iter().flatten() {
            self.gpu.free_buffer(b);
        }
        self.pipelines.destroy(&self.gpu);
    }
}

type Use = (vk::PipelineStageFlags2, vk::AccessFlags2, vk::ImageLayout);

fn barrier(image: vk::Image, aspect: vk::ImageAspectFlags, from: Use, to: Use) -> vk::ImageMemoryBarrier2<'static> {
    vk::ImageMemoryBarrier2::default()
        .image(image)
        .subresource_range(whole(aspect))
        .src_stage_mask(from.0)
        .src_access_mask(from.1)
        .old_layout(from.2)
        .dst_stage_mask(to.0)
        .dst_access_mask(to.1)
        .new_layout(to.2)
}

/// Covers a whole image. Flipped, it turns Vulkan's downward Y the right way up.
fn viewport(e: vk::Extent2D, flip: bool) -> vk::Viewport {
    let (width, h) = (e.width as f32, e.height as f32);
    let (y, height) = if flip { (h, -h) } else { (0.0, h) };
    vk::Viewport { x: 0.0, y, width, height, min_depth: 0.0, max_depth: 1.0 }
}

unsafe fn push<const N: usize>(d: &ash::Device, cmd: vk::CommandBuffer, p: &Pipelines, frame: u64, params: [f32; N]) {
    let mut bytes = [0u8; targets::PUSH_SIZE as usize];
    bytes[..8].copy_from_slice(&frame.to_ne_bytes());
    bytes[8..8 + 4 * N].copy_from_slice(bytemuck::cast_slice(&params));
    d.cmd_push_constants(cmd, p.layout, PUSH_STAGES, 0, &bytes);
}
