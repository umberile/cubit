//! Where finished frames go: a window, or an image that can be read back.

use crate::gpu::{vk_err, Buffer, Fallible, Gpu, Image};
use ash::{khr, vk};
use gpu_allocator::MemoryLocation;

pub enum Output {
    Window(Window),
    Offscreen { image: Image, readback: Buffer },
}

pub struct Window {
    pub swap_fn: khr::swapchain::Device,
    pub swapchain: vk::SwapchainKHR,
    pub extent: vk::Extent2D,
    pub format: vk::SurfaceFormatKHR,
    pub images: Vec<vk::Image>,
    pub views: Vec<vk::ImageView>,
    /// One per swapchain image: presentation may still be waiting on it when the next frame starts.
    pub finished: Vec<vk::Semaphore>,
    /// Wait for the screen, which is calm and tears nothing. Otherwise draw as fast as possible.
    pub paced: bool,
    pub mode: vk::PresentModeKHR,
}

impl Window {
    pub fn new(gpu: &Gpu) -> Fallible<Window> {
        // SAFETY: the surface is alive for as long as the Gpu.
        let formats = unsafe { gpu.surface_fn.get_physical_device_surface_formats(gpu.physical, gpu.surface) }
            .map_err(vk_err("window formats"))?;
        // The composite shader applies the sRGB curve itself, so pick a format that does not.
        let format = formats
            .iter()
            .copied()
            .find(|f| {
                matches!(f.format, vk::Format::B8G8R8A8_UNORM | vk::Format::R8G8B8A8_UNORM)
                    && f.color_space == vk::ColorSpaceKHR::SRGB_NONLINEAR
            })
            .ok_or("this window does not support a standard 8-bit colour format")?;
        Ok(Window {
            swap_fn: khr::swapchain::Device::new(&gpu.instance, &gpu.device),
            swapchain: vk::SwapchainKHR::null(),
            extent: vk::Extent2D::default(),
            format,
            images: vec![],
            views: vec![],
            finished: vec![],
            paced: true,
            mode: vk::PresentModeKHR::FIFO,
        })
    }

    /// Rebuilds the swapchain. Returns false while the window has no area, for example minimised.
    /// The caller must have waited for the GPU to go idle.
    pub fn rebuild(&mut self, gpu: &Gpu, wanted: vk::Extent2D) -> Fallible<bool> {
        // SAFETY: guaranteed idle by the caller, so the old swapchain's resources are unused.
        unsafe {
            let caps = gpu
                .surface_fn
                .get_physical_device_surface_capabilities(gpu.physical, gpu.surface)
                .map_err(vk_err("window size"))?;
            let extent = if caps.current_extent.width != u32::MAX {
                caps.current_extent
            } else {
                vk::Extent2D {
                    width: wanted.width.clamp(caps.min_image_extent.width, caps.max_image_extent.width),
                    height: wanted.height.clamp(caps.min_image_extent.height, caps.max_image_extent.height),
                }
            };
            if extent.width == 0 || extent.height == 0 {
                self.extent = vk::Extent2D::default();
                return Ok(false);
            }
            let mut count = caps.min_image_count + 1;
            if caps.max_image_count > 0 {
                count = count.min(caps.max_image_count);
            }
            // Only the paced mode is sure to exist.
            let modes = gpu.surface_fn.get_physical_device_surface_present_modes(gpu.physical, gpu.surface);
            let modes = modes.unwrap_or_default();
            self.mode = [vk::PresentModeKHR::IMMEDIATE, vk::PresentModeKHR::MAILBOX]
                .into_iter()
                .find(|m| !self.paced && modes.contains(m))
                .unwrap_or(vk::PresentModeKHR::FIFO);
            let info = vk::SwapchainCreateInfoKHR::default()
                .surface(gpu.surface)
                .min_image_count(count)
                .image_format(self.format.format)
                .image_color_space(self.format.color_space)
                .image_extent(extent)
                .image_array_layers(1)
                .image_usage(vk::ImageUsageFlags::COLOR_ATTACHMENT)
                .pre_transform(caps.current_transform)
                .composite_alpha(vk::CompositeAlphaFlagsKHR::OPAQUE)
                .present_mode(self.mode)
                .clipped(true)
                .old_swapchain(self.swapchain);
            let next = self.swap_fn.create_swapchain(&info, None).map_err(vk_err("swapchain"))?;
            self.destroy(gpu);
            self.swapchain = next;
            self.extent = extent;
            self.images = self.swap_fn.get_swapchain_images(next).map_err(vk_err("swapchain images"))?;
            self.views =
                self.images.iter().map(|&i| gpu.view(i, self.format.format)).collect::<Fallible<_>>()?;
            self.finished = self
                .images
                .iter()
                .map(|_| gpu.device.create_semaphore(&Default::default(), None).map_err(vk_err("semaphore")))
                .collect::<Fallible<_>>()?;
            Ok(true)
        }
    }

    pub fn destroy(&mut self, gpu: &Gpu) {
        // SAFETY: guaranteed idle by the caller.
        unsafe {
            for v in self.views.drain(..) {
                gpu.device.destroy_image_view(v, None);
            }
            for s in self.finished.drain(..) {
                gpu.device.destroy_semaphore(s, None);
            }
            if self.swapchain != vk::SwapchainKHR::null() {
                self.swap_fn.destroy_swapchain(self.swapchain, None);
                self.swapchain = vk::SwapchainKHR::null();
            }
        }
    }
}

impl Output {
    pub fn offscreen(gpu: &mut Gpu, extent: vk::Extent2D) -> Fallible<Output> {
        let image = gpu.image(
            "offscreen",
            vk::Format::R8G8B8A8_UNORM,
            extent,
            vk::SampleCountFlags::TYPE_1,
            vk::ImageUsageFlags::COLOR_ATTACHMENT | vk::ImageUsageFlags::TRANSFER_SRC,
        )?;
        let readback = gpu.buffer(
            "readback",
            extent.width as u64 * extent.height as u64 * 4,
            vk::BufferUsageFlags::TRANSFER_DST,
            MemoryLocation::GpuToCpu,
        )?;
        Ok(Output::Offscreen { image, readback })
    }

    pub fn format(&self) -> vk::Format {
        match self {
            Output::Window(w) => w.format.format,
            Output::Offscreen { image, .. } => image.format,
        }
    }

    pub fn extent(&self) -> vk::Extent2D {
        match self {
            Output::Window(w) => w.extent,
            Output::Offscreen { image, .. } => image.extent,
        }
    }
}
