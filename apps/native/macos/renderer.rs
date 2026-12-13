//! Engram's GPUI 0.3 window renderer adapter, compiled inside gpui_platform_macos.
//! Keep AppKit's own window, accessibility, input and frame scheduling. If no
//! Metal device is available, present the same Scene in a bitmap-backed CALayer.
use anyhow::{Result, ensure};
use core_graphics::{
    base::{kCGImageAlphaLast, kCGImageAlphaNone, kCGImageAlphaPremultipliedLast},
    color_space::CGColorSpace,
    context::CGContext,
    data_provider::CGDataProvider,
    geometry::{CGPoint, CGRect, CGSize},
    image::CGImage,
};
use foreign_types::ForeignType;
use gpui::{
    AtlasBackend, AtlasKey, AtlasState, AtlasTextureId, AtlasTextureKind, AtlasTile, Bounds,
    DevicePixels, GpuSpecs, Hsla, PlatformAtlas, PrimitiveBatch, Rgba, ScaledPixels, Scene, Size,
    TileId,
};
use gpui_platform_apple::metal_renderer::{self as metal, MetalRenderer};
pub use metal::Context;
use objc2::{class, msg_send, rc::Retained, runtime::AnyObject};
use parking_lot::Mutex;
use std::{borrow::Cow, collections::HashMap, sync::Arc};

pub enum Renderer {
    Metal(Box<MetalRenderer>, Arc<dyn PlatformAtlas>),
    Quartz(Quartz),
}

pub fn new_renderer(context: Context, transparent: bool, p3: bool) -> Result<Renderer> {
    if std::env::var_os("ENGRAM_SOFTWARE_RENDERER").as_deref() != Some("1".as_ref()) {
        match metal::new_renderer(context, transparent, p3) {
            Ok(gpu) => {
                let atlas = gpu.sprite_atlas().clone();
                return Ok(Renderer::Metal(Box::new(gpu), atlas));
            }
            Err(err) => eprintln!("Engram: Metal unavailable ({err:#}). Using Core Graphics."),
        }
    }
    // Like the Metal renderer, the NSView retains this layer when it attaches it.
    let layer: Retained<AnyObject> = unsafe { msg_send![class!(CALayer), new] };
    let atlas = Arc::new(Atlas::default());
    Ok(Renderer::Quartz(Quartz {
        layer,
        atlas: atlas.clone(),
        sprites: atlas,
        size: Default::default(),
        presented: false,
    }))
}

pub struct Quartz {
    layer: Retained<AnyObject>,
    atlas: Arc<Atlas>,
    sprites: Arc<dyn PlatformAtlas>,
    size: Size<DevicePixels>,
    presented: bool,
}

impl Renderer {
    pub fn metal(&self) -> Option<&MetalRenderer> {
        if let Self::Metal(m, _) = self {
            Some(m)
        } else {
            None
        }
    }
    pub fn gpu_specs(&self) -> Option<GpuSpecs> {
        matches!(self, Self::Quartz(_)).then(|| GpuSpecs {
            is_software_emulated: true,
            device_name: "Core Graphics".to_owned(),
            ..Default::default()
        })
    }
    pub fn layer_ptr(&self) -> *mut AnyObject {
        match self {
            Self::Metal(m, _) => m.layer_ptr().cast(),
            Self::Quartz(q) => Retained::as_ptr(&q.layer).cast_mut(),
        }
    }
    pub fn sprite_atlas(&self) -> &Arc<dyn PlatformAtlas> {
        match self {
            Self::Metal(_, atlas) => atlas,
            Self::Quartz(q) => &q.sprites,
        }
    }
    pub fn update_drawable_size(&mut self, size: Size<DevicePixels>) {
        match self {
            Self::Metal(m, _) => m.update_drawable_size(size),
            Self::Quartz(q) => q.size = size,
        }
    }
    pub fn update_transparency(&mut self, transparent: bool) {
        if let Self::Metal(m, _) = self {
            m.update_transparency(transparent);
        }
    }
    pub fn set_presents_with_transaction(&mut self, enabled: bool) {
        if let Self::Metal(m, _) = self {
            m.set_presents_with_transaction(enabled);
        }
    }
    pub fn presents_with_transaction(&self) -> bool {
        self.metal()
            .is_none_or(MetalRenderer::presents_with_transaction)
    }
    pub fn destroy(&self) {
        if let Some(m) = self.metal() {
            m.destroy();
        }
    }
    pub fn draw(&mut self, scene: &Scene) {
        match self {
            Self::Metal(m, _) => m.draw(scene),
            Self::Quartz(q) => q.present(scene),
        }
    }
    #[cfg(any(test, feature = "test-support"))]
    pub fn render_to_image(&mut self, scene: &Scene) -> Result<image::RgbaImage> {
        match self {
            Self::Metal(m, _) => m.render_to_image(scene),
            Self::Quartz(q) => {
                let mut bitmap = q
                    .paint(scene)
                    .ok_or_else(|| anyhow::anyhow!("Empty window"))?;
                image::RgbaImage::from_raw(
                    bitmap.width() as _,
                    bitmap.height() as _,
                    bitmap.data().to_vec(),
                )
                .ok_or_else(|| anyhow::anyhow!("Unexpected bitmap stride"))
            }
        }
    }
}

#[derive(Default)]
struct Images {
    next: u32,
    tiles: HashMap<AtlasTextureId, (CGImage, usize)>,
}

impl AtlasBackend for Images {
    fn insert(
        &mut self,
        kind: AtlasTextureKind,
        _: bool,
        size: Size<DevicePixels>,
        bytes: &[u8],
    ) -> Result<AtlasTile> {
        let (w, h) = (
            usize::try_from(size.width.0)?,
            usize::try_from(size.height.0)?,
        );
        let mono = kind == AtlasTextureKind::Monochrome;
        let stride = if mono { 1 } else { 4 };
        ensure!(
            w > 0 && h > 0 && bytes.len() == w * h * stride,
            "Invalid GPUI sprite size"
        );
        let mut data = bytes.to_vec();
        if !mono {
            for pixel in data.chunks_exact_mut(4) {
                pixel.swap(0, 2);
            }
        }
        let (space, alpha) = if mono {
            (CGColorSpace::create_device_gray(), kCGImageAlphaNone)
        } else {
            (CGColorSpace::create_device_rgb(), kCGImageAlphaLast)
        };
        let image = CGImage::new(
            w,
            h,
            8,
            8 * stride,
            w * stride,
            &space,
            alpha,
            &CGDataProvider::from_buffer(Arc::new(data)),
            false,
            0,
        );
        self.next += 1;
        let texture_id = AtlasTextureId {
            index: self.next,
            kind,
        };
        self.tiles.insert(texture_id, (image, bytes.len()));
        Ok(AtlasTile {
            texture_id,
            tile_id: TileId(self.next),
            padding: 0,
            bounds: Bounds {
                origin: Default::default(),
                size,
            },
        })
    }
    fn remove(&mut self, tile: AtlasTile) {
        self.tiles.remove(&tile.texture_id);
    }
    fn texture_bytes(&self, id: AtlasTextureId) -> usize {
        self.tiles.get(&id).map_or(0, |(_, size)| *size)
    }
}

#[derive(Default)]
struct Atlas(Mutex<AtlasState<Images>>);
impl PlatformAtlas for Atlas {
    fn get_or_insert_with<'a>(
        &self,
        key: AtlasKey,
        build: &mut dyn FnMut() -> Result<Option<(Size<DevicePixels>, Cow<'a, [u8]>)>>,
    ) -> Result<Option<AtlasTile>> {
        self.0.lock().get_or_insert_with(key, build)
    }
    fn remove(&self, key: &AtlasKey) {
        self.0.lock().remove(key);
    }
    fn remove_where(&self, predicate: &mut dyn FnMut(&AtlasKey) -> bool) {
        self.0.lock().remove_where(predicate);
    }
    fn texture_bytes(&self, id: AtlasTextureId) -> usize {
        self.0.lock().texture_bytes(id)
    }
    fn take_glyphs_invalidated(&self) -> bool {
        self.0.lock().glyphs_invalidated_flag().take()
    }
    #[cfg(any(test, feature = "test-support", feature = "bench-support"))]
    fn contains(&self, key: &AtlasKey) -> bool {
        self.0.lock().contains(key)
    }
}

fn color(c: &CGContext, hsla: Hsla) {
    let p = Rgba::from(hsla);
    c.set_rgb_fill_color(p.r.into(), p.g.into(), p.b.into(), p.a.into());
}

fn rect(x: f64, y: f64, w: f64, h: f64) -> CGRect {
    CGRect::new(&CGPoint::new(x, y), &CGSize::new(w, h))
}

fn rounded(c: &CGContext, r: CGRect, radius: f64) {
    let (x, y, w, h) = (r.origin.x, r.origin.y, r.size.width, r.size.height);
    let a = radius.min(w * 0.5).min(h * 0.5).max(0.);
    c.move_to_point(x + a, y);
    c.add_line_to_point(x + w - a, y);
    c.add_quad_curve_to_point(x + w, y, x + w, y + a);
    c.add_line_to_point(x + w, y + h - a);
    c.add_quad_curve_to_point(x + w, y + h, x + w - a, y + h);
    c.add_line_to_point(x + a, y + h);
    c.add_quad_curve_to_point(x, y + h, x, y + h - a);
    c.add_line_to_point(x, y + a);
    c.add_quad_curve_to_point(x, y, x + a, y);
    c.close_path();
}

fn quad(c: &CGContext, q: &gpui::Quad, r: CGRect) {
    let radius = f64::from(q.corner_radii.top_left);
    if let Some(bg) = q.background.as_solid().filter(|b| b.a > 0.) {
        color(c, bg);
        if radius == 0. {
            c.fill_rect(r);
        } else if r.size.width == r.size.height && radius >= r.size.width * 0.5 {
            c.fill_ellipse_in_rect(r);
        } else {
            rounded(c, r, radius);
            c.fill_path();
        }
    }
    let b = q.border_widths;
    let (l, t, rt, bt) = (
        f64::from(b.left),
        f64::from(b.top),
        f64::from(b.right),
        f64::from(b.bottom),
    );
    if q.border_color.a > 0. && l + t + rt + bt > 0. {
        color(c, q.border_color);
        rounded(c, r, radius);
        let inner = rect(
            r.origin.x + l,
            r.origin.y + bt,
            r.size.width - l - rt,
            r.size.height - t - bt,
        );
        if inner.size.width > 0. && inner.size.height > 0. {
            rounded(c, inner, radius - l);
        }
        c.eo_fill_path();
    }
}

// Engram's hub draws stroked orbits. GPUI bins monotone curves into tiles,
// repeating an edge in every tile it crosses. Project each unique directed
// edge to the left boundary once. Opposite windings cancel in Quartz.
fn path(c: &CGContext, path: &gpui::PaintedPath, height: f64) {
    let (mut paints, mut curves, mut tiles) = (vec![], vec![], vec![]);
    path.append_to(&mut paints, &mut curves, &mut tiles);
    let paint = paints[0];
    let mask = paint.content_mask.bounds;
    c.clip_to_rect(rect(
        mask.origin.x.into(),
        height - f64::from(mask.origin.y) - f64::from(mask.size.height),
        mask.size.width.into(),
        mask.size.height.into(),
    ));
    color(
        c,
        paint
            .color
            .as_solid()
            .unwrap_or_else(|| gpui::rgba(0xff9264b0).into()),
    );
    let mut seen = std::collections::HashSet::new();
    let left = paint.bounds.origin.x.0 as f64;
    for curve in curves {
        let (mut a, mut b) = (curve.p0, curve.p1);
        if a.y == b.y
            || !seen
                .insert([a.x, a.y, b.x, b.y, curve.b.x, curve.b.y, curve.sign].map(f32::to_bits))
        {
            continue;
        }
        let (cx, cy) = (a.x + curve.b.x * 0.5, a.y + curve.b.y * 0.5);
        if curve.sign < 0. {
            std::mem::swap(&mut a, &mut b);
        }
        c.move_to_point(left, height - a.y as f64);
        c.add_line_to_point(a.x.into(), height - a.y as f64);
        c.add_quad_curve_to_point(
            cx.into(),
            height - cy as f64,
            b.x.into(),
            height - b.y as f64,
        );
        c.add_line_to_point(left, height - b.y as f64);
        c.close_path();
    }
    if paint.even_odd.as_bool() {
        c.eo_fill_path();
    } else {
        c.fill_path();
    }
}

impl Quartz {
    fn paint(&self, scene: &Scene) -> Option<CGContext> {
        let (w, h) = (self.size.width.0, self.size.height.0);
        if w <= 0 || h <= 0 || i64::from(w) * i64::from(h) > 64 * 1024 * 1024 {
            return None;
        }
        let c = CGContext::create_bitmap_context(
            None,
            w as usize,
            h as usize,
            8,
            w as usize * 4,
            &CGColorSpace::create_device_rgb(),
            kCGImageAlphaPremultipliedLast,
        );
        let coords = |b: Bounds<ScaledPixels>| {
            rect(
                b.origin.x.into(),
                h as f64 - f64::from(b.origin.y) - f64::from(b.size.height),
                b.size.width.into(),
                b.size.height.into(),
            )
        };
        let atlas = self.atlas.0.lock();
        let sprite = |tile: AtlasTile, bounds, clip, tint: Option<Hsla>, alpha: f32| {
            let Some((image, _)) = atlas.backend.tiles.get(&tile.texture_id) else {
                return;
            };
            c.save();
            c.clip_to_rect(coords(clip));
            let r = coords(bounds);
            if let Some(tint) = tint {
                color(&c, tint);
                c.clip_to_mask(r, image);
                c.fill_rect(r);
            } else {
                c.set_alpha(alpha.into());
                c.draw_image(r, image);
            }
            c.restore();
        };
        for batch in scene.batches() {
            use PrimitiveBatch::*;
            match batch {
                Quads(range) => {
                    for q in &scene.quads[range] {
                        c.save();
                        c.clip_to_rect(coords(q.content_mask.bounds));
                        quad(&c, q, coords(q.bounds));
                        c.restore();
                    }
                }
                MonochromeSprites { range, .. } => {
                    for s in &scene.monochrome_sprites[range] {
                        sprite(s.tile, s.bounds, s.content_mask.bounds, Some(s.color), 1.);
                    }
                }
                PolychromeSprites { range, .. } => {
                    for s in &scene.polychrome_sprites[range] {
                        sprite(s.tile, s.bounds, s.content_mask.bounds, None, s.opacity);
                    }
                }
                Underlines(range) => {
                    for s in &scene.underlines[range] {
                        c.save();
                        c.clip_to_rect(coords(s.content_mask.bounds));
                        color(&c, s.color);
                        c.fill_rect(coords(s.bounds));
                        c.restore();
                    }
                }
                Paths(range) => {
                    for s in &scene.paths[range] {
                        c.save();
                        path(&c, s, h.into());
                        c.restore();
                    }
                }
                // No video surfaces or embedded native views in Engram. The
                // compatibility renderer omits blur shadows and subpixel AA.
                Shadows(_) | SubpixelSprites { .. } | Surfaces(_) | NativeViews(_) => {}
            }
        }
        c.flush();
        Some(c)
    }
    fn present(&mut self, scene: &Scene) {
        let Some(bitmap) = self.paint(scene) else {
            return;
        };
        let Some(image) = bitmap.create_image() else {
            return;
        };
        // CALayer.contents retains a CGImageRef. Both the bitmap and image
        // are alive across this call, on AppKit's main thread.
        unsafe {
            let _: () = msg_send![class!(CATransaction), begin];
            let _: () =
                msg_send![class!(CATransaction),setDisableActions: objc2::runtime::Bool::YES];
            let _: () = msg_send![&*self.layer,setContents: image.as_ptr().cast::<AnyObject>()];
            let _: () = msg_send![class!(CATransaction), commit];
        }
        if !self.presented && !scene.monochrome_sprites.is_empty() {
            self.presented = true;
            eprintln!("Engram: presented Core Graphics window");
        }
    }
}
