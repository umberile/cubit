//! Hiding what cannot be seen. Most of the city in view stands behind a wall, and the GPU leaves it
//! out here, piece by piece, just before the city is drawn.
//!
//! 1. What is in view is cut into batches of up to 64 pieces, in the order it is drawn in anyway.
//! 2. A compute shader chooses the large blocks: the walls.
//! 3. The walls are drawn, but only their depth.
//! 4. That becomes a pyramid: each level says for blocks of pixels how far the farthest wall is.
//! 5. A compute shader compares every piece with the pyramid and lists those that are left.
//! 6. The city is drawn from those lists, in the old order and with a new depth image.
//!
//! **The picture stays the same to the last bit.** Something is left out only if a wall that is drawn
//! this very frame covers all of it, so nothing depends on what an earlier frame looked like. And the
//! order stays, because where two surfaces touch it decides which one you see.
//!
//! It is off until it has been measured on real graphics cards. Then nothing here costs anything.

use crate::gpu::{vk_err, whole, Buffer, Fallible, Gpu, Image};
use crate::styles::spirv;
use crate::targets::{pipeline, Kind, Pipelines, Targets, SAMPLES};
use crate::{barrier, push, viewport, DrawData, DrawRange, Indirect, Use, FRAMES};
use ash::{util::read_spv, vk};
use bytemuck::{Pod, Zeroable};
use gpu_allocator::MemoryLocation;
use std::io::Cursor;

#[cfg(test)]
mod tests;

/// Pieces in one batch. Also the size of a group in hide/sift.glsl.
const BATCH: u32 = 64;
/// Every Vulkan device can run this many groups at once.
const MAX_BATCHES: usize = 65_535;
/// Room for what is left of all batches.
const MAX_PLACES: u32 = 1 << 20;
/// How much nearer than a wall something must be not to count as behind it. It makes up for the last
/// digits of depth, which two shaders can round differently.
const MARGIN: f32 = 1.0 + 1.0 / 4096.0;

/// Mirrors `Batch` in shaders/common.glsl.
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Pod, Zeroable)]
pub struct Batch {
    origin: [f32; 3],
    radius: f32,
    first: u32,
    count: u32,
    /// Where what is left of it is listed.
    slot: u32,
    index_count: u32,
    first_index: u32,
}

/// Mirrors `Push` in shaders/hide/sift.glsl.
#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct Push {
    frame: u64,
    commands: u64,
    counts: u64,
    first: u32,
    margin: f32,
}

/// What became of the city's pieces. Mirrors `Counts` in shaders/hide/sift.glsl.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Pod, Zeroable)]
pub struct Sifted {
    pub drawn: u32,
    pub triangles: u32,
    /// Behind a wall.
    pub hidden: u32,
    /// Beside the view, or shrunk away to nothing.
    pub outside: u32,
    /// How many were drawn as walls first, which is extra.
    pub walls: u32,
    pub wall_triangles: u32,
}

/// Where a frame's batches are, by what they are for.
#[derive(Clone, Debug, PartialEq)]
pub struct Cut {
    pub opaque: DrawRange,
    pub glass: DrawRange,
    pub walls: DrawRange,
}

/// Cuts draws into batches. The walls are in there twice: once as part of what is opaque, and once
/// more at the end. `None` if they are too many.
fn cut(
    draws: &[DrawData],
    indirect: &[Indirect],
    opaque: &DrawRange,
    glass: &DrawRange,
    is_wall: impl Fn(&Indirect) -> bool,
) -> Option<(Vec<Batch>, Cut)> {
    let (mut out, mut slot) = (Vec::new(), 0);
    let mut add = |range: &DrawRange, wanted: &dyn Fn(&Indirect) -> bool| {
        let start = out.len() as u32;
        for i in range.start as usize..range.end as usize {
            let (d, n) = (&draws[i], &indirect[i]);
            if !wanted(n) {
                continue;
            }
            for done in (0..n.instance_count).step_by(BATCH as usize) {
                let count = BATCH.min(n.instance_count - done);
                out.push(Batch {
                    origin: d.origin,
                    radius: d.radius,
                    first: n.first_instance + done,
                    count,
                    slot,
                    index_count: n.index_count,
                    first_index: n.first_index,
                });
                slot += count;
            }
        }
        start..out.len() as u32
    };
    let cut = Cut { opaque: add(opaque, &|_| true), glass: add(glass, &|_| true), walls: add(opaque, &is_wall) };
    (out.len() <= MAX_BATCHES && slot <= MAX_PLACES).then_some((out, cut))
}

/// What one frame in flight owns.
struct Slot {
    batches: Buffer,
    /// A copy of `Hiding::counts` that the processor can read.
    counts: Buffer,
    used: bool,
}

/// How far the walls are. Follows the size of the picture.
struct Pyramid {
    image: Image,
    levels: Vec<vk::ImageView>,
    descriptors: vk::DescriptorPool,
    /// One to write each level, then one to read them all.
    sets: Vec<vk::DescriptorSet>,
}

#[derive(Default)]
pub struct Hiding {
    set_layout: vk::DescriptorSetLayout,
    layout: vk::PipelineLayout,
    sampler: vk::Sampler,
    choose_walls: vk::Pipeline,
    draw_walls: vk::Pipeline,
    first: vk::Pipeline,
    next: vk::Pipeline,
    sift: vk::Pipeline,
    /// These three are written and read by the GPU alone, in every frame anew.
    commands: Option<Buffer>,
    places: Option<Buffer>,
    counts: Option<Buffer>,
    slots: Vec<Slot>,
    pyramid: Option<Pyramid>,
    margin: f32,
}

impl Hiding {
    /// Fails if the graphics card cannot do it. The reason is for the log.
    pub fn new(gpu: &mut Gpu, p: &Pipelines) -> Fallible<Hiding> {
        if let Some(what) = missing(gpu) {
            return Err(what);
        }
        let mut made = Hiding { margin: MARGIN, ..Hiding::default() };
        // SAFETY: nothing of it has been used yet, so it can be taken apart if a step fails.
        match unsafe { made.fill(gpu, p) } {
            Ok(()) => Ok(made),
            Err(e) => {
                made.destroy(gpu);
                Err(e)
            }
        }
    }

    unsafe fn fill(&mut self, gpu: &mut Gpu, p: &Pipelines) -> Fallible<()> {
        use vk::{BufferUsageFlags as U, DescriptorType as T};
        let d = gpu.device.clone();
        let compute = vk::ShaderStageFlags::COMPUTE;
        let bindings = [T::COMBINED_IMAGE_SAMPLER, T::STORAGE_IMAGE, T::STORAGE_IMAGE, T::COMBINED_IMAGE_SAMPLER];
        let bindings: Vec<_> = (0..)
            .zip(bindings)
            .map(|(i, kind)| {
                vk::DescriptorSetLayoutBinding::default().binding(i).descriptor_type(kind).descriptor_count(1).stage_flags(compute)
            })
            .collect();
        self.set_layout = d
            .create_descriptor_set_layout(&vk::DescriptorSetLayoutCreateInfo::default().bindings(&bindings), None)
            .map_err(vk_err("descriptor layout"))?;
        let range = [vk::PushConstantRange { stage_flags: compute, offset: 0, size: size_of::<Push>() as u32 }];
        let layouts = [self.set_layout];
        let info = vk::PipelineLayoutCreateInfo::default().set_layouts(&layouts).push_constant_ranges(&range);
        self.layout = d.create_pipeline_layout(&info, None).map_err(vk_err("pipeline layout"))?;
        // Texels are fetched by number, so this only has to be there.
        self.sampler = d.create_sampler(&vk::SamplerCreateInfo::default(), None).map_err(vk_err("sampler"))?;

        self.choose_walls = compute_pipeline(&d, self.layout, spirv!("hide_walls.comp"))?;
        self.first = compute_pipeline(&d, self.layout, spirv!("hide_first.comp"))?;
        self.next = compute_pipeline(&d, self.layout, spirv!("hide_next.comp"))?;
        self.sift = compute_pipeline(&d, self.layout, spirv!("hide_city.comp"))?;
        self.draw_walls = pipeline(gpu, p.layout, spirv!("scene.vert"), None, &[], Kind::Walls)?;

        let (own, host) = (MemoryLocation::GpuOnly, MemoryLocation::CpuToGpu);
        let commands = (MAX_BATCHES * size_of::<Indirect>()) as u64;
        self.commands = Some(gpu.buffer("commands", commands, U::STORAGE_BUFFER | U::INDIRECT_BUFFER, own)?);
        self.places = Some(gpu.buffer("places", MAX_PLACES as u64 * 4, U::STORAGE_BUFFER, own)?);
        let counts = size_of::<Sifted>() as u64;
        self.counts = Some(gpu.buffer("counts", counts, U::STORAGE_BUFFER | U::TRANSFER_SRC | U::TRANSFER_DST, own)?);
        for _ in 0..FRAMES {
            let batches = gpu.buffer("batches", (MAX_BATCHES * size_of::<Batch>()) as u64, U::STORAGE_BUFFER, host)?;
            let counts = gpu.buffer("counts to read", counts, U::TRANSFER_DST, MemoryLocation::GpuToCpu)?;
            self.slots.push(Slot { batches, counts, used: false });
        }
        Ok(())
    }

    /// Fits the pyramid to new targets. The GPU must be idle, and the targets readable.
    pub fn fit(&mut self, gpu: &mut Gpu, t: &Targets) -> Fallible<()> {
        use vk::{DescriptorType as T, ImageUsageFlags as U};
        self.let_go(gpu);
        // Half the picture, and rounded up, so that every block is exactly four of the level below.
        let half = |side: u32| side.div_ceil(2).next_power_of_two();
        let extent = vk::Extent2D { width: half(t.extent.width), height: half(t.extent.height) };
        let count = extent.width.max(extent.height).ilog2() + 1;
        let format = vk::Format::R32_SFLOAT;
        let image = gpu.image_levels("pyramid", format, extent, U::STORAGE | U::SAMPLED, count)?;
        let levels = (0..count).map(|i| gpu.level_view(image.raw, format, i, 1)).collect::<Fallible<Vec<_>>>()?;

        let sizes = [T::COMBINED_IMAGE_SAMPLER, T::STORAGE_IMAGE]
            .map(|ty| vk::DescriptorPoolSize { ty, descriptor_count: 2 * (count + 1) });
        let layouts = vec![self.set_layout; count as usize + 1];
        // SAFETY: the sets only name images that outlive them.
        unsafe {
            let info = vk::DescriptorPoolCreateInfo::default().max_sets(count + 1).pool_sizes(&sizes);
            let descriptors = gpu.device.create_descriptor_pool(&info, None).map_err(vk_err("descriptor pool"))?;
            let info = vk::DescriptorSetAllocateInfo::default().descriptor_pool(descriptors).set_layouts(&layouts);
            let sets = gpu.device.allocate_descriptor_sets(&info).map_err(vk_err("descriptor set"))?;
            let write = |set: usize, binding: u32, kind: T, image_view: vk::ImageView, image_layout: vk::ImageLayout| {
                let info = [vk::DescriptorImageInfo { sampler: self.sampler, image_view, image_layout }];
                let write = vk::WriteDescriptorSet::default().dst_set(sets[set]).dst_binding(binding);
                gpu.device.update_descriptor_sets(&[write.descriptor_type(kind).image_info(&info)], &[]);
            };
            let general = vk::ImageLayout::GENERAL;
            write(0, 0, T::COMBINED_IMAGE_SAMPLER, t.depth_ms.view, vk::ImageLayout::READ_ONLY_OPTIMAL);
            for (i, view) in levels.iter().enumerate() {
                write(i, 1, T::STORAGE_IMAGE, *view, general);
                // What the set for the next level reads.
                write(i + 1, 2, T::STORAGE_IMAGE, *view, general);
            }
            write(levels.len(), 3, T::COMBINED_IMAGE_SAMPLER, image.view, general);
            self.pyramid = Some(Pyramid { image, levels, descriptors, sets });
        }
        Ok(())
    }

    /// Gives up the pyramid, which names images of the targets. The GPU must be idle.
    pub fn let_go(&mut self, gpu: &mut Gpu) {
        let Some(old) = self.pyramid.take() else { return };
        // SAFETY: guaranteed idle by the caller.
        unsafe {
            gpu.device.destroy_descriptor_pool(old.descriptors, None);
            for v in old.levels {
                gpu.device.destroy_image_view(v, None);
            }
        }
        gpu.free_image(old.image);
    }

    /// Writes down what a frame has in view. `None` if it is more than fits, and has to be drawn as
    /// if nothing were hidden.
    pub fn prepare(
        &mut self,
        slot: usize,
        draws: &[DrawData],
        indirect: &[Indirect],
        (opaque, glass): (&DrawRange, &DrawRange),
        is_wall: impl Fn(&Indirect) -> bool,
    ) -> Option<Cut> {
        let (batches, cut) = cut(draws, indirect, opaque, glass, is_wall)?;
        let bytes: &[u8] = bytemuck::cast_slice(&batches);
        self.slots[slot].batches.mapped()[..bytes.len()].copy_from_slice(bytes);
        self.slots[slot].used = true;
        Some(cut)
    }

    /// Where the vertex shader finds the batches, and what is left of them.
    pub fn addresses(&self, slot: usize) -> [u64; 2] {
        [self.slots[slot].batches.address, self.places.as_ref().unwrap().address]
    }

    /// One draw for every batch.
    pub fn commands(&self) -> vk::Buffer {
        self.commands.as_ref().unwrap().raw
    }

    /// What became of the frame that used this slot last. It must be finished.
    pub fn result(&mut self, slot: usize) -> Option<Sifted> {
        let s = &mut self.slots[slot];
        s.used.then(|| bytemuck::pod_read_unaligned(&s.counts.mapped()[..size_of::<Sifted>()]))
    }

    /// Nothing was hidden in this frame.
    pub fn skip(&mut self, slot: usize) {
        self.slots[slot].used = false;
    }

    /// Everything that happens before the city is drawn. Afterwards `commands` and the lists are
    /// ready, and the depth of `targets` holds nothing of use: its last reader was a compute shader.
    pub unsafe fn record(&self, d: &ash::Device, cmd: vk::CommandBuffer, slot: usize, cut: &Cut, with: &With) {
        use vk::{AccessFlags2 as A, ImageLayout as L, PipelineStageFlags2 as S};
        let With { frame, targets, pipelines, indices } = with;
        let (commands, counts) = (self.commands.as_ref().unwrap(), self.counts.as_ref().unwrap());
        let pyramid = self.pyramid.as_ref().unwrap();
        let compute = vk::PipelineBindPoint::COMPUTE;
        let wait = |from: (S, A), to: (S, A)| {
            let b = [vk::MemoryBarrier2::default()
                .src_stage_mask(from.0)
                .src_access_mask(from.1)
                .dst_stage_mask(to.0)
                .dst_access_mask(to.1)];
            d.cmd_pipeline_barrier2(cmd, &vk::DependencyInfo::default().memory_barriers(&b));
        };
        let image = |b: vk::ImageMemoryBarrier2| {
            d.cmd_pipeline_barrier2(cmd, &vk::DependencyInfo::default().image_memory_barriers(&[b]));
        };
        let run = |pipeline: vk::Pipeline, range: &DrawRange| {
            if range.is_empty() {
                return;
            }
            let p = Push {
                frame: *frame,
                commands: commands.address,
                counts: counts.address,
                first: range.start,
                margin: self.margin,
            };
            d.cmd_bind_pipeline(cmd, compute, pipeline);
            d.cmd_push_constants(cmd, self.layout, vk::ShaderStageFlags::COMPUTE, 0, bytemuck::bytes_of(&p));
            d.cmd_dispatch(cmd, range.len() as u32, 1, 1);
        };
        let bind = |set: usize| d.cmd_bind_descriptor_sets(cmd, compute, self.layout, 0, &[pyramid.sets[set]], &[]);
        let shader_write = (S::COMPUTE_SHADER, A::SHADER_STORAGE_WRITE);
        let shader_both = (S::COMPUTE_SHADER, A::SHADER_STORAGE_READ | A::SHADER_STORAGE_WRITE);
        let to_draw = (S::DRAW_INDIRECT | S::VERTEX_SHADER, A::INDIRECT_COMMAND_READ | A::SHADER_STORAGE_READ);

        // Both frames in flight share these buffers. The one before may still be drawing from them,
        // or copying its counts.
        let old = A::SHADER_STORAGE_WRITE | A::TRANSFER_WRITE;
        wait(
            (S::DRAW_INDIRECT | S::VERTEX_SHADER | S::COMPUTE_SHADER | S::ALL_TRANSFER, old),
            (S::COMPUTE_SHADER | S::ALL_TRANSFER, shader_both.1 | A::TRANSFER_WRITE),
        );
        d.cmd_fill_buffer(cmd, counts.raw, 0, vk::WHOLE_SIZE, 0);
        wait((S::ALL_TRANSFER, A::TRANSFER_WRITE), shader_both);

        run(self.choose_walls, &cut.walls);
        wait(shader_write, to_draw);

        // The walls, exactly as they will be drawn again, or the pyramid would not fit them.
        let depth = vk::ImageAspectFlags::DEPTH;
        let tests = S::EARLY_FRAGMENT_TESTS | S::LATE_FRAGMENT_TESTS;
        let (raw, area) = (targets.depth_ms.raw, vk::Rect2D { offset: vk::Offset2D::default(), extent: targets.extent });
        // The frame before used it last to draw the city.
        let old: Use = (tests | S::COLOR_ATTACHMENT_OUTPUT, A::DEPTH_STENCIL_ATTACHMENT_WRITE, L::UNDEFINED);
        let drawn = A::DEPTH_STENCIL_ATTACHMENT_READ | A::DEPTH_STENCIL_ATTACHMENT_WRITE;
        image(barrier(raw, depth, old, (tests, drawn, L::ATTACHMENT_OPTIMAL)));
        // Cleared to 0, which is infinitely far away.
        let attachment = vk::RenderingAttachmentInfo::default()
            .image_view(targets.depth_ms.view)
            .image_layout(L::ATTACHMENT_OPTIMAL)
            .load_op(vk::AttachmentLoadOp::CLEAR)
            .store_op(vk::AttachmentStoreOp::STORE);
        let info = vk::RenderingInfo::default().render_area(area).layer_count(1).depth_attachment(&attachment);
        d.cmd_begin_rendering(cmd, &info);
        if !cut.walls.is_empty() {
            let stride = size_of::<Indirect>() as u32;
            d.cmd_set_viewport(cmd, 0, &[viewport(area.extent, true)]);
            d.cmd_set_scissor(cmd, 0, &[area]);
            d.cmd_bind_pipeline(cmd, vk::PipelineBindPoint::GRAPHICS, self.draw_walls);
            d.cmd_bind_index_buffer(cmd, *indices, 0, vk::IndexType::UINT32);
            push(d, cmd, pipelines, *frame, [0.0, cut.walls.start as f32, 1.0]);
            d.cmd_draw_indexed_indirect(cmd, commands.raw, cut.walls.start as u64 * stride as u64, cut.walls.len() as u32, stride);
        }
        d.cmd_end_rendering(cmd);
        let stored: Use = (tests, A::DEPTH_STENCIL_ATTACHMENT_WRITE, L::ATTACHMENT_OPTIMAL);
        image(barrier(raw, depth, stored, (S::COMPUTE_SHADER, A::SHADER_SAMPLED_READ, L::READ_ONLY_OPTIMAL)));

        // The pyramid, from the foot up. The frame before may still be reading it.
        let all = whole(vk::ImageAspectFlags::COLOR).level_count(vk::REMAINING_MIP_LEVELS);
        let old: Use = (shader_write.0, shader_write.1, L::UNDEFINED);
        let empty: Use = (shader_both.0, shader_both.1, L::GENERAL);
        image(barrier(pyramid.image.raw, vk::ImageAspectFlags::COLOR, old, empty).subresource_range(all));
        let side = |length: u32, level: usize| (length >> level).max(1).div_ceil(8);
        for level in 0..pyramid.levels.len() {
            d.cmd_bind_pipeline(cmd, compute, if level == 0 { self.first } else { self.next });
            bind(level);
            d.cmd_dispatch(cmd, side(pyramid.image.extent.width, level), side(pyramid.image.extent.height, level), 1);
            // For the next level, or for the sifting, which also goes on counting.
            wait(shader_write, (shader_both.0, shader_both.1 | A::SHADER_SAMPLED_READ));
        }

        bind(pyramid.levels.len());
        run(self.sift, &(cut.opaque.start.min(cut.glass.start)..cut.opaque.end.max(cut.glass.end)));
        wait(shader_write, (to_draw.0 | S::COPY, to_draw.1 | A::TRANSFER_READ));

        let region = [vk::BufferCopy { src_offset: 0, dst_offset: 0, size: size_of::<Sifted>() as u64 }];
        d.cmd_copy_buffer(cmd, counts.raw, self.slots[slot].counts.raw, &region);
        wait((S::COPY, A::TRANSFER_WRITE), (S::HOST, A::HOST_READ));
    }

    /// The GPU must be idle.
    pub fn destroy(mut self, gpu: &mut Gpu) {
        self.let_go(gpu);
        for b in [self.commands.take(), self.places.take(), self.counts.take()].into_iter().flatten() {
            gpu.free_buffer(b);
        }
        for s in self.slots.drain(..) {
            gpu.free_buffer(s.batches);
            gpu.free_buffer(s.counts);
        }
        // SAFETY: guaranteed idle by the caller. What was never made is null, and ignored.
        unsafe {
            for p in [self.choose_walls, self.draw_walls, self.first, self.next, self.sift] {
                gpu.device.destroy_pipeline(p, None);
            }
            gpu.device.destroy_sampler(self.sampler, None);
            gpu.device.destroy_pipeline_layout(self.layout, None);
            gpu.device.destroy_descriptor_set_layout(self.set_layout, None);
        }
    }
}

/// What `Hiding::record` needs of everybody else.
pub struct With<'a> {
    /// Address of the frame's data.
    pub frame: u64,
    pub targets: &'a Targets,
    pub pipelines: &'a Pipelines,
    pub indices: vk::Buffer,
}

/// What this graphics card cannot do, if anything. All of it is common, and most of it is promised
/// by Vulkan itself.
fn missing(gpu: &Gpu) -> Option<String> {
    // SAFETY: plain questions to a living instance.
    unsafe {
        let families = gpu.instance.get_physical_device_queue_family_properties(gpu.physical);
        let limits = gpu.instance.get_physical_device_properties(gpu.physical).limits;
        let format = gpu.instance.get_physical_device_format_properties(gpu.physical, vk::Format::R32_SFLOAT);
        let usable = vk::FormatFeatureFlags::STORAGE_IMAGE | vk::FormatFeatureFlags::SAMPLED_IMAGE;
        let what = [
            (families[gpu.family as usize].queue_flags.contains(vk::QueueFlags::COMPUTE), "compute shaders beside drawing"),
            (limits.sampled_image_depth_sample_counts.contains(SAMPLES), "reading depth with several samples"),
            (format.optimal_tiling_features.contains(usable), "writing depth from a shader"),
            (limits.max_compute_work_group_count[0] >= MAX_BATCHES as u32, "enough groups"),
            (limits.max_draw_indirect_count >= MAX_BATCHES as u32, "enough draws at once"),
        ];
        what.into_iter().find(|(has, _)| !has).map(|(_, what)| format!("this graphics card lacks {what}"))
    }
}

unsafe fn compute_pipeline(d: &ash::Device, layout: vk::PipelineLayout, code: &[u8]) -> Fallible<vk::Pipeline> {
    let words = read_spv(&mut Cursor::new(code)).map_err(|e| format!("shader: {e}"))?;
    let module =
        d.create_shader_module(&vk::ShaderModuleCreateInfo::default().code(&words), None).map_err(vk_err("shader"))?;
    let stage =
        vk::PipelineShaderStageCreateInfo::default().stage(vk::ShaderStageFlags::COMPUTE).module(module).name(c"main");
    let info = vk::ComputePipelineCreateInfo::default().stage(stage).layout(layout);
    let made = d.create_compute_pipelines(vk::PipelineCache::null(), &[info], None);
    d.destroy_shader_module(module, None);
    Ok(made.map_err(|(_, e)| format!("building a pipeline: {e}"))?[0])
}
