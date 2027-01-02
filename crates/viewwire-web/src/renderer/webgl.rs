//! The WebGL 2 renderer.
//!
//! Text is clipped to its layer in the fragment shader, which works under
//! any transform. Shadows are computed in the fragment shader too: a
//! Gaussian-blurred rectangle has a closed form, so no blur pass or
//! offscreen buffer is needed. The only offscreen buffers are the images of
//! subtrees with an effect and the steps of a blurred backdrop, each a
//! framebuffer with a texture. The region of a backdrop is copied with
//! `blitFramebuffer`, from the canvas through a framebuffer of its size,
//! since the canvas may be multisampled and a multisampled blit cannot
//! move pixels. A light's highlight is computed per fragment
//! from the direction toward the eye, which is affine in the layer's
//! coordinates and so is interpolated exactly. Gradients are computed per
//! fragment as well, with their stops uploaded each frame as rows of a float
//! texture. Additive blending is a change of the blend function between
//! draw calls. The WebGPU renderer's shader does the same in WGSL; keep the
//! two in step.

use viewwire_display::{BlendMode, DrawCommand};
use wasm_bindgen::{JsCast, JsValue};
use web_sys::{
    CanvasRenderingContext2d, HtmlCanvasElement, WebGl2RenderingContext as Gl, WebGlBuffer,
    WebGlFramebuffer, WebGlProgram, WebGlShader, WebGlTexture, WebGlUniformLocation,
    WebGlVertexArrayObject,
};

use super::Target;
use super::frame::{
    ATTRIBUTES, Batch, Copy, Frame, GRADIENT_FLOATS, GRADIENT_TEXELS, Pass, TextSize,
    VERTEX_FLOATS, VERTICES_PER_QUAD,
};
use super::pictures::PictureCache;
use super::text::{TextCache, canvas_2d};

const VERTEX_SHADER: &str = include_str!("shaders/layers.vert");

const FRAGMENT_SHADER: &str = include_str!("shaders/layers.frag");

/// Attribute names, in the order of [`ATTRIBUTES`].
const ATTRIBUTE_NAMES: [&str; 15] = [
    "a_position",
    "a_uv",
    "a_local",
    "a_box",
    "a_rect",
    "a_shape",
    "a_color",
    "a_toward_eye",
    "a_normal",
    "a_light",
    "a_specular",
    "a_clip0",
    "a_clip0_box",
    "a_clip1",
    "a_clip1_box",
];

pub struct WebGl {
    gl: Gl,
    _program: WebGlProgram,
    _vertex_array: WebGlVertexArrayObject,
    buffer: WebGlBuffer,
    gradient_texture: WebGlTexture,
    texts: TextCache<WebGlTexture>,
    pictures: PictureCache<WebGlTexture>,
    /// The offscreen images, by number, kept between frames.
    images: Vec<Image>,
    /// What a backdrop on the screen is copied through, as large as the
    /// canvas.
    screen_copy: Option<Image>,
    /// Size of the canvas in device pixels.
    canvas_size: (i32, i32),
    /// The height of what a pass draws into, for a blurred backdrop.
    target_height: WebGlUniformLocation,
    /// Two canvases that text mipmaps are drawn into, each level from the
    /// one before, as the WebGPU renderer draws them.
    mip_canvases: [(HtmlCanvasElement, CanvasRenderingContext2d); 2],
}

/// An offscreen image: a texture, the framebuffer that draws into it, and its
/// size in device pixels.
struct Image {
    framebuffer: WebGlFramebuffer,
    texture: WebGlTexture,
    size: (u32, u32),
}

impl WebGl {
    pub fn new(canvas: &HtmlCanvasElement) -> Result<Self, JsValue> {
        let gl: Gl = canvas
            .get_context("webgl2")?
            .ok_or("WebGL 2 is not available")?
            .dyn_into()?;
        let program = link_program(&gl)?;
        gl.use_program(Some(&program));

        let vertex_array = gl
            .create_vertex_array()
            .ok_or("cannot create vertex array")?;
        gl.bind_vertex_array(Some(&vertex_array));
        let buffer = gl.create_buffer().ok_or("cannot create buffer")?;
        gl.bind_buffer(Gl::ARRAY_BUFFER, Some(&buffer));

        let stride = (VERTEX_FLOATS * size_of::<f32>()) as i32;
        for (name, (offset, size)) in ATTRIBUTE_NAMES.into_iter().zip(ATTRIBUTES) {
            let location = attribute(&gl, &program, name)?;
            gl.enable_vertex_attrib_array(location);
            gl.vertex_attrib_pointer_with_i32(
                location,
                size as i32,
                Gl::FLOAT,
                false,
                stride,
                (offset * size_of::<f32>()) as i32,
            );
        }

        // Text is on texture unit 0, the default; gradients on unit 1.
        gl.uniform1i(Some(&uniform(&gl, &program, "u_gradients")?), 1);
        let target_height = uniform(&gl, &program, "u_target_height")?;
        let gradient_texture = gl.create_texture().ok_or("cannot create texture")?;
        gl.active_texture(Gl::TEXTURE1);
        gl.bind_texture(Gl::TEXTURE_2D, Some(&gradient_texture));
        for (parameter, value) in [
            (Gl::TEXTURE_MIN_FILTER, Gl::NEAREST),
            (Gl::TEXTURE_MAG_FILTER, Gl::NEAREST),
            (Gl::TEXTURE_WRAP_S, Gl::CLAMP_TO_EDGE),
            (Gl::TEXTURE_WRAP_T, Gl::CLAMP_TO_EDGE),
        ] {
            gl.tex_parameteri(Gl::TEXTURE_2D, parameter, value as i32);
        }
        gl.active_texture(Gl::TEXTURE0);

        gl.enable(Gl::BLEND);
        set_blend(&gl, BlendMode::Normal);

        Ok(WebGl {
            gl,
            _program: program,
            _vertex_array: vertex_array,
            buffer,
            gradient_texture,
            texts: TextCache::new(),
            pictures: PictureCache::new(),
            images: Vec::new(),
            screen_copy: None,
            canvas_size: (canvas.width() as i32, canvas.height() as i32),
            target_height,
            mip_canvases: [canvas_2d()?, canvas_2d()?],
        })
    }

    /// Called when the canvas's backing store changed size.
    pub fn resized(&mut self, width: u32, height: u32) {
        self.canvas_size = (width as i32, height as i32);
    }

    /// Whether the context was lost, for example because the GPU was reset.
    pub fn is_lost(&self) -> bool {
        self.gl.is_context_lost()
    }

    /// Whether pictures have loaded since the last frame.
    pub fn pictures_need_frame(&self, now: f64) -> bool {
        self.pictures.need_frame(now)
    }

    /// Clears the canvas and draws `commands`, building them into `frame`.
    pub fn render(&mut self, commands: &[DrawCommand], target: &Target, frame: &mut Frame) {
        self.texts.begin_frame();
        let (gl, mip_canvases) = (&self.gl, &self.mip_canvases);
        // Pictures are uploaded like text: premultiplied, with mipmaps.
        self.pictures.begin_frame(target.now, |canvas, size| {
            upload_text(gl, mip_canvases, canvas, size)
        });
        let mut texts = self.texts.source(target.rasterizer, |canvas, size| {
            upload_text(gl, mip_canvases, canvas, size)
        });
        // WebGL draws into an 8-bit canvas: no HDR.
        frame.build(
            commands,
            target.logical_size,
            target.scale,
            false,
            &mut texts,
            &mut self.pictures,
        );
        let (width, height) = target.logical_size;
        if width > 0.0 && height > 0.0 {
            self.submit(frame);
        } else {
            gl.clear_color(0.0, 0.0, 0.0, 0.0);
            gl.clear(Gl::COLOR_BUFFER_BIT);
        }
        let gl = &self.gl;
        self.texts
            .free_unused(|texture| gl.delete_texture(Some(&texture)));
        self.pictures
            .free_unused(|texture| gl.delete_texture(Some(&texture)));
    }

    /// Uploads the frame's vertices and gradients and issues its draw calls.
    fn submit(&mut self, frame: &Frame) {
        let gl = &self.gl;
        gl.bind_buffer(Gl::ARRAY_BUFFER, Some(&self.buffer));
        // SAFETY: the view borrows the vertices without copying and is
        // consumed by `buffer_data` before any Rust allocation could move or
        // free that memory.
        unsafe {
            let view = js_sys::Float32Array::view(&frame.vertices);
            gl.buffer_data_with_array_buffer_view(Gl::ARRAY_BUFFER, &view, Gl::STREAM_DRAW);
        }
        self.upload_gradients(frame);

        // Images no longer drawn are freed.
        let image_count = frame.image_count();
        for image in self.images.drain(image_count.min(self.images.len())..) {
            gl.delete_framebuffer(Some(&image.framebuffer));
            gl.delete_texture(Some(&image.texture));
        }
        if !frame.passes.iter().any(|pass| pass.copy.is_some())
            && let Some(image) = self.screen_copy.take()
        {
            gl.delete_framebuffer(Some(&image.framebuffer));
            gl.delete_texture(Some(&image.texture));
        }
        for pass in &frame.passes {
            if let Err(error) = self.draw_pass(pass) {
                web_sys::console::warn_1(&format!("cannot draw a pass: {error:?}").into());
            }
        }
    }

    /// Binds what `pass` draws into, clears it unless the pass keeps what
    /// is there or copies into it, and draws its batches.
    fn draw_pass(&mut self, pass: &Pass) -> Result<(), JsValue> {
        let (framebuffer, width, height) = match pass.image {
            Some((index, width, height)) => {
                let framebuffer = self.image(index, width, height)?.framebuffer.clone();
                (Some(framebuffer), width as i32, height as i32)
            }
            None => (None, self.canvas_size.0, self.canvas_size.1),
        };
        if let Some(copy) = pass.copy {
            self.copy(copy, framebuffer.as_ref(), (width, height))?;
        }
        let gl = &self.gl;
        gl.bind_framebuffer(Gl::FRAMEBUFFER, framebuffer.as_ref());
        // The texture of the image drawn into may still be bound, from when
        // it was made or drawn in an earlier frame; sampling it while
        // drawing into it is a feedback loop, which WebGL refuses even for
        // quads that do not sample. Each textured batch binds its own.
        gl.bind_texture(Gl::TEXTURE_2D, None);
        gl.viewport(0, 0, width, height);
        gl.uniform1f(Some(&self.target_height), height as f32);
        if !pass.keep && pass.copy.is_none() {
            gl.clear_color(0.0, 0.0, 0.0, 0.0);
            gl.clear(Gl::COLOR_BUFFER_BIT);
        }
        let mut current_blend = BlendMode::Normal;
        set_blend(gl, current_blend);
        for batch in &pass.batches {
            let blend = batch.blend();
            if blend != current_blend {
                set_blend(gl, blend);
                current_blend = blend;
            }
            match batch {
                Batch::Fills { first, count, .. } => {
                    gl.draw_arrays(Gl::TRIANGLES, *first as i32, *count as i32);
                }
                Batch::Text { first, key, .. } => {
                    let Some(texture) = self.texts.texture(key) else {
                        continue;
                    };
                    gl.bind_texture(Gl::TEXTURE_2D, Some(texture));
                    gl.draw_arrays(Gl::TRIANGLES, *first as i32, VERTICES_PER_QUAD as i32);
                }
                Batch::Image { first, image, .. } => {
                    let Some(image) = self.images.get(*image) else {
                        continue;
                    };
                    gl.bind_texture(Gl::TEXTURE_2D, Some(&image.texture));
                    gl.draw_arrays(Gl::TRIANGLES, *first as i32, VERTICES_PER_QUAD as i32);
                }
                Batch::Picture { first, url, .. } => {
                    let Some(texture) = self.pictures.texture(url) else {
                        continue;
                    };
                    gl.bind_texture(Gl::TEXTURE_2D, Some(texture));
                    gl.draw_arrays(Gl::TRIANGLES, *first as i32, VERTICES_PER_QUAD as i32);
                }
            }
        }
        Ok(())
    }

    /// Copies the region that `copy` names into the top left of the image
    /// that `destination` draws into, of `size` pixels, as much of it as
    /// the source holds. Rows of a framebuffer go up, so the region's top
    /// is at the top of both.
    fn copy(
        &mut self,
        copy: Copy,
        destination: Option<&WebGlFramebuffer>,
        size: (i32, i32),
    ) -> Result<(), JsValue> {
        let (source, source_size) = match copy.source {
            Some(index) => match self.images.get(index) {
                Some(image) => (
                    image.framebuffer.clone(),
                    (image.size.0 as i32, image.size.1 as i32),
                ),
                None => return Ok(()),
            },
            None => {
                let (width, height) = self.canvas_size;
                let current = self.screen_copy.as_ref().map(|image| image.size);
                if current != Some((width as u32, height as u32)) {
                    let image = new_image(&self.gl, width as u32, height as u32)?;
                    if let Some(old) = self.screen_copy.replace(image) {
                        self.gl.delete_framebuffer(Some(&old.framebuffer));
                        self.gl.delete_texture(Some(&old.texture));
                    }
                }
                let through = self
                    .screen_copy
                    .as_ref()
                    .ok_or("no copy of the screen")?
                    .framebuffer
                    .clone();
                (through, self.canvas_size)
            }
        };
        let (x, y) = (copy.x as i32, copy.y as i32);
        let width = size.0.min(source_size.0 - x);
        let height = size.1.min(source_size.1 - y);
        if width <= 0 || height <= 0 {
            return Ok(());
        }
        let gl = &self.gl;
        let bottom = source_size.1 - y - height;
        if copy.source.is_none() {
            // A multisampled canvas resolves only into the same rectangle.
            gl.bind_framebuffer(Gl::READ_FRAMEBUFFER, None);
            gl.bind_framebuffer(Gl::DRAW_FRAMEBUFFER, Some(&source));
            gl.blit_framebuffer(
                x,
                bottom,
                x + width,
                bottom + height,
                x,
                bottom,
                x + width,
                bottom + height,
                Gl::COLOR_BUFFER_BIT,
                Gl::NEAREST,
            );
        }
        gl.bind_framebuffer(Gl::READ_FRAMEBUFFER, Some(&source));
        gl.bind_framebuffer(Gl::DRAW_FRAMEBUFFER, destination);
        gl.blit_framebuffer(
            x,
            bottom,
            x + width,
            bottom + height,
            0,
            size.1 - height,
            width,
            size.1,
            Gl::COLOR_BUFFER_BIT,
            Gl::NEAREST,
        );
        Ok(())
    }

    /// Offscreen image `index`, made, or made again at a new size, to be
    /// `width` by `height` device pixels. Images are numbered in the order
    /// their passes come, so the ones before `index` exist.
    fn image(&mut self, index: usize, width: u32, height: u32) -> Result<&Image, JsValue> {
        let gl = &self.gl;
        let current = self.images.get(index).map(|image| image.size);
        if current == Some((width, height)) {
            return Ok(&self.images[index]);
        }
        if index > self.images.len() {
            return Err("offscreen images out of order".into());
        }
        let image = new_image(gl, width, height)?;
        if current.is_some() {
            let old = std::mem::replace(&mut self.images[index], image);
            gl.delete_framebuffer(Some(&old.framebuffer));
            gl.delete_texture(Some(&old.texture));
        } else {
            self.images.push(image);
        }
        Ok(&self.images[index])
    }

    /// Uploads the frame's gradients to texture unit 1.
    fn upload_gradients(&self, frame: &Frame) {
        let gl = &self.gl;
        gl.active_texture(Gl::TEXTURE1);
        gl.bind_texture(Gl::TEXTURE_2D, Some(&self.gradient_texture));
        debug_assert_eq!(frame.gradients.len() % GRADIENT_FLOATS, 0);
        // SAFETY: as for the vertices, the view is consumed by the upload
        // before any Rust allocation could move or free the data.
        let result = unsafe {
            let view = js_sys::Float32Array::view(&frame.gradients);
            gl.tex_image_2d_with_i32_and_i32_and_i32_and_format_and_type_and_opt_array_buffer_view(
                Gl::TEXTURE_2D,
                0,
                Gl::RGBA32F as i32,
                GRADIENT_TEXELS as i32,
                frame.gradient_rows() as i32,
                0,
                Gl::RGBA,
                Gl::FLOAT,
                Some(&view),
            )
        };
        if result.is_err() {
            web_sys::console::warn_1(&"cannot upload gradients".into());
        }
        gl.active_texture(Gl::TEXTURE0);
    }
}

/// A texture of `width` by `height` pixels and a framebuffer that draws
/// into it.
fn new_image(gl: &Gl, width: u32, height: u32) -> Result<Image, JsValue> {
    let texture = gl.create_texture().ok_or("cannot create texture")?;
    gl.bind_texture(Gl::TEXTURE_2D, Some(&texture));
    for (parameter, value) in [
        (Gl::TEXTURE_MIN_FILTER, Gl::LINEAR),
        (Gl::TEXTURE_MAG_FILTER, Gl::LINEAR),
        (Gl::TEXTURE_WRAP_S, Gl::CLAMP_TO_EDGE),
        (Gl::TEXTURE_WRAP_T, Gl::CLAMP_TO_EDGE),
    ] {
        gl.tex_parameteri(Gl::TEXTURE_2D, parameter, value as i32);
    }
    gl.tex_storage_2d(Gl::TEXTURE_2D, 1, Gl::RGBA8, width as i32, height as i32);
    let framebuffer = gl.create_framebuffer().ok_or("cannot create framebuffer")?;
    gl.bind_framebuffer(Gl::FRAMEBUFFER, Some(&framebuffer));
    gl.framebuffer_texture_2d(
        Gl::FRAMEBUFFER,
        Gl::COLOR_ATTACHMENT0,
        Gl::TEXTURE_2D,
        Some(&texture),
        0,
    );
    Ok(Image {
        framebuffer,
        texture,
        size: (width, height),
    })
}

/// Uploads the rasterized text or the picture in `canvas` as a texture
/// with a full chain of mipmaps, each drawn by the 2D canvas at half the
/// size of the one before, or returns `None` if the GPU cannot hold one
/// that large.
///
/// Not `generateMipmap`, whose filter OpenGL ES 3.0 leaves to the
/// implementation: on an NVIDIA L4 it drops the odd row of a level with an
/// odd side, so small text drew unlike the WebGPU renderer's, by up to 85
/// (docs/experiments/gpu-in-headless-chromium.md in the wireos repository).
fn upload_text(
    gl: &Gl,
    mip_canvases: &[(HtmlCanvasElement, CanvasRenderingContext2d); 2],
    canvas: &HtmlCanvasElement,
    size: TextSize,
) -> Option<WebGlTexture> {
    // A texture larger than the limit is not an exception but a GL error,
    // and the incomplete texture would be drawn as opaque black.
    let max = gl
        .get_parameter(Gl::MAX_TEXTURE_SIZE)
        .ok()
        .and_then(|value| value.as_f64())
        // The least MAX_TEXTURE_SIZE that WebGL 2 promises, from
        // OpenGL ES 3.0's minimums.
        .unwrap_or(2048.0);
    if f64::from(size.width.max(size.height)) > max {
        return None;
    }
    let texture = gl.create_texture()?;
    gl.bind_texture(Gl::TEXTURE_2D, Some(&texture));
    for (parameter, value) in [
        // Mipmaps keep text smooth when a layer is scaled down or tilted
        // away.
        (Gl::TEXTURE_MIN_FILTER, Gl::LINEAR_MIPMAP_LINEAR),
        (Gl::TEXTURE_MAG_FILTER, Gl::LINEAR),
        (Gl::TEXTURE_WRAP_S, Gl::CLAMP_TO_EDGE),
        (Gl::TEXTURE_WRAP_T, Gl::CLAMP_TO_EDGE),
    ] {
        gl.tex_parameteri(Gl::TEXTURE_2D, parameter, value as i32);
    }
    // Premultiplied, so that alpha is the coverage of each pixel. Only for
    // this upload: browsers apply the flag to array uploads too, and the
    // gradient table is premultiplied already.
    gl.pixel_storei(Gl::UNPACK_PREMULTIPLY_ALPHA_WEBGL, 1);
    let uploaded = upload_levels(gl, mip_canvases, canvas, size);
    gl.pixel_storei(Gl::UNPACK_PREMULTIPLY_ALPHA_WEBGL, 0);
    if uploaded.is_err() {
        gl.delete_texture(Some(&texture));
        return None;
    }
    Some(texture)
}

/// Uploads `canvas` as level 0 of the bound texture, and every level after
/// it, down to one pixel, drawn from the level before at half its size;
/// a texture that lacks a level is incomplete, and drawn black.
fn upload_levels(
    gl: &Gl,
    mip_canvases: &[(HtmlCanvasElement, CanvasRenderingContext2d); 2],
    canvas: &HtmlCanvasElement,
    size: TextSize,
) -> Result<(), JsValue> {
    let levels = u32::BITS - size.width.max(size.height).leading_zeros();
    let (mut width, mut height) = (size.width, size.height);
    let mut source = canvas;
    for level in 0..levels {
        if level > 0 {
            let (next_width, next_height) = ((width / 2).max(1), (height / 2).max(1));
            let (mip_canvas, context) = &mip_canvases[level as usize % 2];
            mip_canvas.set_width(next_width);
            mip_canvas.set_height(next_height);
            context.draw_image_with_html_canvas_element_and_dw_and_dh(
                source,
                0.0,
                0.0,
                f64::from(next_width),
                f64::from(next_height),
            )?;
            (width, height, source) = (next_width, next_height, mip_canvas);
        }
        gl.tex_image_2d_with_u32_and_u32_and_html_canvas_element(
            Gl::TEXTURE_2D,
            level as i32,
            Gl::RGBA as i32,
            Gl::RGBA,
            Gl::UNSIGNED_BYTE,
            source,
        )?;
    }
    Ok(())
}

fn set_blend(gl: &Gl, blend: BlendMode) {
    // Colors are premultiplied, matching the canvas's default
    // premultiplied-alpha compositing with the page.
    match blend {
        BlendMode::Normal => gl.blend_func(Gl::ONE, Gl::ONE_MINUS_SRC_ALPHA),
        BlendMode::Add => gl.blend_func(Gl::ONE, Gl::ONE),
    }
}

fn attribute(gl: &Gl, program: &WebGlProgram, name: &str) -> Result<u32, JsValue> {
    let location = gl.get_attrib_location(program, name);
    u32::try_from(location).map_err(|_| JsValue::from_str(&format!("missing attribute {name}")))
}

fn uniform(gl: &Gl, program: &WebGlProgram, name: &str) -> Result<WebGlUniformLocation, JsValue> {
    gl.get_uniform_location(program, name)
        .ok_or_else(|| JsValue::from_str(&format!("missing uniform {name}")))
}

fn compile_shader(gl: &Gl, kind: u32, source: &str) -> Result<WebGlShader, JsValue> {
    let shader = gl.create_shader(kind).ok_or("cannot create shader")?;
    gl.shader_source(&shader, source);
    gl.compile_shader(&shader);
    if gl
        .get_shader_parameter(&shader, Gl::COMPILE_STATUS)
        .as_bool()
        == Some(true)
    {
        Ok(shader)
    } else {
        let log = gl.get_shader_info_log(&shader).unwrap_or_default();
        Err(JsValue::from_str(&format!(
            "shader compilation failed: {log}"
        )))
    }
}

fn link_program(gl: &Gl) -> Result<WebGlProgram, JsValue> {
    let vertex = compile_shader(gl, Gl::VERTEX_SHADER, VERTEX_SHADER)?;
    let fragment = compile_shader(gl, Gl::FRAGMENT_SHADER, FRAGMENT_SHADER)?;
    let program = gl.create_program().ok_or("cannot create program")?;
    gl.attach_shader(&program, &vertex);
    gl.attach_shader(&program, &fragment);
    gl.link_program(&program);
    if gl
        .get_program_parameter(&program, Gl::LINK_STATUS)
        .as_bool()
        == Some(true)
    {
        Ok(program)
    } else {
        let log = gl.get_program_info_log(&program).unwrap_or_default();
        Err(JsValue::from_str(&format!("program linking failed: {log}")))
    }
}
