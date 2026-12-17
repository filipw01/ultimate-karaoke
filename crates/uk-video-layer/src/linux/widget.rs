//! A widget below the web view in a `GtkOverlay`, for X11 and as the fallback. GTK repaints it together with the web
//! view for every frame. `gl` uploads each frame once per window, `cairo` scales it on the processor.

use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::ffi::c_void;
use std::rc::Rc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};

use glow::HasContext;
use gtk::{cairo, glib, prelude::*};

use super::{Counters, Latest, Redraw, count, lock};
use crate::{Frame, LayerError, LayerStats, Rect, Target, VideoSink};

struct Shared {
    id: u64,
    hole: Mutex<Option<Rect>>,
    latest: Latest,
    last_seq: AtomicU64,
    counters: Counters,
    widget: Arc<Redraw>,
}

impl Target for Shared {
    fn show(&self, frame: Arc<dyn Frame>) {
        count(&self.counters.received);
        *lock(&self.latest) = Some(frame);
        self.widget.queue();
    }

    fn clear(&self) {
        *lock(&self.latest) = None;
        self.widget.queue();
    }
}

impl Shared {
    /// The frame and its place, if there is something to see.
    fn seen(&self) -> Option<(Arc<dyn Frame>, Rect)> {
        let hole = (*lock(&self.hole))?;
        let frame = lock(&self.latest).clone()?;
        let at = hole.fit(frame.size());
        Some((frame, at))
    }

    /// `true` for a frame that was not drawn before.
    fn is_new(&self, frame: &dyn Frame) -> bool {
        let new = self.last_seq.swap(frame.seq(), Ordering::Relaxed) != frame.seq();
        if new {
            count(&self.counters.shown);
        }
        new
    }
}

/// The first lies lowest.
type Pictures = Rc<RefCell<Vec<Arc<Shared>>>>;

pub struct WidgetLayer {
    widget: gtk::Widget,
    redraw: Arc<Redraw>,
    pictures: Pictures,
    made: Cell<u64>,
}

impl WidgetLayer {
    pub fn attach(web_view: &gtk::Widget, gl: bool) -> Result<Self, LayerError> {
        let pictures = Pictures::default();
        let widget = if gl { gl_area(pictures.clone()).upcast() } else { drawing_area(pictures.clone()).upcast() };
        put_below(web_view, &widget)?;
        Ok(Self { redraw: Redraw::of(&widget), widget, pictures, made: Cell::new(0) })
    }

    pub fn picture(&self) -> WidgetPicture {
        self.made.set(self.made.get() + 1);
        let shared = Arc::new(Shared {
            id: self.made.get(),
            hole: Mutex::default(),
            latest: Latest::default(),
            last_seq: AtomicU64::new(u64::MAX),
            counters: Counters::default(),
            widget: self.redraw.clone(),
        });
        self.pictures.borrow_mut().push(shared.clone());
        WidgetPicture { shared, pictures: self.pictures.clone() }
    }
}

pub struct WidgetPicture {
    shared: Arc<Shared>,
    pictures: Pictures,
}

impl WidgetPicture {
    pub fn sink(&self) -> VideoSink {
        VideoSink(self.shared.clone())
    }

    pub fn set_rect(&self, hole: Option<Rect>) {
        *lock(&self.shared.hole) = hole;
        self.shared.widget.queue();
    }

    pub fn stats(&self) -> LayerStats {
        self.shared.counters.read()
    }
}

impl Drop for WidgetPicture {
    fn drop(&mut self) {
        self.pictures.borrow_mut().retain(|picture| !Arc::ptr_eq(picture, &self.shared));
        lock(&self.shared.latest).take();
        self.shared.widget.queue();
    }
}

impl Drop for WidgetLayer {
    fn drop(&mut self) {
        for picture in self.pictures.take() {
            lock(&picture.latest).take();
        }
        // The web view stays in the overlay: moving it once more would only make it flicker.
        if let Some(parent) = self.widget.parent().and_then(|p| p.downcast::<gtk::Container>().ok()) {
            parent.remove(&self.widget);
        }
    }
}

/// An overlay takes the web view's place, with `widget` as its lower half.
fn put_below(web_view: &gtk::Widget, widget: &gtk::Widget) -> Result<(), LayerError> {
    let parent = web_view.parent().and_then(|p| p.downcast::<gtk::Container>().ok());
    let parent = parent.ok_or_else(|| LayerError("the web view is in no container".into()))?;
    let overlay = gtk::Overlay::new();
    parent.remove(web_view);
    overlay.add(widget);
    overlay.add_overlay(web_view);
    match parent.downcast_ref::<gtk::Box>() {
        Some(tao) => tao.pack_start(&overlay, true, true, 0),
        None => parent.add(&overlay),
    }
    overlay.show_all();
    Ok(())
}

// ── cairo ───────────────────────────────────────────────────────────────────

fn drawing_area(pictures: Pictures) -> gtk::DrawingArea {
    let area = gtk::DrawingArea::new();
    area.connect_draw(move |_, context| {
        let black = || {
            context.set_source_rgb(0.0, 0.0, 0.0);
            context.paint()
        };
        let painted = black().and_then(|()| pictures.borrow().iter().try_for_each(|picture| paint(picture, context)));
        if let Err(error) = painted {
            log::warn!("a frame was not drawn: {error}");
        }
        glib::Propagation::Stop
    });
    area
}

fn paint(picture: &Shared, context: &cairo::Context) -> Result<(), cairo::Error> {
    let Some((frame, at)) = picture.seen() else { return Ok(()) };
    let (width, height) = frame.size();
    // SAFETY: cairo only reads, and `surface` ends before `frame` does.
    let surface = unsafe {
        cairo::ImageSurface::create_for_data_unsafe(
            frame.bytes().as_ptr().cast_mut(),
            cairo::Format::Rgb24,
            width as i32,
            height as i32,
            frame.stride() as i32,
        )
    }?;
    context.save()?;
    context.translate(at.x.into(), at.y.into());
    context.scale(f64::from(at.width) / width as f64, f64::from(at.height) / height as f64);
    context.set_source_surface(&surface, 0.0, 0.0)?;
    context.source().set_filter(cairo::Filter::Bilinear);
    // Without this the edge is mixed with what is around the picture: nothing.
    context.source().set_extend(cairo::Extend::Pad);
    context.rectangle(0.0, 0.0, width as f64, height as f64);
    context.fill()?;
    context.restore()?;
    // The context keeps its source, and that the frame's memory.
    context.set_source_rgb(0.0, 0.0, 0.0);
    picture.is_new(frame.as_ref());
    Ok(())
}

// ── OpenGL ──────────────────────────────────────────────────────────────────

struct Gl {
    gl: glow::Context,
    program: glow::Program,
    vertices: glow::VertexArray,
    /// By the picture's id.
    textures: HashMap<u64, (glow::Texture, (usize, usize))>,
}

fn gl_area(pictures: Pictures) -> gtk::GLArea {
    let area = gtk::GLArea::new();
    let state: Rc<RefCell<Option<Gl>>> = Rc::default();
    let made = state.clone();
    area.connect_realize(move |area| {
        area.make_current();
        // SAFETY: the area's context is the current one.
        let new = match area.error() {
            Some(error) => Err(error.to_string()),
            None => unsafe { Gl::new() },
        };
        match new {
            Ok(gl) => *made.borrow_mut() = Some(gl),
            Err(error) => log::error!("no OpenGL for the video: {error}"),
        }
    });
    let ended = state.clone();
    area.connect_unrealize(move |_| drop(ended.borrow_mut().take()));
    area.connect_render(move |area, _| {
        if let Some(gl) = &mut *state.borrow_mut() {
            let scale = area.scale_factor();
            // SAFETY: GTK has made the area's context the current one.
            unsafe { gl.draw(&pictures.borrow(), scale, area.allocated_height() * scale) };
        }
        glib::Propagation::Stop
    });
    area
}

impl Gl {
    /// # Safety
    /// An OpenGL context is current. The same goes for `draw`.
    unsafe fn new() -> Result<Self, String> {
        // GTK itself calls OpenGL through libepoxy, so it is loaded: the same functions for EGL and GLX.
        // SAFETY: epoxy's functions are pointers to OpenGL's, under `epoxy_<name>`.
        unsafe {
            let epoxy = libloading::Library::new("libepoxy.so.0").map_err(|e| e.to_string())?;
            let gl = glow::Context::from_loader_function(|name| {
                let name = format!("epoxy_{name}\0");
                epoxy.get::<*const *const c_void>(name.as_bytes()).map_or(std::ptr::null(), |pointer| **pointer)
            });
            std::mem::forget(epoxy);
            let version = if gl.version().is_embedded { "300 es\nprecision mediump float;" } else { "150" };
            let program = gl.create_program()?;
            for (kind, source) in [(glow::VERTEX_SHADER, VERTEX), (glow::FRAGMENT_SHADER, FRAGMENT)] {
                let shader = gl.create_shader(kind)?;
                gl.shader_source(shader, &format!("#version {version}\n{source}"));
                gl.compile_shader(shader);
                if !gl.get_shader_compile_status(shader) {
                    return Err(gl.get_shader_info_log(shader));
                }
                gl.attach_shader(program, shader);
                gl.delete_shader(shader);
            }
            gl.link_program(program);
            if !gl.get_program_link_status(program) {
                return Err(gl.get_program_info_log(program));
            }
            log::info!("video by {}", gl.get_parameter_string(glow::RENDERER));
            let vertices = gl.create_vertex_array()?;
            Ok(Self { gl, program, vertices, textures: HashMap::new() })
        }
    }

    /// # Safety
    /// See [`Gl::new`].
    unsafe fn draw(&mut self, pictures: &[Arc<Shared>], scale: i32, area_height: i32) {
        let Self { gl, program, vertices, textures } = self;
        // SAFETY: promised by the caller; a frame's bytes are `stride` × height.
        unsafe {
            gl.clear_color(0.0, 0.0, 0.0, 1.0);
            gl.clear(glow::COLOR_BUFFER_BIT);
            textures.retain(|id, (texture, _)| {
                let is_there = pictures.iter().any(|picture| picture.id == *id);
                if !is_there {
                    gl.delete_texture(*texture);
                }
                is_there
            });
            gl.disable(glow::BLEND);
            for picture in pictures {
                let Some((frame, at)) = picture.seen() else { continue };
                let (texture, known) = match textures.get_mut(&picture.id) {
                    Some((texture, size)) => (*texture, size),
                    None => {
                        let Ok(texture) = new_texture(gl) else { continue };
                        (texture, &mut textures.entry(picture.id).or_insert((texture, (0, 0))).1)
                    }
                };
                gl.bind_texture(glow::TEXTURE_2D, Some(texture));
                if picture.is_new(frame.as_ref()) || *known == (0, 0) {
                    let size = frame.size();
                    let (width, height) = (size.0 as i32, size.1 as i32);
                    let pixels = glow::PixelUnpackData::Slice(Some(frame.bytes()));
                    let (target, format, kind) = (glow::TEXTURE_2D, glow::BGRA, glow::UNSIGNED_BYTE);
                    gl.pixel_store_i32(glow::UNPACK_ROW_LENGTH, (frame.stride() / 4) as i32);
                    if *known == size {
                        gl.tex_sub_image_2d(target, 0, 0, 0, width, height, format, kind, pixels);
                    } else {
                        gl.tex_image_2d(target, 0, glow::RGBA8 as i32, width, height, 0, format, kind, pixels);
                        *known = size;
                    }
                    gl.pixel_store_i32(glow::UNPACK_ROW_LENGTH, 0);
                }
                let from_bottom = area_height - (at.y + at.height) * scale;
                gl.viewport(at.x * scale, from_bottom, at.width * scale, at.height * scale);
                gl.use_program(Some(*program));
                gl.bind_vertex_array(Some(*vertices));
                gl.draw_arrays(glow::TRIANGLE_STRIP, 0, 4);
                gl.bind_vertex_array(None);
                gl.use_program(None);
            }
        }
    }
}

/// # Safety
/// See [`Gl::new`].
unsafe fn new_texture(gl: &glow::Context) -> Result<glow::Texture, String> {
    // SAFETY: promised by the caller.
    unsafe {
        let texture = gl.create_texture()?;
        gl.bind_texture(glow::TEXTURE_2D, Some(texture));
        for (name, value) in [
            (glow::TEXTURE_MIN_FILTER, glow::LINEAR),
            (glow::TEXTURE_MAG_FILTER, glow::LINEAR),
            (glow::TEXTURE_WRAP_S, glow::CLAMP_TO_EDGE),
            (glow::TEXTURE_WRAP_T, glow::CLAMP_TO_EDGE),
        ] {
            gl.tex_parameter_i32(glow::TEXTURE_2D, name, value as i32);
        }
        Ok(texture)
    }
}

const VERTEX: &str = "
out vec2 uv;
void main() {
    vec2 p = vec2(gl_VertexID & 1, gl_VertexID >> 1);
    uv = vec2(p.x, 1.0 - p.y);
    gl_Position = vec4(p * 2.0 - 1.0, 0.0, 1.0);
}";

const FRAGMENT: &str = "
in vec2 uv;
out vec4 color;
uniform sampler2D picture;
void main() { color = vec4(texture(picture, uv).rgb, 1.0); }";
