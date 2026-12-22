//! Item pictures in the app: warframe and weapon pictures, part icons and relic icons.
//!
//! Pages ask [`ImageCache::texture`] for a picture by file name and size. The first time,
//! that starts a background job that gets the PNG (from the data folder, or downloaded;
//! see `RelicService::image_png`) and decodes it; until it's ready the page draws an
//! empty space of the same size, so nothing jumps around when it arrives.
//!
//! Each size a picture is drawn at gets its own texture, resized on the CPU to exactly
//! the screen pixels it covers. Letting the GPU shrink a large texture instead makes
//! small icons grainy, because egui's renderer doesn't make smaller copies (mipmaps).
//!
//! Like a `ConcurrentHashMap` shared between the UI thread and the background jobs, the
//! cache is an `Arc<Mutex<..>>`; cloning it shares the same cache.

use std::collections::HashMap;
use std::sync::{Arc, Mutex, MutexGuard};

use eframe::egui::{self, ColorImage, TextureHandle, TextureOptions};
use image::RgbaImage;
use image::imageops::FilterType;
use relicview_core::{ItemImages, Refinement, RelicService};
use tokio::runtime::Handle;

/// Pictures are 512×512. They're kept decoded at this size, which is plenty for the
/// sizes the app draws them at (even on high-DPI screens) and uses a quarter of the memory.
const STORED_SIZE: u32 = 256;

/// A sharp resizing filter, so small icons keep their detail.
const RESIZE_FILTER: FilterType = FilterType::Lanczos3;

#[derive(Clone)]
pub struct ImageCache {
    shared: Arc<Mutex<Shared>>,
    rt: Handle,
    ctx: egui::Context,
    service: RelicService,
}

#[derive(Default)]
struct Shared {
    /// Which picture belongs to which item; `None` until it's loaded.
    item_images: Option<ItemImages>,
    /// Whether loading `item_images` has finished (even if it failed).
    item_images_checked: bool,
    /// Picture file name -> its state.
    pictures: HashMap<String, Picture>,
    /// Textures already made, by picture file name and size in screen pixels.
    textures: HashMap<(String, u32), TextureHandle>,
}

enum Picture {
    Loading,
    /// Decoded, at [`STORED_SIZE`], with premultiplied alpha (see [`premultiply`]).
    Ready(Arc<RgbaImage>),
    /// Couldn't be loaded (e.g. offline). Not retried until the app restarts.
    Failed,
}

impl ImageCache {
    pub fn new(rt: Handle, ctx: egui::Context, service: RelicService) -> Self {
        Self {
            shared: Arc::default(),
            rt,
            ctx,
            service,
        }
    }

    fn lock(&self) -> MutexGuard<'_, Shared> {
        // A panic while holding the lock can't leave the map half-updated, so carry on.
        self.shared
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
    }

    /// Load which picture belongs to which item (in the background).
    pub fn load_item_images(&self) {
        let (cache, service) = (self.clone(), self.service.clone());
        self.rt.spawn(async move {
            let item_images = match service.item_images().await {
                Ok(item_images) => item_images,
                Err(e) => {
                    tracing::warn!("couldn't load the item picture list: {e:#}");
                    None
                }
            };
            let mut shared = cache.lock();
            shared.item_images = item_images;
            shared.item_images_checked = true;
            drop(shared);
            cache.ctx.request_repaint();
        });
    }

    /// File name of a Prime warframe's or weapon's picture, e.g. "VoltPrime.png".
    pub fn portrait_name(&self, prime: &str) -> Option<String> {
        let shared = self.lock();
        Some(shared.item_images.as_ref()?.portrait(prime)?.to_owned())
    }

    /// File name of a resource's icon, e.g. "Neurodes" -> "ComponentNeurode.png".
    pub fn resource_icon_name(&self, resource: &str) -> Option<String> {
        let shared = self.lock();
        Some(
            shared
                .item_images
                .as_ref()?
                .resource_icon(resource)?
                .to_owned(),
        )
    }

    /// File name of a Prime part's icon. `part` is e.g. "Neuroptics Blueprint" or
    /// "Barrel".
    pub fn part_icon_name(&self, prime: &str, part: &str) -> Option<String> {
        let shared = self.lock();
        Some(
            shared
                .item_images
                .as_ref()?
                .part_icon(prime, part)?
                .to_owned(),
        )
    }

    /// The picture `pixels` screen pixels square, if it's ready. Otherwise starts loading
    /// it (once) and returns `None`.
    pub fn texture(&self, name: &str, pixels: u32) -> Option<TextureHandle> {
        let mut shared = self.lock();
        let key = (name.to_owned(), pixels);
        if let Some(texture) = shared.textures.get(&key) {
            return Some(texture.clone());
        }
        match shared.pictures.get(name) {
            Some(Picture::Ready(image)) => {
                let texture = self.make_texture(name, image, pixels);
                shared.textures.insert(key, texture.clone());
                return Some(texture);
            }
            Some(Picture::Loading | Picture::Failed) => return None,
            None => {}
        }
        shared.pictures.insert(name.to_owned(), Picture::Loading);
        drop(shared);

        let (cache, name) = (self.clone(), name.to_owned());
        self.rt.spawn(async move {
            let picture = match cache.load_picture(&name).await {
                Ok(image) => Picture::Ready(Arc::new(image)),
                Err(e) => {
                    tracing::warn!("couldn't load picture `{name}`: {e:#}");
                    Picture::Failed
                }
            };
            cache.lock().pictures.insert(name, picture);
            cache.ctx.request_repaint();
        });
        None
    }

    async fn load_picture(&self, name: &str) -> anyhow::Result<RgbaImage> {
        let png = self.service.image_png(name).await?;
        let mut image =
            image::load_from_memory_with_format(&png, image::ImageFormat::Png)?.to_rgba8();
        premultiply(&mut image);
        if image.width() > STORED_SIZE || image.height() > STORED_SIZE {
            image = image::imageops::resize(&image, STORED_SIZE, STORED_SIZE, RESIZE_FILTER);
        }
        Ok(image)
    }

    fn make_texture(&self, name: &str, image: &RgbaImage, pixels: u32) -> TextureHandle {
        let pixels = pixels.clamp(1, STORED_SIZE);
        let mut resized = image::imageops::resize(image, pixels, pixels, RESIZE_FILTER);
        // The sharp filter can overshoot a little at edges; keep the colors valid.
        for pixel in resized.pixels_mut() {
            let [red, green, blue, alpha] = &mut pixel.0;
            for channel in [red, green, blue] {
                *channel = (*channel).min(*alpha);
            }
        }
        let size = [pixels as usize, pixels as usize];
        let color_image = ColorImage::from_rgba_premultiplied(size, resized.as_raw());
        self.ctx.load_texture(
            format!("{name}@{pixels}"),
            color_image,
            TextureOptions::LINEAR,
        )
    }

    /// Nothing is still loading (used to time debug screenshots).
    pub fn is_idle(&self) -> bool {
        let shared = self.lock();
        let loading = shared
            .pictures
            .values()
            .any(|p| matches!(p, Picture::Loading));
        shared.item_images_checked && !loading
    }
}

/// Draw a picture `size` points square, or an empty space of that size while it loads
/// (or if there's no picture), so the layout stays the same either way.
pub fn show(ui: &mut egui::Ui, images: &ImageCache, name: Option<&str>, size: f32) {
    show_tinted(ui, images, name, size, egui::Color32::WHITE);
}

/// Like [`show`], but see-through, to match the grayed-out names of vaulted items.
pub fn show_faded(ui: &mut egui::Ui, images: &ImageCache, name: Option<&str>, size: f32) {
    show_tinted(ui, images, name, size, egui::Color32::from_white_alpha(90));
}

fn show_tinted(
    ui: &mut egui::Ui,
    images: &ImageCache,
    name: Option<&str>,
    size: f32,
    tint: egui::Color32,
) {
    // The texture is made for the exact screen pixels it covers, so it draws sharply.
    let pixels = (size * ui.ctx().pixels_per_point()).round() as u32;
    let size = egui::vec2(size, size);
    match name.and_then(|name| images.texture(name, pixels)) {
        Some(texture) => {
            ui.add(
                egui::Image::new(&texture)
                    .fit_to_exact_size(size)
                    .tint(tint),
            );
        }
        None => {
            ui.allocate_space(size);
        }
    }
}

/// File name of the icon for a relic like "Axi A6 Relic" at `refinement`.
pub fn relic_icon_name(relic: &str, refinement: Refinement) -> Option<String> {
    let tier = relic.split_whitespace().next()?;
    relicview_core::images::relic_icon(tier, refinement)
}

/// Weight each pixel's color by its opacity ("premultiplied alpha"). Resizing must be done
/// this way: otherwise the colors of invisible pixels (usually black) bleed into the
/// edges of the picture as a dark fringe.
fn premultiply(image: &mut RgbaImage) {
    for pixel in image.pixels_mut() {
        let [red, green, blue, alpha] = &mut pixel.0;
        for channel in [red, green, blue] {
            *channel = ((u16::from(*channel) * u16::from(*alpha) + 127) / 255) as u8;
        }
    }
}
