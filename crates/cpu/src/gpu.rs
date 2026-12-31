//! `/dev/gpu`: the worker's GPU, by WebGL2 on a canvas no one sees. WebGL2 is what every device
//! that draws the OS has, so it is what a program may count on wherever it runs; where the
//! browser gives a worker none, or no float target to draw into, the device says ENOSYS and
//! the program multiplies itself.
//!
//! One request ([`wasi::Host::gpu`]): four `u32`s, little-endian ([`ABT`], `a`'s rows, `b`'s
//! rows, `inner`), then `a` and `b`, `f32`s row after row. The answer is `a` times `b`
//! transposed, row after row. A texel holds four numbers, so a row is `inner / 4` texels
//! (padded with zeros), a pixel drawn is four columns of the answer, and each of those is a
//! sum of `dot`s of texels. A GPU rounds as it likes: an answer is right to an f32's last
//! bits, never to the bit.

use core::cell::Cell;

use js_sys::{Float32Array, Object, Uint8Array};
use kernel::wire::{E2BIG, EINVAL, ENOSYS, ENOTSUP};
use wasm_bindgen::JsCast;
use web_sys::WebGlUniformLocation;
use web_sys::{OffscreenCanvas, WebGl2RenderingContext as Gl, WebGlProgram, WebGlTexture};

/// The one request: `a` times `b` transposed.
pub const ABT: u32 = 1;
/// The most numbers a request may bring or its answer hold.
pub const MOST: usize = 1 << 24;

// One triangle over the whole target, from the vertex's number alone.
const VERTEX: &str = "#version 300 es
void main() {
  vec2 p = vec2(float((gl_VertexID << 1) & 2), float(gl_VertexID & 2));
  gl_Position = vec4(p * 2.0 - 1.0, 0.0, 1.0);
}";
// Pixel (x, y) is row y of the answer, columns 4x to 4x + 3: row y of `a` with four rows of `b`.
const FRAGMENT: &str = "#version 300 es
precision highp float;
precision highp sampler2D;
uniform sampler2D a;
uniform sampler2D b;
uniform int inner;
uniform int cols;
out vec4 o;
void main() {
  ivec2 p = ivec2(gl_FragCoord.xy);
  int j = p.x * 4;
  ivec4 at = min(ivec4(j, j + 1, j + 2, j + 3), ivec4(cols - 1));
  vec4 s = vec4(0.0);
  for (int k = 0; k < inner; k++) {
    vec4 x = texelFetch(a, ivec2(k, p.y), 0);
    s.x += dot(x, texelFetch(b, ivec2(k, at.x), 0));
    s.y += dot(x, texelFetch(b, ivec2(k, at.y), 0));
    s.z += dot(x, texelFetch(b, ivec2(k, at.z), 0));
    s.w += dot(x, texelFetch(b, ivec2(k, at.w), 0));
  }
  o = s;
}";

/// The shape a request says, if it is one whole request: `(a's rows, b's rows, inner)`.
pub fn shape(request: &[u8]) -> Result<(usize, usize, usize), u16> {
    let word = |i: usize| {
        let b = request.get(4 * i..4 * i + 4)?;
        Some(u32::from_le_bytes([b[0], b[1], b[2], b[3]]) as usize)
    };
    let words = (word(0), word(1), word(2), word(3));
    let (Some(op), Some(rows), Some(cols), Some(inner)) = words else { return Err(EINVAL) };
    let numbers = rows.checked_add(cols).and_then(|n| n.checked_mul(inner)).ok_or(EINVAL)?;
    let out = rows.checked_mul(cols).ok_or(EINVAL)?;
    if op != ABT as usize || inner == 0 {
        return Err(EINVAL);
    }
    if numbers > MOST || out > MOST {
        return Err(E2BIG);
    }
    if request.len() == 16 + 4 * numbers { Ok((rows, cols, inner)) } else { Err(EINVAL) }
}

/// Rows of `inner` numbers as texels: each row padded with zeros to whole texels of four.
pub fn pack(bytes: &[u8], inner: usize) -> Vec<f32> {
    let wide = inner.div_ceil(4) * 4;
    let mut out = Vec::with_capacity(bytes.len() / 4 / inner.max(1) * wide);
    for row in bytes.chunks_exact(4 * inner.max(1)) {
        out.extend(row.chunks_exact(4).map(|x| f32::from_le_bytes([x[0], x[1], x[2], x[3]])));
        out.resize(out.len() + wide - inner, 0.0);
    }
    out
}

/// The answer's bytes from the pixels read: of each row of `width` pixels, its first `cols`
/// numbers.
pub fn unpack(pixels: &[f32], width: usize, cols: usize) -> Vec<u8> {
    let rows = pixels.chunks_exact((4 * width).max(1));
    rows.flat_map(|row| row.iter().take(cols)).flat_map(|x| x.to_le_bytes()).collect()
}

/// A WebGL2 context with the one program in use and its three textures bound for good: `a`
/// and `b` to read, and the one drawn into.
pub struct Gpu {
    gl: Gl,
    out: WebGlTexture,
    inner: Option<WebGlUniformLocation>,
    cols: Option<WebGlUniformLocation>,
    /// The most texels a texture may be wide or high.
    max: usize,
    /// The size each texture has now: one of the same size is filled, not made again, and the
    /// one drawn into is asked whether it can be only when it changes.
    sizes: [Cell<(usize, usize)>; 3],
}

impl Gpu {
    /// The worker's GPU, if the browser gives one that can draw into floats.
    pub fn new() -> Option<Gpu> {
        // Natively (the tests) there is no browser to ask.
        if !cfg!(target_arch = "wasm32") {
            return None;
        }
        let canvas = OffscreenCanvas::new(1, 1).ok()?;
        let gl: Gl = canvas.get_context("webgl2").ok()??.dyn_into().ok()?;
        gl.get_extension("EXT_color_buffer_float").ok()??;
        let program = program(&gl)?;
        gl.use_program(Some(&program));
        gl.bind_vertex_array(gl.create_vertex_array().as_ref());
        gl.bind_framebuffer(Gl::FRAMEBUFFER, gl.create_framebuffer().as_ref());
        let texture = |unit: u32| {
            let t = gl.create_texture()?;
            gl.active_texture(Gl::TEXTURE0 + unit);
            gl.bind_texture(Gl::TEXTURE_2D, Some(&t));
            let nearest =
                [Gl::TEXTURE_MIN_FILTER, Gl::TEXTURE_MAG_FILTER].map(|k| (k, Gl::NEAREST));
            let clamped = [Gl::TEXTURE_WRAP_S, Gl::TEXTURE_WRAP_T].map(|k| (k, Gl::CLAMP_TO_EDGE));
            for (k, v) in nearest.into_iter().chain(clamped) {
                gl.tex_parameteri(Gl::TEXTURE_2D, k, v as i32);
            }
            Some(t)
        };
        let (_a, _b, out) = (texture(0)?, texture(1)?, texture(2)?);
        gl.uniform1i(gl.get_uniform_location(&program, "a").as_ref(), 0);
        gl.uniform1i(gl.get_uniform_location(&program, "b").as_ref(), 1);
        let inner = gl.get_uniform_location(&program, "inner");
        let cols = gl.get_uniform_location(&program, "cols");
        let max = gl.get_parameter(Gl::MAX_TEXTURE_SIZE).ok()?.as_f64()? as usize;
        Some(Gpu { gl, out, inner, cols, max, sizes: Default::default() })
    }

    /// Gives the texture bound to `unit` a size and, if any, its texels: whether its size
    /// changed.
    fn fill(
        &self,
        unit: u32,
        texels: Option<&Float32Array>,
        size: (usize, usize),
    ) -> Result<bool, u16> {
        let (gl, (w, h)) = (&self.gl, (size.0 as i32, size.1 as i32));
        let view: Option<&Object> = texels.map(AsRef::as_ref);
        let was = self.sizes.get(unit as usize).map(|s| s.replace(size));
        gl.active_texture(Gl::TEXTURE0 + unit);
        let (target, form, kind) = (Gl::TEXTURE_2D, Gl::RGBA, Gl::FLOAT);
        let same = was == Some(size);
        let filled = match (same, view) {
            (true, None) => Ok(()),
            (true, Some(_)) => gl
                .tex_sub_image_2d_with_i32_and_i32_and_u32_and_type_and_opt_array_buffer_view(
                    target, 0, 0, 0, w, h, form, kind, view,
                ),
            (false, _) => gl
                .tex_image_2d_with_i32_and_i32_and_i32_and_format_and_type_and_opt_array_buffer_view(
                    target, 0, Gl::RGBA32F as i32, w, h, 0, form, kind, view,
                ),
        };
        filled.map(|()| !same).map_err(|_| {
            // Its size is not known now.
            if let Some(size) = self.sizes.get(unit as usize) {
                size.set((0, 0));
            }
            ENOTSUP
        })
    }

    /// `a` (`rows` of `inner`) times `b` (`cols` of `inner`) transposed, as the answer's bytes.
    fn product(
        &self,
        (rows, cols, inner): (usize, usize, usize),
        a: &[u8],
        b: &[u8],
    ) -> Result<Vec<u8>, u16> {
        let (gl, texels, width) = (&self.gl, inner.div_ceil(4), cols.div_ceil(4));
        if rows.max(cols).max(texels) > self.max || rows == 0 || cols == 0 {
            return Err(E2BIG);
        }
        self.fill(0, Some(&floats(a, inner)), (texels, rows))?;
        self.fill(1, Some(&floats(b, inner)), (texels, cols))?;
        if self.fill(2, None, (width, rows))? {
            let (target, to) = (Gl::FRAMEBUFFER, Gl::COLOR_ATTACHMENT0);
            gl.framebuffer_texture_2d(target, to, Gl::TEXTURE_2D, Some(&self.out), 0);
            if gl.check_framebuffer_status(target) != Gl::FRAMEBUFFER_COMPLETE {
                self.sizes[2].set((0, 0));
                return Err(ENOTSUP);
            }
        }
        gl.viewport(0, 0, width as i32, rows as i32);
        gl.uniform1i(self.inner.as_ref(), texels as i32);
        gl.uniform1i(self.cols.as_ref(), cols as i32);
        gl.draw_arrays(Gl::TRIANGLES, 0, 3);
        let pixels = Float32Array::new_with_length((4 * width * rows) as u32);
        let (w, h) = (width as i32, rows as i32);
        gl.read_pixels_with_opt_array_buffer_view(
            0,
            0,
            w,
            h,
            Gl::RGBA,
            Gl::FLOAT,
            Some(pixels.as_ref()),
        )
        .map_err(|_| ENOTSUP)?;
        // (A context lost mid-draw reads zeros: the one check that costs no trip to the GPU.)
        if gl.is_context_lost() {
            return Err(ENOTSUP);
        }
        // Whole pixels are the answer as it stands; else each row's last numbers are dropped.
        if cols % 4 == 0 {
            return Ok(Uint8Array::new(&pixels.buffer()).to_vec());
        }
        Ok(unpack(&pixels.to_vec(), width, cols))
    }
}

/// Rows of `inner` numbers, as bytes, as the texels they fill: the bytes themselves where a
/// row is whole texels, else each row padded ([`pack`]).
fn floats(bytes: &[u8], inner: usize) -> Float32Array {
    if inner % 4 == 0 {
        return Float32Array::new(&Uint8Array::from(bytes).buffer());
    }
    Float32Array::from(&pack(bytes, inner)[..])
}

/// The program, compiled and linked, or none if the GPU's compiler refuses it.
fn program(gl: &Gl) -> Option<WebGlProgram> {
    let program = gl.create_program()?;
    for (kind, source) in [(Gl::VERTEX_SHADER, VERTEX), (Gl::FRAGMENT_SHADER, FRAGMENT)] {
        let shader = gl.create_shader(kind)?;
        gl.shader_source(&shader, source);
        gl.compile_shader(&shader);
        gl.attach_shader(&program, &shader);
    }
    gl.link_program(&program);
    gl.get_program_parameter(&program, Gl::LINK_STATUS).as_bool()?.then_some(program)
}

/// The answer to one request by the worker's GPU, which is made at the first: ENOSYS where
/// there is none, EINVAL for what is no request, E2BIG for one past what its textures hold,
/// ENOTSUP for a draw the GPU refused.
pub fn answer(gpu: &mut Option<Option<Gpu>>, request: &[u8]) -> Result<Vec<u8>, u16> {
    let (rows, cols, inner) = shape(request)?;
    let gpu = gpu.get_or_insert_with(Gpu::new).as_ref().ok_or(ENOSYS)?;
    let numbers = request.get(16..).ok_or(EINVAL)?;
    let (a, b) = numbers.split_at_checked(4 * rows * inner).ok_or(EINVAL)?;
    gpu.product((rows, cols, inner), a, b)
}
