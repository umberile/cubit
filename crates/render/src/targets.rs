//! Pipelines, and the images a frame passes through on its way to the screen.

use crate::gpu::{vk_err, Fallible, Gpu, Image};
use crate::styles::{look, spirv};
use ash::{util::read_spv, vk};
use cubit_world::Style;
use std::io::Cursor;

pub const HDR: vk::Format = vk::Format::R16G16B16A16_SFLOAT;
pub const NORMAL: vk::Format = vk::Format::A2B10G10R10_UNORM_PACK32;
pub const DEPTH: vk::Format = vk::Format::D32_SFLOAT;
pub const AO: vk::Format = vk::Format::R8_UNORM;
pub const SHAFTS: vk::Format = vk::Format::R16G16_SFLOAT;
pub const BLOOM: vk::Format = vk::Format::B10G11R11_UFLOAT_PACK32;
pub const SAMPLES: vk::SampleCountFlags = vk::SampleCountFlags::TYPE_4;
const BLOOM_LEVELS: u32 = 6;
/// Images a screen pass can read.
/// Five pictures, then the shadow map with and without comparison.
const BINDINGS: u32 = 7;
/// Shadow map size and number of cascades. The count is also written in the shaders.
pub const SHADOW_SIZE: u32 = 2048;
pub const CASCADES: usize = 4;
/// The last layer of the shadow map belongs to the lamp.
pub const LAMP_LAYER: usize = CASCADES;
const SHADOW_LAYERS: u32 = CASCADES as u32 + 1;
/// A pointer to the frame's data, then one `vec4`. A page has two pointers with its size between them.
pub const PUSH_SIZE: u32 = 24;
pub const PUSH_STAGES: vk::ShaderStageFlags =
    vk::ShaderStageFlags::from_raw(vk::ShaderStageFlags::VERTEX.as_raw() | vk::ShaderStageFlags::FRAGMENT.as_raw());

pub struct StylePipelines {
    pub surface: vk::Pipeline,
    pub glass: Option<vk::Pipeline>,
    pub air: vk::Pipeline,
    pub shafts: Option<vk::Pipeline>,
    pub hand: Option<vk::Pipeline>,
    pub gilded: bool,
}

pub struct Pipelines {
    pub layout: vk::PipelineLayout,
    pub set_layout: vk::DescriptorSetLayout,
    /// In the order of `Style::ALL`.
    pub styles: Vec<StylePipelines>,
    pub shadow: vk::Pipeline,
    pub occlusion: vk::Pipeline,
    pub bloom_down: vk::Pipeline,
    pub bloom_up: vk::Pipeline,
    pub stretch: vk::Pipeline,
    pub page: vk::Pipeline,
    pub sampler: vk::Sampler,
    pub shadow_sampler: vk::Sampler,
}

/// What kind of drawing a pipeline does.
#[derive(Clone, Copy, PartialEq)]
pub enum Kind {
    Scene,
    /// Like a scene, but only its depth.
    Walls,
    Shadow,
    Screen,
    ScreenAdd,
    Page,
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
                        .set_layouts(&[set_layout])
                        .push_constant_ranges(std::slice::from_ref(&push)),
                    None,
                )
                .map_err(vk_err("pipeline layout"))?;
            let clamp = vk::SamplerAddressMode::CLAMP_TO_EDGE;
            let linear = vk::SamplerCreateInfo::default()
                .mag_filter(vk::Filter::LINEAR)
                .min_filter(vk::Filter::LINEAR)
                .address_mode_u(clamp)
                .address_mode_v(clamp)
                .address_mode_w(clamp);
            let sampler = d.create_sampler(&linear, None).map_err(vk_err("sampler"))?;
            let shadow_sampler = d
                .create_sampler(&linear.compare_enable(true).compare_op(vk::CompareOp::LESS_OR_EQUAL), None)
                .map_err(vk_err("sampler"))?;

            let (scene, screen) = (spirv!("scene.vert"), spirv!("screen.vert"));
            let build = |vert, frag, formats: &[vk::Format], kind| pipeline(gpu, layout, vert, frag, formats, kind);
            let mut styles = Vec::new();
            for style in Style::ALL {
                let look = look(style);
                styles.push(StylePipelines {
                    surface: build(scene, Some(look.surface), &[HDR, NORMAL], Kind::Scene)?,
                    glass: match look.glass {
                        Some(g) => Some(build(scene, Some(g.shader), &[HDR, NORMAL], Kind::Scene)?),
                        None => None,
                    },
                    air: build(screen, Some(look.air), &[output], Kind::Screen)?,
                    shafts: match look.shafts {
                        Some(shader) => Some(build(screen, Some(shader), &[SHAFTS], Kind::Screen)?),
                        None => None,
                    },
                    hand: match look.hand {
                        Some(shader) => Some(build(spirv!("hand.vert"), Some(shader), &[HDR, NORMAL], Kind::Scene)?),
                        None => None,
                    },
                    gilded: look.gilded,
                });
            }
            Ok(Pipelines {
                styles,
                shadow: build(scene, None, &[], Kind::Shadow)?,
                occlusion: build(screen, Some(spirv!("occlusion.frag")), &[AO], Kind::Screen)?,
                bloom_down: build(screen, Some(spirv!("bloom_down.frag")), &[BLOOM], Kind::Screen)?,
                bloom_up: build(screen, Some(spirv!("bloom_up.frag")), &[BLOOM], Kind::ScreenAdd)?,
                stretch: build(screen, Some(spirv!("stretch.frag")), &[output], Kind::Screen)?,
                page: build(spirv!("page.vert"), Some(spirv!("page.frag")), &[output], Kind::Page)?,
                layout,
                set_layout,
                sampler,
                shadow_sampler,
            })
        }
    }

    pub fn destroy(&self, gpu: &Gpu) {
        let styled = self.styles.iter().flat_map(|s| [Some(s.surface), s.glass, Some(s.air), s.shafts, s.hand]).flatten();
        // SAFETY: the caller has waited for the GPU to go idle.
        unsafe {
            for p in styled.chain([self.shadow, self.occlusion, self.bloom_down, self.bloom_up, self.stretch, self.page]) {
                gpu.device.destroy_pipeline(p, None);
            }
            gpu.device.destroy_sampler(self.sampler, None);
            gpu.device.destroy_sampler(self.shadow_sampler, None);
            gpu.device.destroy_pipeline_layout(self.layout, None);
            gpu.device.destroy_descriptor_set_layout(self.set_layout, None);
        }
    }
}

pub unsafe fn pipeline(
    gpu: &Gpu,
    layout: vk::PipelineLayout,
    vert: &[u8],
    frag: Option<&[u8]>,
    formats: &[vk::Format],
    kind: Kind,
) -> Fallible<vk::Pipeline> {
    let d = &gpu.device;
    let module = |bytes: &[u8]| {
        let words = read_spv(&mut Cursor::new(bytes)).map_err(|e| format!("shader: {e}"))?;
        d.create_shader_module(&vk::ShaderModuleCreateInfo::default().code(&words), None).map_err(vk_err("shader"))
    };
    let scene = matches!(kind, Kind::Scene | Kind::Walls);
    let shadow = kind == Kind::Shadow;
    let mut stages = vec![(vk::ShaderStageFlags::VERTEX, module(vert)?)];
    if let Some(frag) = frag {
        stages.push((vk::ShaderStageFlags::FRAGMENT, module(frag)?));
    }
    let modules = stages.clone();
    let stages: Vec<_> = stages
        .into_iter()
        .map(|(stage, m)| vk::PipelineShaderStageCreateInfo::default().stage(stage).module(m).name(c"main"))
        .collect();
    // Vertices are read straight from buffers, so there is no vertex input.
    let vertex_input = vk::PipelineVertexInputStateCreateInfo::default();
    let assembly =
        vk::PipelineInputAssemblyStateCreateInfo::default().topology(vk::PrimitiveTopology::TRIANGLE_LIST);
    let viewport = vk::PipelineViewportStateCreateInfo::default().viewport_count(1).scissor_count(1);
    let raster = vk::PipelineRasterizationStateCreateInfo::default()
        .polygon_mode(vk::PolygonMode::FILL)
        .cull_mode(if scene { vk::CullModeFlags::BACK } else { vk::CullModeFlags::NONE })
        .front_face(vk::FrontFace::COUNTER_CLOCKWISE)
        // Shadow maps lean away from the light a little, so that surfaces do not shade themselves.
        .depth_bias_enable(shadow)
        .depth_bias_slope_factor(1.5)
        .line_width(1.0);
    let samples = vk::PipelineMultisampleStateCreateInfo::default().rasterization_samples(if scene {
        SAMPLES
    } else {
        vk::SampleCountFlags::TYPE_1
    });
    // Reversed depth: near is 1, infinity is 0. It keeps precision across thousands of kilometres.
    // Shadow maps are orthographic, where that makes no difference, and use the usual order.
    let depth = vk::PipelineDepthStencilStateCreateInfo::default()
        .depth_test_enable(scene || shadow)
        .depth_write_enable(scene || shadow)
        .depth_compare_op(if shadow { vk::CompareOp::LESS } else { vk::CompareOp::GREATER });
    let mut attachment =
        vk::PipelineColorBlendAttachmentState::default().color_write_mask(vk::ColorComponentFlags::RGBA);
    if kind == Kind::ScreenAdd {
        attachment = attachment
            .blend_enable(true)
            .src_color_blend_factor(vk::BlendFactor::ONE)
            .dst_color_blend_factor(vk::BlendFactor::ONE)
            .color_blend_op(vk::BlendOp::ADD)
            .src_alpha_blend_factor(vk::BlendFactor::ONE)
            .dst_alpha_blend_factor(vk::BlendFactor::ONE)
            .alpha_blend_op(vk::BlendOp::ADD);
    }
    if kind == Kind::Page {
        attachment = attachment
            .blend_enable(true)
            .src_color_blend_factor(vk::BlendFactor::SRC_ALPHA)
            .dst_color_blend_factor(vk::BlendFactor::ONE_MINUS_SRC_ALPHA)
            .color_blend_op(vk::BlendOp::ADD)
            .src_alpha_blend_factor(vk::BlendFactor::ZERO)
            .dst_alpha_blend_factor(vk::BlendFactor::ONE)
            .alpha_blend_op(vk::BlendOp::ADD);
    }
    let attachments = vec![attachment; formats.len()];
    let blend = vk::PipelineColorBlendStateCreateInfo::default().attachments(&attachments);
    let dynamic = vk::PipelineDynamicStateCreateInfo::default()
        .dynamic_states(&[vk::DynamicState::VIEWPORT, vk::DynamicState::SCISSOR]);
    let mut rendering = vk::PipelineRenderingCreateInfo::default().color_attachment_formats(formats);
    if scene || shadow {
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
    for (_, m) in modules {
        d.destroy_shader_module(m, None);
    }
    Ok(made?[0])
}

/// Everything whose size follows the picture's.
pub struct Targets {
    pub extent: vk::Extent2D,
    /// Whether `depth_ms` can be read, which hiding needs. Some cards draw faster if it cannot.
    pub readable: bool,
    /// The finished picture, if it is smaller than the window and has to be stretched, and how to read it.
    pub picture: Option<(Image, vk::DescriptorSet)>,
    pub color_ms: Image,
    pub normal_ms: Image,
    pub depth_ms: Image,
    pub color: Image,
    pub normal: Image,
    pub depth: Image,
    pub ao: Image,
    /// Sunlight in the air, and how much gets through it.
    pub shafts: Image,
    /// The opaque picture, for glass to look through.
    pub behind_color: Image,
    pub behind_depth: Image,
    pub bloom: Vec<Image>,
    descriptors: vk::DescriptorPool,
    pub occlusion_set: vk::DescriptorSet,
    pub glass_set: vk::DescriptorSet,
    pub color_set: vk::DescriptorSet,
    pub bloom_sets: Vec<vk::DescriptorSet>,
    pub composite_set: vk::DescriptorSet,
    /// The same, with the shafts in place of the normals.
    pub shafts_set: vk::DescriptorSet,
}

impl Targets {
    /// `stretched` is the format of a window larger than the picture.
    pub fn new(
        gpu: &mut Gpu,
        p: &Pipelines,
        shadow: &Shadow,
        extent: vk::Extent2D,
        stretched: Option<vk::Format>,
        readable: bool,
    ) -> Fallible<Self> {
        use vk::ImageUsageFlags as U;
        let one = vk::SampleCountFlags::TYPE_1;
        let sampled = U::COLOR_ATTACHMENT | U::SAMPLED;
        let color_ms = gpu.image("color x4", HDR, extent, SAMPLES, U::COLOR_ATTACHMENT)?;
        let normal_ms = gpu.image("normal x4", NORMAL, extent, SAMPLES, U::COLOR_ATTACHMENT)?;
        let more = if readable { U::SAMPLED } else { U::empty() };
        let depth_ms = gpu.image("depth x4", DEPTH, extent, SAMPLES, U::DEPTH_STENCIL_ATTACHMENT | more)?;
        let color = gpu.image("color", HDR, extent, one, sampled)?;
        let normal = gpu.image("normal", NORMAL, extent, one, sampled)?;
        let depth = gpu.image("depth", DEPTH, extent, one, U::DEPTH_STENCIL_ATTACHMENT | U::SAMPLED)?;
        let behind_color = gpu.image("colour behind glass", HDR, extent, one, sampled)?;
        let behind_depth =
            gpu.image("depth behind glass", DEPTH, extent, one, U::DEPTH_STENCIL_ATTACHMENT | U::SAMPLED)?;
        let ao = gpu.image("occlusion", AO, extent, one, sampled)?;
        let shafts = gpu.image("shafts", SHAFTS, vk::Extent2D { width: extent.width.div_ceil(2), height: extent.height.div_ceil(2) }, one, sampled)?;
        let mut bloom = Vec::new();
        for i in 1..=BLOOM_LEVELS {
            let e = vk::Extent2D { width: (extent.width >> i).max(1), height: (extent.height >> i).max(1) };
            bloom.push(gpu.image("bloom", BLOOM, e, one, sampled)?);
        }

        let picture = match stretched {
            Some(format) => Some(gpu.image("picture", format, extent, one, sampled)?),
            None => None,
        };

        // SAFETY: the sets only name images owned by this struct, which outlive them.
        unsafe {
            let count = 6 + BLOOM_LEVELS;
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
                // Unused picture bindings repeat the last image so that every binding is valid.
                let infos: Vec<_> = (0..BINDINGS as usize)
                    .map(|i| {
                        let (sampler, image_view) = match BINDINGS as usize - i {
                            2 => (p.shadow_sampler, shadow.image.view),
                            1 => (p.sampler, shadow.image.view),
                            _ => (p.sampler, images[i.min(images.len() - 1)].view),
                        };
                        vk::DescriptorImageInfo { sampler, image_view, image_layout: vk::ImageLayout::READ_ONLY_OPTIMAL }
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
                glass_set: set(&[&behind_color, &behind_depth])?,
                color_set: set(&[&color])?,
                bloom_sets: bloom.iter().map(|b| set(&[b])).collect::<Fallible<_>>()?,
                composite_set: set(&[&color, &depth, &ao, &bloom[0], &normal])?,
                shafts_set: set(&[&color, &depth, &ao, &bloom[0], &shafts])?,
                picture: match picture {
                    Some(image) => {
                        let set = set(&[&image])?;
                        Some((image, set))
                    }
                    None => None,
                },
                extent,
                readable,
                color_ms,
                normal_ms,
                depth_ms,
                color,
                normal,
                depth,
                ao,
                shafts,
                behind_color,
                behind_depth,
                bloom,
                descriptors,
            })
        }
    }

    /// The caller must make sure the GPU has finished with these.
    pub fn destroy(self, gpu: &mut Gpu) {
        // SAFETY: guaranteed idle by the caller.
        unsafe { gpu.device.destroy_descriptor_pool(self.descriptors, None) };
        for i in [self.color_ms, self.normal_ms, self.depth_ms, self.color, self.normal, self.depth, self.ao, self.shafts] {
            gpu.free_image(i);
        }
        if let Some((image, _)) = self.picture {
            gpu.free_image(image);
        }
        gpu.free_image(self.behind_color);
        gpu.free_image(self.behind_depth);
        for i in self.bloom {
            gpu.free_image(i);
        }
    }
}

/// The shadow map, for styles with a sun.
pub struct Shadow {
    pub image: Image,
    pub layers: Vec<vk::ImageView>,
}

impl Shadow {
    pub fn new(gpu: &mut Gpu) -> Fallible<Self> {
        let image = gpu.image_array(
            "shadows",
            DEPTH,
            vk::Extent2D { width: SHADOW_SIZE, height: SHADOW_SIZE },
            vk::SampleCountFlags::TYPE_1,
            vk::ImageUsageFlags::DEPTH_STENCIL_ATTACHMENT | vk::ImageUsageFlags::SAMPLED,
            SHADOW_LAYERS,
        )?;
        let layers = (0..SHADOW_LAYERS)
            .map(|i| gpu.array_view(image.raw, DEPTH, i, 1, false))
            .collect::<Fallible<_>>()?;
        Ok(Shadow { image, layers })
    }

    /// The caller must make sure the GPU has finished with this.
    pub fn destroy(self, gpu: &mut Gpu) {
        for v in self.layers {
            // SAFETY: guaranteed idle by the caller.
            unsafe { gpu.device.destroy_image_view(v, None) };
        }
        gpu.free_image(self.image);
    }
}
