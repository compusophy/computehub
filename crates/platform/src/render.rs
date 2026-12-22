//! The WebGL2 side of the gfx contract: one program, one VAO, one instance
//! buffer, one R8 atlas texture, one instanced draw per frame, and one more
//! per image a frame shows (a cartridge's surface, copied as it changes). A living grain moves
//! with no new list: [`Renderer::regrain`] draws the last one again, the grain's count moved.

use gfx::{Atlas, DrawList, INSTANCE_BYTES, Rgba};
use wasm_bindgen::{JsCast, JsValue};
use web_sys::WebGl2RenderingContext as Gl;
use web_sys::{
    EventTarget, HtmlCanvasElement, OffscreenCanvas, WebGlBuffer, WebGlContextAttributes,
    WebGlPowerPreference, WebGlProgram, WebGlShader, WebGlTexture, WebGlUniformLocation,
    WebGlVertexArrayObject,
};

/// What frames are drawn into: the page's `<canvas id="os">`, or an `OffscreenCanvas` another
/// page shows as it likes (the OS mounted there: [`crate::mount`]), which keeps its last frame
/// until the next so that page can copy it whenever it draws.
#[derive(Clone)]
pub(crate) enum Surface {
    Page(HtmlCanvasElement),
    Off(OffscreenCanvas),
}

impl Surface {
    /// Where its context's loss and restoring are heard.
    pub(crate) fn target(&self) -> &EventTarget {
        match self {
            Surface::Page(c) => c,
            Surface::Off(c) => c,
        }
    }

    fn context(&self, attrs: &WebGlContextAttributes) -> Result<Option<js_sys::Object>, JsValue> {
        match self {
            Surface::Page(c) => c.get_context_with_context_options("webgl2", attrs),
            Surface::Off(c) => c.get_context_with_context_options("webgl2", attrs),
        }
    }

    fn set_size(&self, (w, h): (u32, u32)) {
        match self {
            Surface::Page(c) => (c.set_width(w), c.set_height(h)),
            Surface::Off(c) => (c.set_width(w), c.set_height(h)),
        };
    }
}

/// The instance attributes as (location, GL type, normalized, byte offset),
/// each a vec4 with divisor 1, matching [`gfx::VERTEX_SHADER`]'s `a_rect`,
/// `a_params`, `a_color` (bytes), `a_clip`, `a_uv`, `a_color2` (bytes).
#[rustfmt::skip]
pub(crate) const ATTRIBS: [(u32, u32, bool, i32); 6] = [
    (0, Gl::FLOAT, false, 0), (1, Gl::FLOAT, false, 16), (2, Gl::UNSIGNED_BYTE, true, 32),
    (3, Gl::FLOAT, false, 36), (4, Gl::FLOAT, false, 52), (5, Gl::UNSIGNED_BYTE, true, 68),
];

/// The smallest GL instance buffer, in bytes.
pub(crate) const MIN_CAPACITY: usize = 16 * 1024;

/// Draws [`gfx::DrawList`]s into the canvas at the size and pixel ratio of
/// the last [`crate::Event::Resize`]. Lent to [`crate::App::frame`].
pub struct Renderer {
    gl: Gl,
    canvas: Surface,
    program: WebGlProgram,
    vao: WebGlVertexArrayObject,
    buffer: WebGlBuffer,
    texture: WebGlTexture,
    u_viewport: Option<WebGlUniformLocation>,
    u_dpr: Option<WebGlUniformLocation>,
    u_atlas: Option<WebGlUniformLocation>,
    u_atlas_size: Option<WebGlUniformLocation>,
    u_image: Option<WebGlUniformLocation>,
    u_grain: Option<WebGlUniformLocation>,
    images: Vec<Image>,
    /// The last frame's runs, each its end and the image it ends at, and its clear color; and
    /// the frames drawn, which a living grain's pattern follows (`u_grain`, below 2^24).
    runs: Vec<(usize, Option<u32>)>,
    clear: [f32; 3],
    grain: u32,
    bytes: Vec<u8>,             // the reused encode buffer
    capacity: usize,            // the GL buffer's size in bytes
    backing: (u32, u32),        // the size last written to the canvas
    texels: Option<(u32, u32)>, // the texture's storage size, once allocated
    css: (f32, f32),
    dpr: f32,
    /// Whether the processor does the drawing ([`by_cpu`]).
    pub(crate) by_cpu: bool,
}

/// Whether what draws, as the browser names it, is the processor playing a graphics card, as on
/// a machine without a working one: there each frame costs all it has (a living grain, over four
/// of an old laptop's eight threads). By bytes: `str::contains` costs the boot 5 KB.
pub(crate) fn by_cpu(name: &str) -> bool {
    let known = ["llvmpipe", "softpipe", "SwiftShader", "Software", "Basic Render"];
    known.iter().any(|n| name.as_bytes().windows(n.len()).any(|w| w == n.as_bytes()))
}

/// WEBGL_debug_renderer_info's UNMASKED_RENDERER_WEBGL.
const RENDERER: u32 = 0x9246;

impl Renderer {
    /// Creates the context and GPU objects; an error names the failed step
    /// (with the info log for shaders).
    pub(crate) fn new(canvas: &Surface) -> Result<Renderer, String> {
        // The rest of the attributes keep their defaults (no stencil, premultiplied alpha, no
        // preserved drawing buffer but offscreen, whose host copies the last frame when it will).
        let attrs = WebGlContextAttributes::new();
        attrs.set_alpha(false);
        attrs.set_antialias(false);
        attrs.set_depth(false);
        attrs.set_power_preference(WebGlPowerPreference::LowPower);
        attrs.set_preserve_drawing_buffer(matches!(canvas, Surface::Off(_)));
        let gl: Gl = canvas
            .context(&attrs)
            .map_err(|e| String::from("getContext(\"webgl2\") threw: ") + &crate::js_text(&e))?
            .ok_or("WebGL2 is not available")?
            .unchecked_into();

        let program = link(&gl)?;
        let uniform = |name| gl.get_uniform_location(&program, name);
        let (u_viewport, u_dpr) = (uniform("u_viewport"), uniform("u_dpr"));
        let (u_atlas, u_atlas_size) = (uniform("u_atlas"), uniform("u_atlas_size"));
        let (u_image, u_grain) = (uniform("u_image"), uniform("u_grain"));

        let vao = gl.create_vertex_array().ok_or("createVertexArray failed")?;
        let buffer = gl.create_buffer().ok_or("createBuffer failed")?;
        gl.bind_vertex_array(Some(&vao));
        gl.bind_buffer(Gl::ARRAY_BUFFER, Some(&buffer));
        for (loc, ty, normalized, offset) in ATTRIBS {
            gl.enable_vertex_attrib_array(loc);
            let stride = INSTANCE_BYTES as i32;
            gl.vertex_attrib_pointer_with_i32(loc, 4, ty, normalized, stride, offset);
            gl.vertex_attrib_divisor(loc, 1);
        }
        gl.bind_vertex_array(None);

        // The atlas texture; its storage comes with the first draw.
        let texture = gl.create_texture().ok_or("createTexture failed")?;
        gl.bind_texture(Gl::TEXTURE_2D, Some(&texture));
        #[rustfmt::skip]
        let params = [(Gl::TEXTURE_MIN_FILTER, Gl::NEAREST), (Gl::TEXTURE_MAG_FILTER, Gl::NEAREST),
            (Gl::TEXTURE_WRAP_S, Gl::CLAMP_TO_EDGE), (Gl::TEXTURE_WRAP_T, Gl::CLAMP_TO_EDGE)];
        for (p, v) in params {
            gl.tex_parameteri(Gl::TEXTURE_2D, p, v as i32);
        }

        // The name can be asked for once the extension is; a browser without it says nothing.
        let _ = gl.get_extension("WEBGL_debug_renderer_info");
        let name = gl.get_parameter(RENDERER).ok().and_then(|n| n.as_string());
        let by_cpu = name.is_some_and(|n| by_cpu(&n));

        #[rustfmt::skip]
        let r = Renderer { gl, canvas: canvas.clone(), program, vao, buffer, texture, u_viewport,
            u_dpr, u_atlas, u_atlas_size, u_image, u_grain, images: Vec::new(), runs: Vec::new(),
            clear: [0.0; 3], grain: 0, bytes: Vec::new(), capacity: 0, backing: (0, 0),
            texels: None, css: (0.0, 0.0), dpr: 1.0, by_cpu };
        Ok(r)
    }

    /// The device pixel ratio, as last measured.
    pub fn dpr(&self) -> f32 {
        self.dpr
    }

    /// The last frame's size in device pixels.
    pub(crate) fn backing(&self) -> (u32, u32) {
        self.backing
    }

    /// The last frame as RGBA rows, the top first, into `out` ([`Renderer::backing`]'s width
    /// times height times 4 bytes); false when `out` is another size or the read fails.
    pub(crate) fn pixels(&self, out: &mut [u8]) -> bool {
        let (w, h) = (self.backing.0 as usize, self.backing.1 as usize);
        if w == 0 || out.len() != w * h * 4 {
            return false;
        }
        let (gw, gh) = (self.backing.0 as i32, self.backing.1 as i32);
        let read = self.gl.read_pixels_with_opt_u8_array(
            0,
            0,
            gw,
            gh,
            Gl::RGBA,
            Gl::UNSIGNED_BYTE,
            Some(&mut *out),
        );
        // GL reads from the bottom row up.
        let row = w * 4;
        for y in 0..h / 2 {
            let (top, rest) = out.split_at_mut((h - 1 - y) * row);
            top[y * row..(y + 1) * row].swap_with_slice(&mut rest[..row]);
        }
        read.is_ok()
    }

    pub(crate) fn set_size(&mut self, w: f32, h: f32, dpr: f32) {
        self.css = (w, h);
        self.dpr = dpr;
    }

    /// Sizes the backing store to `round(css * dpr)`, clears to `clear`
    /// (opaque) and draws every instance of `list` in one call, or a run per
    /// image it shows, that image's texture bound (a cartridge's surface,
    /// copied when its frame count moved). Glyphs sample
    /// `atlas` through an `R8` texture: uploaded whole at first, after a
    /// context restore or a size change, else just its dirty row band, so
    /// pass the same atlas every frame.
    pub fn draw(&mut self, list: &DrawList, clear: Rgba, atlas: &mut Atlas) {
        let gl = &self.gl;
        let size = backing_size(self.css, self.dpr);
        if size != self.backing {
            self.canvas.set_size(size);
            self.backing = size;
        }
        gl.viewport(0, 0, gl.drawing_buffer_width(), gl.drawing_buffer_height());
        self.clear = clear_rgb(clear);
        self.runs.clear();
        if list.is_empty() {
            return self.paint();
        }

        list.encode_into(&mut self.bytes);
        gl.bind_buffer(Gl::ARRAY_BUFFER, Some(&self.buffer));
        let len = self.bytes.len();
        if len > self.capacity {
            // Grow with zero-padded headroom, so later frames take bufferSubData.
            self.capacity = grow_capacity(len);
            self.bytes.resize(self.capacity, 0);
            gl.buffer_data_with_u8_array(Gl::ARRAY_BUFFER, &self.bytes, Gl::DYNAMIC_DRAW);
            self.bytes.truncate(len);
        } else {
            gl.buffer_sub_data_with_i32_and_u8_array(Gl::ARRAY_BUFFER, 0, &self.bytes);
        }
        self.sync_atlas(atlas);

        let gl = &self.gl;
        let (aw, ah) = atlas.size();
        gl.enable(Gl::BLEND);
        gl.blend_func(Gl::ONE, Gl::ONE_MINUS_SRC_ALPHA);
        gl.use_program(Some(&self.program));
        gl.uniform2f(self.u_viewport.as_ref(), self.css.0, self.css.1);
        gl.uniform1f(self.u_dpr.as_ref(), self.dpr);
        gl.uniform1i(self.u_atlas.as_ref(), 0);
        gl.uniform2f(self.u_atlas_size.as_ref(), aw as f32, ah as f32);
        gl.uniform1i(self.u_image.as_ref(), 1);
        // A run ends at each image, drawn with its texture on unit 1.
        self.runs.extend(list.images().map(|(i, id)| (i + 1, Some(id))));
        self.runs.push((list.len(), None));
        self.paint();
        let gl = &self.gl;
        // Textures of cartridges that ended go.
        for i in self.images.iter().filter(|i| !crate::cart::alive(i.id)) {
            gl.delete_texture(Some(&i.texture));
        }
        self.images.retain(|i| crate::cart::alive(i.id));
    }

    /// The last frame again, a living grain's pattern the next (the encoded list, the atlas and
    /// the program's state are as it left them); false before any frame. No list is built.
    pub(crate) fn regrain(&mut self) -> bool {
        if self.runs.is_empty() {
            return false;
        }
        self.gl.use_program(Some(&self.program));
        self.paint();
        true
    }

    /// Clears to the last clear color and draws the last frame's runs, the grain's count moved.
    fn paint(&mut self) {
        let gl = &self.gl;
        let [r, g, b] = self.clear;
        gl.clear_color(r, g, b, 1.0);
        gl.clear(Gl::COLOR_BUFFER_BIT);
        if self.runs.is_empty() {
            return;
        }
        self.grain = (self.grain + 1) & 0xFF_FFFF;
        gl.uniform1f(self.u_grain.as_ref(), self.grain as f32);
        gl.bind_vertex_array(Some(&self.vao));
        let mut start = 0;
        for i in 0..self.runs.len() {
            let (end, image) = self.runs[i];
            if let Some(id) = image {
                self.image(id);
            }
            self.run(start, end);
            start = end;
        }
        self.gl.bind_vertex_array(None);
        self.gl.active_texture(Gl::TEXTURE0);
    }

    /// Instances `start..end` of the encoded list, in one instanced call.
    fn run(&self, start: usize, end: usize) {
        if end <= start {
            return;
        }
        let gl = &self.gl;
        gl.bind_buffer(Gl::ARRAY_BUFFER, Some(&self.buffer));
        let at = (start * INSTANCE_BYTES) as i32;
        for (loc, ty, normalized, offset) in ATTRIBS {
            let stride = INSTANCE_BYTES as i32;
            gl.vertex_attrib_pointer_with_i32(loc, 4, ty, normalized, stride, offset + at);
        }
        let n = i32::try_from(end - start).unwrap_or(i32::MAX);
        gl.draw_arrays_instanced(Gl::TRIANGLE_STRIP, 0, 4, n);
    }

    /// Binds image `id`'s texture to unit 1, first copying the cartridge's surface into it if
    /// its frame count moved since the last copy (the cartridge draws on its own clock).
    fn image(&mut self, id: u32) {
        let gl = &self.gl;
        gl.active_texture(Gl::TEXTURE1);
        let at = match self.images.iter().position(|i| i.id == id) {
            Some(at) => at,
            None => {
                let Some(texture) = gl.create_texture() else { return };
                gl.bind_texture(Gl::TEXTURE_2D, Some(&texture));
                #[rustfmt::skip]
                let params = [(Gl::TEXTURE_MIN_FILTER, Gl::LINEAR), (Gl::TEXTURE_MAG_FILTER, Gl::LINEAR),
                    (Gl::TEXTURE_WRAP_S, Gl::CLAMP_TO_EDGE), (Gl::TEXTURE_WRAP_T, Gl::CLAMP_TO_EDGE)];
                for (p, v) in params {
                    gl.tex_parameteri(Gl::TEXTURE_2D, p, v as i32);
                }
                self.images.push(Image { id, texture, frames: None });
                self.images.len() - 1
            }
        };
        let image = &mut self.images[at];
        gl.bind_texture(Gl::TEXTURE_2D, Some(&image.texture));
        let Some((frames, surface)) = crate::cart::source(id) else { return };
        if image.frames != Some(frames) {
            image.frames = Some(frames);
            // texImage2D(target, level, internalformat, format, type, source): web-sys has no
            // form taking an OffscreenCanvas, so the call is made by name.
            let f = js_sys::Reflect::get(gl, &"texImage2D".into()).ok();
            let f = f.and_then(|f| f.dyn_into::<js_sys::Function>().ok());
            let rgba = Gl::RGBA as f64;
            let args: js_sys::Array = [Gl::TEXTURE_2D as f64, 0.0, rgba, rgba]
                .into_iter()
                .chain([Gl::UNSIGNED_BYTE as f64])
                .map(JsValue::from)
                .chain([surface])
                .collect();
            if let Some(f) = f {
                let _ = f.apply(gl, &args);
            }
        }
    }

    /// Binds the atlas texture to unit 0 and uploads what changed.
    fn sync_atlas(&mut self, atlas: &mut Atlas) {
        let gl = &self.gl;
        gl.active_texture(Gl::TEXTURE0);
        gl.bind_texture(Gl::TEXTURE_2D, Some(&self.texture));
        gl.pixel_storei(Gl::UNPACK_ALIGNMENT, 1);
        let (w, h) = atlas.size();
        let band = atlas.take_dirty();
        let px = atlas.pixels();
        let (fmt, ty) = (Gl::RED, Gl::UNSIGNED_BYTE);
        if self.texels != Some((w, h)) {
            self.texels = Some((w, h));
            let (w, h, r8) = (w as i32, h as i32, Gl::R8 as i32);
            #[rustfmt::skip]
            let _ = gl.tex_image_2d_with_i32_and_i32_and_i32_and_format_and_type_and_opt_u8_array(
                Gl::TEXTURE_2D, 0, r8, w, h, 0, fmt, ty, Some(px));
        } else if let Some((y0, rows, bytes)) = band.and_then(|b| band_bytes(b, w, px.len())) {
            let (y0, w, rows) = (y0 as i32, w as i32, rows as i32);
            #[rustfmt::skip]
            let _ = gl.tex_sub_image_2d_with_i32_and_i32_and_u32_and_type_and_opt_u8_array(
                Gl::TEXTURE_2D, 0, 0, y0, w, rows, fmt, ty, Some(&px[bytes]));
        }
    }
}

/// A cartridge's frames as a texture: whose, and the frame count last copied into it.
struct Image {
    id: u32,
    texture: WebGlTexture,
    frames: Option<u32>,
}

/// For the dirty rows `[y0, y1)` of an atlas `w` wide holding `len` bytes:
/// the first row, the row count and the bytes; `None` if empty or past the end.
pub(crate) fn band_bytes(
    (y0, y1): (u32, u32),
    w: u32,
    len: usize,
) -> Option<(u32, u32, core::ops::Range<usize>)> {
    let start = (y0 as usize).checked_mul(w as usize)?;
    let end = (y1 as usize).checked_mul(w as usize)?;
    (y0 < y1 && end <= len).then(|| (y0, y1 - y0, start..end))
}

/// Compiles and links the gfx shaders, reading compile status only when the
/// link fails, so a good program costs no extra round trips.
fn link(gl: &Gl) -> Result<WebGlProgram, String> {
    let shader = |ty, src| {
        let s = gl.create_shader(ty).ok_or("createShader failed")?;
        gl.shader_source(&s, src);
        gl.compile_shader(&s);
        Ok::<_, &str>(s)
    };
    let vs = shader(Gl::VERTEX_SHADER, gfx::VERTEX_SHADER)?;
    let fs = shader(Gl::FRAGMENT_SHADER, gfx::FRAGMENT_SHADER)?;
    let program = gl.create_program().ok_or("createProgram failed")?;
    gl.attach_shader(&program, &vs);
    gl.attach_shader(&program, &fs);
    gl.link_program(&program);
    let linked = gl.get_program_parameter(&program, Gl::LINK_STATUS).is_truthy();
    let result = if linked {
        Ok(program)
    } else {
        let compiled = |s: &WebGlShader| gl.get_shader_parameter(s, Gl::COMPILE_STATUS).is_truthy();
        let (what, log) = if !compiled(&vs) {
            ("vertex shader failed to compile: ", gl.get_shader_info_log(&vs))
        } else if !compiled(&fs) {
            ("fragment shader failed to compile: ", gl.get_shader_info_log(&fs))
        } else {
            ("shader program failed to link: ", gl.get_program_info_log(&program))
        };
        Err(String::from(what) + &log.unwrap_or_default())
    };
    gl.delete_shader(Some(&vs));
    gl.delete_shader(Some(&fs));
    result
}

/// The canvas backing-store size: `round(css * dpr)` per axis, at least 1.
pub(crate) fn backing_size(css: (f32, f32), dpr: f32) -> (u32, u32) {
    let px = |v: f32| {
        let r = (v * dpr).round();
        if r >= 1.0 { r as u32 } else { 1 }
    };
    (px(css.0), px(css.1))
}

/// A color's sRGB channels as GL floats in `[0, 1]`; alpha is dropped.
pub(crate) fn clear_rgb(c: Rgba) -> [f32; 3] {
    [c.0, c.1, c.2].map(|v| f32::from(v) / 255.0)
}

/// The GL buffer size for `needed` bytes: the next power of two, at least
/// [`MIN_CAPACITY`].
pub(crate) fn grow_capacity(needed: usize) -> usize {
    needed.checked_next_power_of_two().unwrap_or(needed).max(MIN_CAPACITY)
}
