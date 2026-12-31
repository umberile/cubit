//! Pipelines, and the images a frame passes through on its way to the screen.

use crate::gpu::{vk_err, Fallible, Gpu, Image};
use ash::{util::read_spv, vk};
use std::io::Cursor;

pub const HDR: vk::Format = vk::Format::R16G16B16A16_SFLOAT;
pub const NORMAL: vk::Format = vk::Format::A2B10G10R10_UNORM_PACK32;
pub const DEPTH: vk::Format = vk::Format::D32_SFLOAT;
pub const AO: vk::Format = vk::Format::R8_UNORM;
pub const BLOOM: vk::Format = vk::Format::B10G11R11_UFLOAT_PACK32;
pub const SAMPLES: vk::SampleCountFlags = vk::SampleCountFlags::TYPE_4;
const BLOOM_LEVELS: u32 = 6;
/// Images a screen pass can read.
const BINDINGS: u32 = 4;
/// A pointer to the frame's data, then one `vec4`.
pub const PUSH_SIZE: u32 = 24;
pub const PUSH_STAGES: vk::ShaderStageFlags =
    vk::ShaderStageFlags::from_raw(vk::ShaderStageFlags::VERTEX.as_raw() | vk::ShaderStageFlags::FRAGMENT.as_raw());

macro_rules! spirv {
    ($name:literal) => {
        include_bytes!(concat!(env!("OUT_DIR"), "/", $name, ".spv"))
    };
}

pub struct Pipelines {
    pub layout: vk::PipelineLayout,
    pub set_layout: vk::DescriptorSetLayout,
    pub scene: vk::Pipeline,
    pub occlusion: vk::Pipeline,
    pub bloom_down: vk::Pipeline,
    pub bloom_up: vk::Pipeline,
    pub composite: vk::Pipeline,
    pub sampler: vk::Sampler,
}

impl Pipelines {
    pub fn new(gpu: &Gpu, output: vk::Format) -> Fallible<Self> {
        let d = &gpu.device;
        // SAFETY: plain object creation from data that outlives each call.
        unsafe {
            let bindings: Vec<_> = (0..BINDINGS)
                .map(|i| {
                    vk::DescriptorSetLayoutBinding::default()
                        .binding(i)
                        .descriptor_type(vk::DescriptorType::COMBINED_IMAGE_SAMPLER)
                        .descriptor_count(1)
                        .stage_flags(vk::ShaderStageFlags::FRAGMENT)
                })
                .collect();
            let set_layout = d
                .create_descriptor_set_layout(&vk::DescriptorSetLayoutCreateInfo::default().bindings(&bindings), None)
                .map_err(vk_err("descriptor layout"))?;
            let push = vk::PushConstantRange { stage_flags: PUSH_STAGES, offset: 0, size: PUSH_SIZE };
            let layout = d
                .create_pipeline_layout(
                    &vk::PipelineLayoutCreateInfo::default()
                        .set_layouts(std::slice::from_ref(&set_layout))
                        .push_constant_ranges(std::slice::from_ref(&push)),
                    None,
                )
                .map_err(vk_err("pipeline layout"))?;
            let sampler = d
                .create_sampler(
                    &vk::SamplerCreateInfo::default()
                        .mag_filter(vk::Filter::LINEAR)
                        .min_filter(vk::Filter::LINEAR)
                        .address_mode_u(vk::SamplerAddressMode::CLAMP_TO_EDGE)
                        .address_mode_v(vk::SamplerAddressMode::CLAMP_TO_EDGE)
                        .address_mode_w(vk::SamplerAddressMode::CLAMP_TO_EDGE),
                    None,
                )
                .map_err(vk_err("sampler"))?;

            let screen = |frag: &[u8], format, add| pipeline(gpu, layout, spirv!("screen.vert"), frag, &[format], false, add);
            Ok(Pipelines {
                scene: pipeline(gpu, layout, spirv!("scene.vert"), spirv!("scene.frag"), &[HDR, NORMAL], true, false)?,
                occlusion: screen(spirv!("occlusion.frag"), AO, false)?,
                bloom_down: screen(spirv!("bloom_down.frag"), BLOOM, false)?,
                bloom_up: screen(spirv!("bloom_up.frag"), BLOOM, true)?,
                composite: screen(spirv!("composite.frag"), output, false)?,
                layout,
                set_layout,
                sampler,
            })
        }
    }

    pub fn destroy(&self, gpu: &Gpu) {
        // SAFETY: the caller has waited for the GPU to go idle.
        unsafe {
            for p in [self.scene, self.occlusion, self.bloom_down, self.bloom_up, self.composite] {
                gpu.device.destroy_pipeline(p, None);
            }
            gpu.device.destroy_sampler(self.sampler, None);
            gpu.device.destroy_pipeline_layout(self.layout, None);
            gpu.device.destroy_descriptor_set_layout(self.set_layout, None);
        }
    }
}

unsafe fn pipeline(
    gpu: &Gpu,
    layout: vk::PipelineLayout,
    vert: &[u8],
    frag: &[u8],
    formats: &[vk::Format],
    scene: bool,
    add: bool,
) -> Fallible<vk::Pipeline> {
    let d = &gpu.device;
    let module = |bytes: &[u8]| {
        let words = read_spv(&mut Cursor::new(bytes)).map_err(|e| format!("shader: {e}"))?;
        d.create_shader_module(&vk::ShaderModuleCreateInfo::default().code(&words), None).map_err(vk_err("shader"))
    };
    let (vs, fs) = (module(vert)?, module(frag)?);
    let stages = [
        vk::PipelineShaderStageCreateInfo::default().stage(vk::ShaderStageFlags::VERTEX).module(vs).name(c"main"),
        vk::PipelineShaderStageCreateInfo::default().stage(vk::ShaderStageFlags::FRAGMENT).module(fs).name(c"main"),
    ];
    // Vertices are read straight from buffers, so there is no vertex input.
    let vertex_input = vk::PipelineVertexInputStateCreateInfo::default();
    let assembly =
        vk::PipelineInputAssemblyStateCreateInfo::default().topology(vk::PrimitiveTopology::TRIANGLE_LIST);
    let viewport = vk::PipelineViewportStateCreateInfo::default().viewport_count(1).scissor_count(1);
    let raster = vk::PipelineRasterizationStateCreateInfo::default()
        .polygon_mode(vk::PolygonMode::FILL)
        .cull_mode(if scene { vk::CullModeFlags::BACK } else { vk::CullModeFlags::NONE })
        .front_face(vk::FrontFace::COUNTER_CLOCKWISE)
        .line_width(1.0);
    let samples = vk::PipelineMultisampleStateCreateInfo::default().rasterization_samples(if scene {
        SAMPLES
    } else {
        vk::SampleCountFlags::TYPE_1
    });
    // Reversed depth: near is 1, infinity is 0. It keeps precision across thousands of kilometres.
    let depth = vk::PipelineDepthStencilStateCreateInfo::default()
        .depth_test_enable(scene)
        .depth_write_enable(scene)
        .depth_compare_op(vk::CompareOp::GREATER);
    let mut attachment =
        vk::PipelineColorBlendAttachmentState::default().color_write_mask(vk::ColorComponentFlags::RGBA);
    if add {
        attachment = attachment
            .blend_enable(true)
            .src_color_blend_factor(vk::BlendFactor::ONE)
            .dst_color_blend_factor(vk::BlendFactor::ONE)
            .color_blend_op(vk::BlendOp::ADD)
            .src_alpha_blend_factor(vk::BlendFactor::ONE)
            .dst_alpha_blend_factor(vk::BlendFactor::ONE)
            .alpha_blend_op(vk::BlendOp::ADD);
    }
    let attachments = vec![attachment; formats.len()];
    let blend = vk::PipelineColorBlendStateCreateInfo::default().attachments(&attachments);
    let dynamic = vk::PipelineDynamicStateCreateInfo::default()
        .dynamic_states(&[vk::DynamicState::VIEWPORT, vk::DynamicState::SCISSOR]);
    let mut rendering = vk::PipelineRenderingCreateInfo::default().color_attachment_formats(formats);
    if scene {
        rendering = rendering.depth_attachment_format(DEPTH);
    }
    let info = vk::GraphicsPipelineCreateInfo::default()
        .stages(&stages)
        .vertex_input_state(&vertex_input)
        .input_assembly_state(&assembly)
        .viewport_state(&viewport)
        .rasterization_state(&raster)
        .multisample_state(&samples)
        .depth_stencil_state(&depth)
        .color_blend_state(&blend)
        .dynamic_state(&dynamic)
        .layout(layout)
        .push_next(&mut rendering);
    let made = d
        .create_graphics_pipelines(vk::PipelineCache::null(), &[info], None)
        .map_err(|(_, e)| format!("building a pipeline: {e}"));
    d.destroy_shader_module(vs, None);
    d.destroy_shader_module(fs, None);
    Ok(made?[0])
}

/// Everything whose size follows the window.
pub struct Targets {
    pub extent: vk::Extent2D,
    pub color_ms: Image,
    pub normal_ms: Image,
    pub depth_ms: Image,
    pub color: Image,
    pub normal: Image,
    pub depth: Image,
    pub ao: Image,
    pub bloom: Vec<Image>,
    descriptors: vk::DescriptorPool,
    pub occlusion_set: vk::DescriptorSet,
    pub color_set: vk::DescriptorSet,
    pub bloom_sets: Vec<vk::DescriptorSet>,
    pub composite_set: vk::DescriptorSet,
}

impl Targets {
    pub fn new(gpu: &mut Gpu, p: &Pipelines, extent: vk::Extent2D) -> Fallible<Self> {
        use vk::ImageUsageFlags as U;
        let one = vk::SampleCountFlags::TYPE_1;
        let sampled = U::COLOR_ATTACHMENT | U::SAMPLED;
        let transient = U::TRANSIENT_ATTACHMENT;
        let color_ms = gpu.image("color x4", HDR, extent, SAMPLES, U::COLOR_ATTACHMENT | transient)?;
        let normal_ms = gpu.image("normal x4", NORMAL, extent, SAMPLES, U::COLOR_ATTACHMENT | transient)?;
        let depth_ms = gpu.image("depth x4", DEPTH, extent, SAMPLES, U::DEPTH_STENCIL_ATTACHMENT | transient)?;
        let color = gpu.image("color", HDR, extent, one, sampled)?;
        let normal = gpu.image("normal", NORMAL, extent, one, sampled)?;
        let depth = gpu.image("depth", DEPTH, extent, one, U::DEPTH_STENCIL_ATTACHMENT | U::SAMPLED)?;
        let ao = gpu.image("occlusion", AO, extent, one, sampled)?;
        let mut bloom = Vec::new();
        for i in 1..=BLOOM_LEVELS {
            let e = vk::Extent2D { width: (extent.width >> i).max(1), height: (extent.height >> i).max(1) };
            bloom.push(gpu.image("bloom", BLOOM, e, one, sampled)?);
        }

        // SAFETY: the sets only name images owned by this struct, which outlive them.
        unsafe {
            let count = 3 + BLOOM_LEVELS;
            let size = vk::DescriptorPoolSize {
                ty: vk::DescriptorType::COMBINED_IMAGE_SAMPLER,
                descriptor_count: count * BINDINGS,
            };
            let descriptors = gpu
                .device
                .create_descriptor_pool(
                    &vk::DescriptorPoolCreateInfo::default().max_sets(count).pool_sizes(std::slice::from_ref(&size)),
                    None,
                )
                .map_err(vk_err("descriptor pool"))?;
            let set = |images: &[&Image]| -> Fallible<vk::DescriptorSet> {
                let set = gpu
                    .device
                    .allocate_descriptor_sets(
                        &vk::DescriptorSetAllocateInfo::default()
                            .descriptor_pool(descriptors)
                            .set_layouts(std::slice::from_ref(&p.set_layout)),
                    )
                    .map_err(vk_err("descriptor set"))?[0];
                // Unused bindings repeat the last image so that every binding is valid.
                let infos: Vec<_> = (0..BINDINGS as usize)
                    .map(|i| vk::DescriptorImageInfo {
                        sampler: p.sampler,
                        image_view: images[i.min(images.len() - 1)].view,
                        image_layout: vk::ImageLayout::READ_ONLY_OPTIMAL,
                    })
                    .collect();
                let write = vk::WriteDescriptorSet::default()
                    .dst_set(set)
                    .descriptor_type(vk::DescriptorType::COMBINED_IMAGE_SAMPLER)
                    .image_info(&infos);
                gpu.device.update_descriptor_sets(&[write], &[]);
                Ok(set)
            };
            Ok(Targets {
                occlusion_set: set(&[&depth, &normal])?,
                color_set: set(&[&color])?,
                bloom_sets: bloom.iter().map(|b| set(&[b])).collect::<Fallible<_>>()?,
                composite_set: set(&[&color, &depth, &ao, &bloom[0]])?,
                extent,
                color_ms,
                normal_ms,
                depth_ms,
                color,
                normal,
                depth,
                ao,
                bloom,
                descriptors,
            })
        }
    }

    /// The caller must make sure the GPU has finished with these.
    pub fn destroy(self, gpu: &mut Gpu) {
        // SAFETY: guaranteed idle by the caller.
        unsafe { gpu.device.destroy_descriptor_pool(self.descriptors, None) };
        for i in [self.color_ms, self.normal_ms, self.depth_ms, self.color, self.normal, self.depth, self.ao] {
            gpu.free_image(i);
        }
        for i in self.bloom {
            gpu.free_image(i);
        }
    }
}
