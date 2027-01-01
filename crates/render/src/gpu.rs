//! The Vulkan device, and the few kinds of resource the renderer uses.

use ash::{ext, khr, vk};
use gpu_allocator::vulkan::{Allocation, AllocationCreateDesc, AllocationScheme, Allocator, AllocatorCreateDesc};
use gpu_allocator::MemoryLocation;
use raw_window_handle::{RawDisplayHandle, RawWindowHandle};
use std::ffi::{c_void, CStr};
use std::mem::ManuallyDrop;

/// Something a player can be shown.
pub type Fallible<T> = Result<T, String>;

pub fn vk_err(what: &str) -> impl Fn(vk::Result) -> String + '_ {
    move |e| format!("{what}: {e}")
}

/// What the picture is drawn with, for people who have to find out why it is slow.
#[derive(Clone, Debug, Default)]
pub struct Hardware {
    pub name: String,
    pub kind: &'static str,
    pub driver: String,
    pub vulkan: String,
    /// Memory of the graphics card itself, in MB.
    pub memory: u64,
}

pub struct Gpu {
    // Declared before the device so that `Drop` below can order things by hand.
    pub allocator: ManuallyDrop<Allocator>,
    pub device: ash::Device,
    pub queue: vk::Queue,
    pub family: u32,
    pub physical: vk::PhysicalDevice,
    pub hardware: Hardware,
    /// Nanoseconds per timestamp tick, or 0 if this queue cannot measure time.
    pub tick: f32,
    pub surface: vk::SurfaceKHR,
    pub surface_fn: khr::surface::Instance,
    debug: Option<(ext::debug_utils::Instance, vk::DebugUtilsMessengerEXT)>,
    pub instance: ash::Instance,
    _entry: ash::Entry,
}

pub struct Buffer {
    pub raw: vk::Buffer,
    pub address: vk::DeviceAddress,
    allocation: Allocation,
}

impl Buffer {
    pub fn mapped(&mut self) -> &mut [u8] {
        self.allocation.mapped_slice_mut().expect("buffer is host visible")
    }
}

pub struct Image {
    pub raw: vk::Image,
    pub view: vk::ImageView,
    pub format: vk::Format,
    pub extent: vk::Extent2D,
    allocation: Allocation,
}

unsafe extern "system" fn on_message(
    severity: vk::DebugUtilsMessageSeverityFlagsEXT,
    _: vk::DebugUtilsMessageTypeFlagsEXT,
    data: *const vk::DebugUtilsMessengerCallbackDataEXT<'_>,
    _: *mut c_void,
) -> vk::Bool32 {
    if !data.is_null() && !(*data).p_message.is_null() {
        eprintln!("[vulkan {severity:?}] {}", CStr::from_ptr((*data).p_message).to_string_lossy());
    }
    vk::FALSE
}

impl Gpu {
    pub fn new(window: Option<(RawDisplayHandle, RawWindowHandle)>) -> Fallible<Gpu> {
        // SAFETY: standard Vulkan start-up; every handle is used only while its parent is alive.
        unsafe {
            let entry = ash::Entry::load()
                .map_err(|e| format!("Vulkan is not installed. Updating your graphics driver should fix it. ({e})"))?;

            let validation = c"VK_LAYER_KHRONOS_validation";
            let wants_validation = cfg!(debug_assertions) || std::env::var_os("CUBIT_VALIDATE").is_some();
            let layers = entry.enumerate_instance_layer_properties().unwrap_or_default();
            let validate =
                wants_validation && layers.iter().any(|l| l.layer_name_as_c_str() == Ok(validation));
            let layer_names = if validate { vec![validation.as_ptr()] } else { vec![] };

            let mut extensions = Vec::new();
            if let Some((display, _)) = window {
                extensions.extend_from_slice(
                    ash_window::enumerate_required_extensions(display).map_err(vk_err("window system"))?,
                );
            }
            if validate {
                extensions.push(ext::debug_utils::NAME.as_ptr());
            }
            let app = vk::ApplicationInfo::default().application_name(c"cubit").api_version(vk::API_VERSION_1_3);
            let instance = entry
                .create_instance(
                    &vk::InstanceCreateInfo::default()
                        .application_info(&app)
                        .enabled_layer_names(&layer_names)
                        .enabled_extension_names(&extensions),
                    None,
                )
                .map_err(vk_err("creating the Vulkan instance"))?;

            let debug = if validate {
                let f = ext::debug_utils::Instance::new(&entry, &instance);
                let info = vk::DebugUtilsMessengerCreateInfoEXT::default()
                    .message_severity(
                        vk::DebugUtilsMessageSeverityFlagsEXT::WARNING
                            | vk::DebugUtilsMessageSeverityFlagsEXT::ERROR,
                    )
                    .message_type(
                        vk::DebugUtilsMessageTypeFlagsEXT::VALIDATION
                            | vk::DebugUtilsMessageTypeFlagsEXT::GENERAL,
                    )
                    .pfn_user_callback(Some(on_message));
                let m = f.create_debug_utils_messenger(&info, None).map_err(vk_err("debug messenger"))?;
                Some((f, m))
            } else {
                None
            };

            let surface_fn = khr::surface::Instance::new(&entry, &instance);
            let surface = match window {
                Some((d, w)) => ash_window::create_surface(&entry, &instance, d, w, None)
                    .map_err(vk_err("creating the window surface"))?,
                None => vk::SurfaceKHR::null(),
            };

            let (physical, family, name) = pick_device(&instance, &surface_fn, surface)?;

            let mut device_extensions = Vec::new();
            if window.is_some() {
                device_extensions.push(khr::swapchain::NAME.as_ptr());
            }
            let queue_info = vk::DeviceQueueCreateInfo::default().queue_family_index(family).queue_priorities(&[1.0]);
            let mut f11 = vk::PhysicalDeviceVulkan11Features::default().shader_draw_parameters(true);
            let mut f12 =
                vk::PhysicalDeviceVulkan12Features::default().buffer_device_address(true).scalar_block_layout(true);
            let mut f13 = vk::PhysicalDeviceVulkan13Features::default().dynamic_rendering(true).synchronization2(true);
            let features =
                vk::PhysicalDeviceFeatures::default().multi_draw_indirect(true).draw_indirect_first_instance(true);
            let device = instance
                .create_device(
                    physical,
                    &vk::DeviceCreateInfo::default()
                        .queue_create_infos(std::slice::from_ref(&queue_info))
                        .enabled_extension_names(&device_extensions)
                        .enabled_features(&features)
                        .push_next(&mut f11)
                        .push_next(&mut f12)
                        .push_next(&mut f13),
                    None,
                )
                .map_err(vk_err("creating the Vulkan device"))?;
            let queue = device.get_device_queue(family, 0);

            let timed = instance.get_physical_device_queue_family_properties(physical)[family as usize];
            let limits = instance.get_physical_device_properties(physical).limits;
            let tick = if timed.timestamp_valid_bits == 0 { 0.0 } else { limits.timestamp_period };

            let allocator = Allocator::new(&AllocatorCreateDesc {
                instance: instance.clone(),
                device: device.clone(),
                physical_device: physical,
                debug_settings: Default::default(),
                buffer_device_address: true,
                allocation_sizes: Default::default(),
            })
            .map_err(|e| format!("graphics memory: {e}"))?;

            Ok(Gpu {
                allocator: ManuallyDrop::new(allocator),
                device,
                queue,
                family,
                physical,
                hardware: describe(&instance, physical, name),
                tick,
                surface,
                surface_fn,
                debug,
                instance,
                _entry: entry,
            })
        }
    }

    pub fn buffer(&mut self, label: &str, size: u64, usage: vk::BufferUsageFlags, location: MemoryLocation) -> Fallible<Buffer> {
        // SAFETY: the buffer is bound to memory allocated for exactly its requirements.
        unsafe {
            let info = vk::BufferCreateInfo::default()
                .size(size)
                .usage(usage | vk::BufferUsageFlags::SHADER_DEVICE_ADDRESS);
            let raw = self.device.create_buffer(&info, None).map_err(vk_err(label))?;
            let requirements = self.device.get_buffer_memory_requirements(raw);
            let allocation = self.allocate(label, requirements, location, true)?;
            self.device
                .bind_buffer_memory(raw, allocation.memory(), allocation.offset())
                .map_err(vk_err(label))?;
            let address = self.device.get_buffer_device_address(&vk::BufferDeviceAddressInfo::default().buffer(raw));
            Ok(Buffer { raw, address, allocation })
        }
    }

    pub fn image(
        &mut self,
        label: &str,
        format: vk::Format,
        extent: vk::Extent2D,
        samples: vk::SampleCountFlags,
        usage: vk::ImageUsageFlags,
    ) -> Fallible<Image> {
        self.image_array(label, format, extent, samples, usage, 1)
    }

    pub fn image_array(
        &mut self,
        label: &str,
        format: vk::Format,
        extent: vk::Extent2D,
        samples: vk::SampleCountFlags,
        usage: vk::ImageUsageFlags,
        layers: u32,
    ) -> Fallible<Image> {
        self.image_with(label, format, extent, samples, usage, layers, 1)
    }

    /// An image with smaller versions of itself. Its view shows all of them; see `level_view`.
    pub fn image_levels(
        &mut self,
        label: &str,
        format: vk::Format,
        extent: vk::Extent2D,
        usage: vk::ImageUsageFlags,
        levels: u32,
    ) -> Fallible<Image> {
        self.image_with(label, format, extent, vk::SampleCountFlags::TYPE_1, usage, 1, levels)
    }

    #[allow(clippy::too_many_arguments)]
    fn image_with(
        &mut self,
        label: &str,
        format: vk::Format,
        extent: vk::Extent2D,
        samples: vk::SampleCountFlags,
        usage: vk::ImageUsageFlags,
        layers: u32,
        levels: u32,
    ) -> Fallible<Image> {
        // SAFETY: as for `buffer`.
        unsafe {
            let info = vk::ImageCreateInfo::default()
                .image_type(vk::ImageType::TYPE_2D)
                .format(format)
                .extent(vk::Extent3D { width: extent.width, height: extent.height, depth: 1 })
                .mip_levels(levels)
                .array_layers(layers)
                .samples(samples)
                .tiling(vk::ImageTiling::OPTIMAL)
                .usage(usage);
            let raw = self.device.create_image(&info, None).map_err(vk_err(label))?;
            let requirements = self.device.get_image_memory_requirements(raw);
            let allocation = self.allocate(label, requirements, MemoryLocation::GpuOnly, false)?;
            self.device
                .bind_image_memory(raw, allocation.memory(), allocation.offset())
                .map_err(vk_err(label))?;
            let view = if levels > 1 {
                self.level_view(raw, format, 0, levels)?
            } else if layers == 1 {
                self.view(raw, format)?
            } else {
                self.array_view(raw, format, 0, layers, true)?
            };
            Ok(Image { raw, view, format, extent, allocation })
        }
    }

    pub fn view(&self, image: vk::Image, format: vk::Format) -> Fallible<vk::ImageView> {
        self.array_view(image, format, 0, 1, false)
    }

    pub fn array_view(
        &self,
        image: vk::Image,
        format: vk::Format,
        first: u32,
        count: u32,
        array: bool,
    ) -> Fallible<vk::ImageView> {
        let kind = if array { vk::ImageViewType::TYPE_2D_ARRAY } else { vk::ImageViewType::TYPE_2D };
        self.view_of(image, format, kind, whole(aspect_of(format)).base_array_layer(first).layer_count(count))
    }

    /// Shows only some of an image's smaller versions.
    pub fn level_view(&self, image: vk::Image, format: vk::Format, first: u32, count: u32) -> Fallible<vk::ImageView> {
        let range = whole(aspect_of(format)).base_mip_level(first).level_count(count);
        self.view_of(image, format, vk::ImageViewType::TYPE_2D, range)
    }

    fn view_of(
        &self,
        image: vk::Image,
        format: vk::Format,
        kind: vk::ImageViewType,
        range: vk::ImageSubresourceRange,
    ) -> Fallible<vk::ImageView> {
        let info = vk::ImageViewCreateInfo::default()
            .image(image)
            .view_type(kind)
            .format(format)
            .subresource_range(range);
        // SAFETY: `image` is alive and was created with `format`.
        unsafe { self.device.create_image_view(&info, None) }.map_err(vk_err("image view"))
    }

    fn allocate(
        &mut self,
        name: &str,
        requirements: vk::MemoryRequirements,
        location: MemoryLocation,
        linear: bool,
    ) -> Fallible<Allocation> {
        self.allocator
            .allocate(&AllocationCreateDesc {
                name,
                requirements,
                location,
                linear,
                allocation_scheme: AllocationScheme::GpuAllocatorManaged,
            })
            .map_err(|e| format!("out of graphics memory for {name}: {e}"))
    }

    /// The caller must make sure the GPU has finished with the image.
    pub fn free_image(&mut self, image: Image) {
        // SAFETY: guaranteed idle by the caller.
        unsafe {
            self.device.destroy_image_view(image.view, None);
            self.device.destroy_image(image.raw, None);
        }
        let _ = self.allocator.free(image.allocation);
    }

    /// The caller must make sure the GPU has finished with the buffer.
    pub fn free_buffer(&mut self, buffer: Buffer) {
        // SAFETY: guaranteed idle by the caller.
        unsafe { self.device.destroy_buffer(buffer.raw, None) };
        let _ = self.allocator.free(buffer.allocation);
    }

    /// Blocks until the GPU has nothing left to do.
    pub fn wait_idle(&self) {
        // SAFETY: the device is alive. A lost device has nothing left to wait for.
        let _ = unsafe { self.device.device_wait_idle() };
    }
}

impl Drop for Gpu {
    fn drop(&mut self) {
        self.wait_idle();
        // SAFETY: children are destroyed before their parents.
        unsafe {
            ManuallyDrop::drop(&mut self.allocator);
            self.device.destroy_device(None);
            if self.surface != vk::SurfaceKHR::null() {
                self.surface_fn.destroy_surface(self.surface, None);
            }
            if let Some((f, m)) = self.debug.take() {
                f.destroy_debug_utils_messenger(m, None);
            }
            self.instance.destroy_instance(None);
        }
    }
}

unsafe fn describe(instance: &ash::Instance, physical: vk::PhysicalDevice, name: String) -> Hardware {
    let mut driver = vk::PhysicalDeviceDriverProperties::default();
    let mut props = vk::PhysicalDeviceProperties2::default().push_next(&mut driver);
    instance.get_physical_device_properties2(physical, &mut props);
    let (version, device) = (props.properties.api_version, props.properties.device_type);
    let text = |t: Result<&CStr, _>| t.unwrap_or(c"").to_string_lossy().into_owned();
    let (maker, info) = (text(driver.driver_name_as_c_str().map_err(|_| ())), text(driver.driver_info_as_c_str().map_err(|_| ())));
    let heaps = instance.get_physical_device_memory_properties(physical);
    let own = heaps.memory_heaps_as_slice().iter().filter(|h| h.flags.contains(vk::MemoryHeapFlags::DEVICE_LOCAL));
    Hardware {
        name,
        kind: match device {
            vk::PhysicalDeviceType::DISCRETE_GPU => "graphics card",
            vk::PhysicalDeviceType::INTEGRATED_GPU => "graphics inside the processor",
            vk::PhysicalDeviceType::VIRTUAL_GPU => "virtual",
            _ => "software, without a graphics card",
        },
        driver: format!("{maker} {info}"),
        vulkan: format!("{}.{}.{}", vk::api_version_major(version), vk::api_version_minor(version), vk::api_version_patch(version)),
        memory: own.map(|h| h.size).max().unwrap_or(0) >> 20,
    }
}

unsafe fn pick_device(
    instance: &ash::Instance,
    surface_fn: &khr::surface::Instance,
    surface: vk::SurfaceKHR,
) -> Fallible<(vk::PhysicalDevice, u32, String)> {
    let mut best: Option<(u32, vk::PhysicalDevice, u32, String)> = None;
    let mut refused = Vec::new();
    for physical in instance.enumerate_physical_devices().map_err(vk_err("listing graphics cards"))? {
        let props = instance.get_physical_device_properties(physical);
        let name = props.device_name_as_c_str().unwrap_or(c"unknown").to_string_lossy().into_owned();
        if props.api_version < vk::API_VERSION_1_3 {
            refused.push(format!("{name}: no Vulkan 1.3"));
            continue;
        }

        let mut f11 = vk::PhysicalDeviceVulkan11Features::default();
        let mut f12 = vk::PhysicalDeviceVulkan12Features::default();
        let mut f13 = vk::PhysicalDeviceVulkan13Features::default();
        let mut f = vk::PhysicalDeviceFeatures2::default().push_next(&mut f11).push_next(&mut f12).push_next(&mut f13);
        instance.get_physical_device_features2(physical, &mut f);
        let core = f.features;
        let missing: Vec<_> = [
            (core.multi_draw_indirect, "multiDrawIndirect"),
            (core.draw_indirect_first_instance, "drawIndirectFirstInstance"),
            (f11.shader_draw_parameters, "shaderDrawParameters"),
            (f12.buffer_device_address, "bufferDeviceAddress"),
            (f12.scalar_block_layout, "scalarBlockLayout"),
            (f13.dynamic_rendering, "dynamicRendering"),
            (f13.synchronization2, "synchronization2"),
        ]
        .into_iter()
        .filter(|(have, _)| *have == vk::FALSE)
        .map(|(_, what)| what)
        .collect();
        if !missing.is_empty() {
            refused.push(format!("{name}: missing {}", missing.join(", ")));
            continue;
        }

        let family = instance.get_physical_device_queue_family_properties(physical).iter().enumerate().position(
            |(i, q)| {
                q.queue_flags.contains(vk::QueueFlags::GRAPHICS)
                    && (surface == vk::SurfaceKHR::null()
                        || surface_fn.get_physical_device_surface_support(physical, i as u32, surface).unwrap_or(false))
            },
        );
        let Some(family) = family else {
            refused.push(format!("{name}: cannot draw to this window"));
            continue;
        };
        let rank = match props.device_type {
            vk::PhysicalDeviceType::DISCRETE_GPU => 3,
            vk::PhysicalDeviceType::INTEGRATED_GPU => 2,
            vk::PhysicalDeviceType::VIRTUAL_GPU => 1,
            _ => 0,
        };
        if best.as_ref().is_none_or(|(r, ..)| rank > *r) {
            best = Some((rank, physical, family as u32, name));
        }
    }
    best.map(|(_, p, f, n)| (p, f, n)).ok_or_else(|| {
        format!(
            "No graphics card here can run cubit. It needs Vulkan 1.3; a driver update may add it.\n{}",
            refused.join("\n")
        )
    })
}

pub fn aspect_of(format: vk::Format) -> vk::ImageAspectFlags {
    if format == vk::Format::D32_SFLOAT {
        vk::ImageAspectFlags::DEPTH
    } else {
        vk::ImageAspectFlags::COLOR
    }
}

pub fn whole(aspect: vk::ImageAspectFlags) -> vk::ImageSubresourceRange {
    vk::ImageSubresourceRange { aspect_mask: aspect, base_mip_level: 0, level_count: 1, base_array_layer: 0, layer_count: vk::REMAINING_ARRAY_LAYERS }
}
