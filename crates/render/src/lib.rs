//! Draws the city. The game hands over chunks of pieces and a point of view; everything else
//! about graphics stays in here.
//!
//! A frame: scene (4x MSAA, HDR) -> ambient occlusion -> bloom -> air, tone and output.

mod gpu;
mod meshes;
mod output;
mod pool;
mod targets;

pub use gpu::Fallible;

use ash::vk;
use bytemuck::{Pod, Zeroable};
use cubit_world::{measure::HALF_CITY, ChunkGeometry, ChunkId, Shape, STADION, TIERS};
use glam::{DVec3, Mat4, Vec3};
use gpu::{vk_err, whole, Buffer, Gpu, Image};
use gpu_allocator::MemoryLocation;
use meshes::Meshes;
use output::{Output, Window};
use pool::RangePool;
use raw_window_handle::{RawDisplayHandle, RawWindowHandle};
use std::collections::{HashMap, VecDeque};
use std::ops::Range;
use targets::{Pipelines, Targets, PUSH_STAGES};

const FRAMES: usize = 2;
/// Room for about three times what one view needs.
const MAX_INSTANCES: u32 = 1_500_000;
const MAX_DRAWS: usize = 16_384;
/// Most geometry copied to the GPU in one frame, so that streaming cannot cause a hitch.
const UPLOAD_BYTES: usize = 4 << 20;
const NEAR: f32 = 0.1;
/// Beyond this distance a tier's blocks are drawn without bevels.
const PLAIN_BLOCKS: [f32; TIERS.len()] = [1500.0, 700.0, 200.0];

/// A point of view.
#[derive(Clone, Copy, Debug)]
pub struct View {
    pub position: DVec3,
    pub forward: Vec3,
    /// Vertical field of view in radians.
    pub fov_y: f32,
    pub time: f32,
    pub exposure: f32,
    pub lamp: bool,
}

#[derive(Clone, Copy, Debug, Default)]
pub struct Stats {
    pub draws: usize,
    pub pieces: usize,
    pub triangles: usize,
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
}

struct Loaded {
    origin: DVec3,
    start: u32,
    len: u32,
    ranges: [Range<u32>; Shape::COUNT],
    min: Vec3,
    max: Vec3,
    /// False until its instances have reached the GPU.
    ready: bool,
}

pub struct Renderer {
    // Taken only in `drop`.
    targets: Option<Targets>,
    pipelines: Pipelines,
    output: Option<Output>,
    frames: Vec<Frame>,
    count: u64,
    vertices: Option<Buffer>,
    indices: Option<Buffer>,
    instances: Option<Buffer>,
    meshes: Meshes,
    pool: RangePool,
    chunks: HashMap<ChunkId, Loaded>,
    uploads: VecDeque<(ChunkId, Vec<Instance>)>,
    /// Ranges the GPU may still be reading, with the frame they were given up in.
    retired: Vec<(u64, u32, u32)>,
    wanted: vk::Extent2D,
    stale: bool,
    warned_full: bool,
    pub stats: Stats,
    gpu: Gpu,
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
        let meshes = Meshes::build();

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
            let (pool, cmd, done, acquired) = unsafe {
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
                (pool, cmd, done, d.create_semaphore(&Default::default(), None).map_err(vk_err("semaphore"))?)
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
                staging: gpu.buffer("staging", UPLOAD_BYTES as u64, U::TRANSFER_SRC, host)?,
            });
        }

        Ok(Renderer {
            targets: None,
            pipelines,
            output: Some(output),
            frames,
            count: 0,
            vertices: Some(vertices),
            indices: Some(indices),
            instances: Some(instances),
            meshes,
            pool: RangePool::new(MAX_INSTANCES),
            chunks: HashMap::new(),
            uploads: VecDeque::new(),
            retired: Vec::new(),
            wanted,
            stale: true,
            warned_full: false,
            stats: Stats::default(),
            gpu,
        })
    }

    pub fn device_name(&self) -> &str {
        &self.gpu.name
    }

    pub fn resize(&mut self, width: u32, height: u32) {
        self.wanted = vk::Extent2D { width, height };
        self.stale = true;
    }

    /// True once everything handed over has reached the GPU.
    pub fn is_settled(&self) -> bool {
        self.uploads.is_empty()
    }

    pub fn add_chunk(&mut self, id: ChunkId, geometry: &ChunkGeometry) {
        self.remove_chunk(id);
        let len = geometry.pieces.len() as u32;
        if len == 0 {
            return;
        }
        assert!(len as usize * size_of::<Instance>() <= UPLOAD_BYTES, "{id:?} is too detailed to upload");
        let Some(start) = self.pool.alloc(len) else {
            if !self.warned_full {
                eprintln!("The instance buffer is full; some of the city will be missing.");
                self.warned_full = true;
            }
            return;
        };
        let packed = geometry
            .pieces
            .iter()
            .map(|p| Instance {
                pos: p.pos.into(),
                half: p.half.into(),
                rot: p.rot.to_array().map(|v| (v * 32767.0).round() as i16),
                tag: p.shape as u32 | (p.material as u32) << 8 | (p.seed as u32) << 16,
            })
            .collect();
        self.uploads.push_back((id, packed));
        self.chunks.insert(
            id,
            Loaded {
                origin: id.origin(),
                start,
                len,
                ranges: geometry.ranges.clone(),
                min: geometry.min,
                max: geometry.max,
                ready: false,
            },
        );
    }

    pub fn remove_chunk(&mut self, id: ChunkId) {
        if let Some(c) = self.chunks.remove(&id) {
            if !c.ready {
                self.uploads.retain(|(u, _)| *u != id);
            }
            self.retired.push((self.count, c.start, c.len));
        }
    }

    /// Draws one frame. Does nothing while the window has no area.
    pub fn render(&mut self, view: &View) -> Fallible<()> {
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
            d.wait_for_fences(&[done], true, u64::MAX).map_err(vk_err("waiting for the GPU"))?;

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
            self.upload(cmd, slot);
            let draws = self.prepare(view, slot);
            self.record(cmd, slot, index as usize, draws);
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
                let present = w.swap_fn.queue_present(
                    self.gpu.queue,
                    &vk::PresentInfoKHR::default()
                        .wait_semaphores(&[finished])
                        .swapchains(&[w.swapchain])
                        .image_indices(&[index]),
                );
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
        let extent = output.extent();
        if self.targets.as_ref().is_none_or(|t| t.extent != extent) {
            if let Some(old) = self.targets.take() {
                old.destroy(&mut self.gpu);
            }
            self.targets = Some(Targets::new(&mut self.gpu, &self.pipelines, extent)?);
        }
        self.stale = false;
        Ok(true)
    }

    unsafe fn upload(&mut self, cmd: vk::CommandBuffer, slot: usize) {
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
            copies.push(vk::BufferCopy {
                src_offset: used as u64,
                dst_offset: chunk.start as u64 * size_of::<Instance>() as u64,
                size: bytes.len() as u64,
            });
            used += bytes.len();
            self.uploads.pop_front();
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
            .dst_stage_mask(vk::PipelineStageFlags2::VERTEX_SHADER)
            .dst_access_mask(vk::AccessFlags2::SHADER_STORAGE_READ)];
        d.cmd_pipeline_barrier2(cmd, &vk::DependencyInfo::default().memory_barriers(&barrier));
    }

    /// Chooses what is visible and writes this frame's data. Returns the number of draws.
    fn prepare(&mut self, view: &View, slot: usize) -> u32 {
        let extent = self.targets.as_ref().unwrap().extent;
        let aspect = extent.width as f32 / extent.height as f32;
        let tan_y = (view.fov_y * 0.5).tan();
        let tan_x = tan_y * aspect;
        let forward = view.forward.normalize();
        let right = forward.cross(Vec3::Y).normalize();
        let up = right.cross(forward);

        // Inward-facing planes of the view. They all pass through the camera, which is the origin.
        let planes = [forward * tan_x - right, forward * tan_x + right, forward * tan_y - up, forward * tan_y + up];

        let mut visible: Vec<(f32, Vec3, &ChunkId, &Loaded)> = self
            .chunks
            .iter()
            .filter(|(_, c)| c.ready)
            .filter_map(|(id, c)| {
                // The one place where world positions become f32: after subtracting the camera.
                let origin = (c.origin - view.position).as_vec3();
                let (lo, hi) = (origin + c.min, origin + c.max);
                let (mid, half) = ((lo + hi) * 0.5, (hi - lo) * 0.5);
                let distance = Vec3::ZERO.clamp(lo, hi).length();
                let seen = distance < TIERS[id.tier as usize].radius as f32
                    && planes.iter().all(|p| mid.dot(*p) + half.dot(p.abs()) > 0.0);
                seen.then_some((distance, origin, id, c))
            })
            .collect();
        // Nearest first, so that hidden surfaces are rejected before they are shaded.
        visible.sort_by(|a, b| a.0.total_cmp(&b.0));

        let mut draws = Vec::new();
        let mut indirect = Vec::new();
        let mut stats = Stats::default();
        'all: for (distance, origin, id, c) in visible {
            let tier = id.tier as usize;
            for (shape, range) in c.ranges.iter().enumerate().filter(|(_, r)| !r.is_empty()) {
                if draws.len() == MAX_DRAWS {
                    break 'all;
                }
                let plain = shape == Shape::Block as usize && distance > PLAIN_BLOCKS[tier];
                let mesh = if plain { &self.meshes.plain_block } else { &self.meshes.shapes[shape] };
                draws.push(DrawData { origin: origin.into(), radius: TIERS[tier].radius as f32 });
                indirect.push(Indirect {
                    index_count: mesh.len() as u32,
                    instance_count: range.len() as u32,
                    first_index: mesh.start,
                    vertex_offset: 0,
                    first_instance: c.start + range.start,
                });
                stats.pieces += range.len();
                stats.triangles += range.len() * mesh.len() / 3;
            }
        }
        stats.draws = draws.len();
        self.stats = stats;

        let projection = Mat4::perspective_infinite_reverse_rh(view.fov_y, aspect, NEAR);
        let f = &mut self.frames[slot];
        let data = FrameData {
            view_proj: (projection * Mat4::look_to_rh(Vec3::ZERO, forward, up)).to_cols_array(),
            right: right.into(),
            tan_x,
            up: up.into(),
            tan_y,
            forward: forward.into(),
            near: NEAR,
            height: view.position.y as f32,
            inward: (HALF_CITY as f64 * STADION - view.position.x) as f32,
            across: view.position.z as f32,
            time: view.time,
            size: [extent.width as f32, extent.height as f32],
            exposure: view.exposure,
            lamp: view.lamp as u32 as f32,
            vertices: self.vertices.as_ref().unwrap().address,
            instances: self.instances.as_ref().unwrap().address,
            draws: f.draws.address,
        };
        f.data.mapped()[..size_of::<FrameData>()].copy_from_slice(bytemuck::bytes_of(&data));
        let bytes: &[u8] = bytemuck::cast_slice(&draws);
        f.draws.mapped()[..bytes.len()].copy_from_slice(bytes);
        let bytes: &[u8] = bytemuck::cast_slice(&indirect);
        f.indirect.mapped()[..bytes.len()].copy_from_slice(bytes);
        draws.len() as u32
    }

    unsafe fn record(&mut self, cmd: vk::CommandBuffer, slot: usize, index: usize, draws: u32) {
        use vk::{AccessFlags2 as A, ImageLayout as L, PipelineStageFlags2 as S};
        let d = &self.gpu.device;
        let t = self.targets.as_ref().unwrap();
        let p = &self.pipelines;
        let f = &self.frames[slot];

        let color = |img: &Image, view: vk::ImageView| (img.raw, view);
        // Attachments. Earlier contents are never needed, but the previous frame may still be
        // reading them, so wait for it.
        let mut start = Vec::new();
        for i in [&t.color_ms, &t.normal_ms, &t.color, &t.normal] {
            start.push(barrier(
                i.raw,
                vk::ImageAspectFlags::COLOR,
                (S::FRAGMENT_SHADER | S::COLOR_ATTACHMENT_OUTPUT, A::COLOR_ATTACHMENT_WRITE, L::UNDEFINED),
                (S::COLOR_ATTACHMENT_OUTPUT, A::COLOR_ATTACHMENT_WRITE | A::COLOR_ATTACHMENT_READ, L::ATTACHMENT_OPTIMAL),
            ));
        }
        let depth_stages = S::EARLY_FRAGMENT_TESTS | S::LATE_FRAGMENT_TESTS;
        for i in [&t.depth_ms, &t.depth] {
            start.push(barrier(
                i.raw,
                vk::ImageAspectFlags::DEPTH,
                (
                    S::FRAGMENT_SHADER | S::COLOR_ATTACHMENT_OUTPUT | depth_stages,
                    A::DEPTH_STENCIL_ATTACHMENT_WRITE | A::COLOR_ATTACHMENT_WRITE,
                    L::UNDEFINED,
                ),
                // A resolve writes depth in the colour output stage.
                (
                    depth_stages | S::COLOR_ATTACHMENT_OUTPUT,
                    A::DEPTH_STENCIL_ATTACHMENT_READ | A::DEPTH_STENCIL_ATTACHMENT_WRITE | A::COLOR_ATTACHMENT_WRITE,
                    L::ATTACHMENT_OPTIMAL,
                ),
            ));
        }
        d.cmd_pipeline_barrier2(cmd, &vk::DependencyInfo::default().image_memory_barriers(&start));

        let resolved = |(_, ms): (vk::Image, vk::ImageView), to: &Image, mode| {
            vk::RenderingAttachmentInfo::default()
                .image_view(ms)
                .image_layout(L::ATTACHMENT_OPTIMAL)
                .resolve_mode(mode)
                .resolve_image_view(to.view)
                .resolve_image_layout(L::ATTACHMENT_OPTIMAL)
                .load_op(vk::AttachmentLoadOp::CLEAR)
                .store_op(vk::AttachmentStoreOp::DONT_CARE)
        };
        // Clear values are all zero: black, no normal, and infinitely far away.
        let colors = [
            resolved(color(&t.color_ms, t.color_ms.view), &t.color, vk::ResolveModeFlags::AVERAGE),
            resolved(color(&t.normal_ms, t.normal_ms.view), &t.normal, vk::ResolveModeFlags::AVERAGE),
        ];
        let depth = resolved(color(&t.depth_ms, t.depth_ms.view), &t.depth, vk::ResolveModeFlags::SAMPLE_ZERO);
        let area = vk::Rect2D { offset: vk::Offset2D::default(), extent: t.extent };
        d.cmd_begin_rendering(
            cmd,
            &vk::RenderingInfo::default()
                .render_area(area)
                .layer_count(1)
                .color_attachments(&colors)
                .depth_attachment(&depth),
        );
        // A negative height turns Vulkan's downward Y the right way up.
        let (w, h) = (t.extent.width as f32, t.extent.height as f32);
        d.cmd_set_viewport(
            cmd,
            0,
            &[vk::Viewport { x: 0.0, y: h, width: w, height: -h, min_depth: 0.0, max_depth: 1.0 }],
        );
        d.cmd_set_scissor(cmd, 0, &[area]);
        push(d, cmd, p, f.data.address, 0.0);
        if draws > 0 {
            d.cmd_bind_pipeline(cmd, vk::PipelineBindPoint::GRAPHICS, p.scene);
            d.cmd_bind_index_buffer(cmd, self.indices.as_ref().unwrap().raw, 0, vk::IndexType::UINT32);
            d.cmd_draw_indexed_indirect(cmd, f.indirect.raw, 0, draws, size_of::<Indirect>() as u32);
        }
        d.cmd_end_rendering(cmd);

        let read = (S::FRAGMENT_SHADER, A::SHADER_SAMPLED_READ, L::READ_ONLY_OPTIMAL);
        let written = (S::COLOR_ATTACHMENT_OUTPUT, A::COLOR_ATTACHMENT_WRITE, L::ATTACHMENT_OPTIMAL);
        let after = [
            barrier(t.color.raw, vk::ImageAspectFlags::COLOR, written, read),
            barrier(t.normal.raw, vk::ImageAspectFlags::COLOR, written, read),
            barrier(
                t.depth.raw,
                vk::ImageAspectFlags::DEPTH,
                (
                    depth_stages | S::COLOR_ATTACHMENT_OUTPUT,
                    A::DEPTH_STENCIL_ATTACHMENT_WRITE | A::COLOR_ATTACHMENT_WRITE,
                    L::ATTACHMENT_OPTIMAL,
                ),
                read,
            ),
        ];
        d.cmd_pipeline_barrier2(cmd, &vk::DependencyInfo::default().image_memory_barriers(&after));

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
            let viewport = vk::Viewport {
                x: 0.0,
                y: 0.0,
                width: target.2.width as f32,
                height: target.2.height as f32,
                min_depth: 0.0,
                max_depth: 1.0,
            };
            d.cmd_set_viewport(cmd, 0, &[viewport]);
            d.cmd_set_scissor(cmd, 0, &[area]);
            d.cmd_bind_pipeline(cmd, vk::PipelineBindPoint::GRAPHICS, pipeline);
            d.cmd_bind_descriptor_sets(cmd, vk::PipelineBindPoint::GRAPHICS, p.layout, 0, &[set], &[]);
            push(d, cmd, p, f.data.address, param);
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
        for i in 0..t.bloom.len() {
            let source = if i == 0 { t.color_set } else { t.bloom_sets[i - 1] };
            pass(p.bloom_down, source, of(&t.bloom[i]), false, if i == 0 { 1.0 } else { 0.0 });
            readable(t.bloom[i].raw);
        }
        for i in (0..t.bloom.len() - 1).rev() {
            pass(p.bloom_up, t.bloom_sets[i + 1], of(&t.bloom[i]), true, 0.0);
            readable(t.bloom[i].raw);
        }

        match self.output.as_ref().unwrap() {
            Output::Window(w) => {
                let image = w.images[index];
                pass(p.composite, t.composite_set, (image, w.views[index], w.extent), false, 0.0);
                let b = [barrier(
                    image,
                    vk::ImageAspectFlags::COLOR,
                    written,
                    (S::empty(), A::empty(), L::PRESENT_SRC_KHR),
                )];
                d.cmd_pipeline_barrier2(cmd, &vk::DependencyInfo::default().image_memory_barriers(&b));
            }
            Output::Offscreen { image, readback } => {
                pass(p.composite, t.composite_set, of(image), false, 0.0);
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
                let host = [vk::MemoryBarrier2::default()
                    .src_stage_mask(S::COPY)
                    .src_access_mask(A::TRANSFER_WRITE)
                    .dst_stage_mask(S::HOST)
                    .dst_access_mask(A::HOST_READ)];
                d.cmd_pipeline_barrier2(cmd, &vk::DependencyInfo::default().memory_barriers(&host));
            }
        }
    }
}

impl Drop for Renderer {
    fn drop(&mut self) {
        self.gpu.wait_idle();
        if let Some(t) = self.targets.take() {
            t.destroy(&mut self.gpu);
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
            }
            for b in [f.data, f.draws, f.indirect, f.staging] {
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

unsafe fn push(d: &ash::Device, cmd: vk::CommandBuffer, p: &Pipelines, frame: u64, param: f32) {
    let mut bytes = [0u8; targets::PUSH_SIZE as usize];
    bytes[..8].copy_from_slice(&frame.to_ne_bytes());
    bytes[8..12].copy_from_slice(&param.to_ne_bytes());
    d.cmd_push_constants(cmd, p.layout, PUSH_STAGES, 0, &bytes);
}
