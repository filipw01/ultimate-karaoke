//! A widget below the web view in a `GtkOverlay`, for X11 and as the fallback. GTK repaints it together with the web
//! view for every frame. `gl` uploads each frame once per window, `cairo` scales it on the processor.

use std::cell::{Cell, RefCell};
use std::ffi::c_void;
use std::rc::Rc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

use glow::HasContext;
use gtk::{cairo, glib, prelude::*};

use super::{Counters, Latest, count, lock};
use crate::{Frame, LayerError, LayerStats, Rect, Target, VideoSink};

struct Shared {
    latest: Latest,
    widget: Mutex<Option<glib::SendWeakRef<gtk::Widget>>>,
    /// One redraw waits for the main thread, however many frames came meanwhile.
    queued: AtomicBool,
    counters: Counters,
}

struct Redraw(Arc<Shared>);

impl Redraw {
    fn queue(&self) {
        if self.0.queued.swap(true, Ordering::AcqRel) {
            return;
        }
        let shared = self.0.clone();
        glib::MainContext::default().invoke_with_priority(glib::Priority::HIGH, move || {
            shared.queued.store(false, Ordering::Release);
            let widget = lock(&shared.widget).as_ref().and_then(|widget| widget.upgrade());
            if let Some(widget) = widget {
                widget.queue_draw();
            }
        });
    }
}

impl Target for Redraw {
    fn show(&self, frame: Arc<dyn Frame>) {
        count(&self.0.counters.received);
        *lock(&self.0.latest) = Some(frame);
        self.queue();
    }

    fn clear(&self) {
        *lock(&self.0.latest) = None;
        self.queue();
    }
}

pub struct WidgetLayer {
    shared: Arc<Shared>,
    widget: gtk::Widget,
    hole: Rc<Cell<Option<Rect>>>,
}

impl WidgetLayer {
    pub fn attach(web_view: &gtk::Widget, gl: bool) -> Result<Self, LayerError> {
        let shared = Arc::new(Shared {
            latest: Latest::default(),
            widget: Mutex::default(),
            queued: AtomicBool::new(false),
            counters: Counters::default(),
        });
        let hole = Rc::new(Cell::new(None));
        let draw = Draw { shared: shared.clone(), hole: hole.clone(), last_seq: Cell::new(None) };
        let widget = if gl { gl_area(draw).upcast() } else { drawing_area(draw).upcast() };
        put_below(web_view, &widget)?;
        *lock(&shared.widget) = Some(glib::SendWeakRef::from(widget.downgrade()));
        Ok(Self { shared, widget, hole })
    }

    pub fn sink(&self) -> VideoSink {
        VideoSink(Arc::new(Redraw(self.shared.clone())))
    }

    pub fn set_rect(&self, hole: Option<Rect>) {
        self.hole.set(hole);
    }

    pub fn stats(&self) -> LayerStats {
        self.shared.counters.read()
    }
}

impl Drop for WidgetLayer {
    fn drop(&mut self) {
        lock(&self.shared.widget).take();
        lock(&self.shared.latest).take();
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

struct Draw {
    shared: Arc<Shared>,
    hole: Rc<Cell<Option<Rect>>>,
    last_seq: Cell<Option<u64>>,
}

impl Draw {
    /// The picture and its place, if there is something to see.
    fn picture(&self) -> Option<(Arc<dyn Frame>, Rect)> {
        let hole = self.hole.get().filter(|hole| hole.width > 0 && hole.height > 0)?;
        Some((lock(&self.shared.latest).clone()?, hole))
    }

    /// `true` for a picture that was not drawn before.
    fn is_new(&self, frame: &dyn Frame) -> bool {
        let new = self.last_seq.replace(Some(frame.seq())) != Some(frame.seq());
        if new {
            count(&self.shared.counters.shown);
        }
        new
    }
}

// ── cairo ───────────────────────────────────────────────────────────────────

fn drawing_area(draw: Draw) -> gtk::DrawingArea {
    let area = gtk::DrawingArea::new();
    area.connect_draw(move |_, context| {
        if let Err(error) = paint(&draw, context) {
            log::warn!("a frame was not drawn: {error}");
        }
        glib::Propagation::Stop
    });
    area
}

fn paint(draw: &Draw, context: &cairo::Context) -> Result<(), cairo::Error> {
    context.set_source_rgb(0.0, 0.0, 0.0);
    context.paint()?;
    let Some((frame, hole)) = draw.picture() else { return Ok(()) };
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
    context.translate(hole.x.into(), hole.y.into());
    context.scale(f64::from(hole.width) / width as f64, f64::from(hole.height) / height as f64);
    context.set_source_surface(&surface, 0.0, 0.0)?;
    context.source().set_filter(cairo::Filter::Bilinear);
    // Without this the edge is mixed with what is around the picture: nothing.
    context.source().set_extend(cairo::Extend::Pad);
    context.rectangle(0.0, 0.0, width as f64, height as f64);
    context.fill()?;
    context.restore()?;
    // The context keeps its source, and that the frame's memory.
    context.set_source_rgb(0.0, 0.0, 0.0);
    draw.is_new(frame.as_ref());
    Ok(())
}

// ── OpenGL ──────────────────────────────────────────────────────────────────

struct Gl {
    gl: glow::Context,
    program: glow::Program,
    vertices: glow::VertexArray,
    texture: glow::Texture,
    size: (usize, usize),
}

fn gl_area(draw: Draw) -> gtk::GLArea {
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
            unsafe { gl.draw(&draw, scale, area.allocated_height() * scale) };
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
            log::info!("video by {}", gl.get_parameter_string(glow::RENDERER));
            let vertices = gl.create_vertex_array()?;
            Ok(Self { gl, program, vertices, texture, size: (0, 0) })
        }
    }

    /// # Safety
    /// See [`Gl::new`].
    unsafe fn draw(&mut self, draw: &Draw, scale: i32, area_height: i32) {
        let gl = &self.gl;
        // SAFETY: promised by the caller; the frame's bytes are `stride` × height.
        unsafe {
            gl.clear_color(0.0, 0.0, 0.0, 1.0);
            gl.clear(glow::COLOR_BUFFER_BIT);
            let Some((frame, hole)) = draw.picture() else { return };
            gl.bind_texture(glow::TEXTURE_2D, Some(self.texture));
            if draw.is_new(frame.as_ref()) || self.size == (0, 0) {
                let size = frame.size();
                let (width, height) = (size.0 as i32, size.1 as i32);
                let pixels = glow::PixelUnpackData::Slice(Some(frame.bytes()));
                let (target, format, kind) = (glow::TEXTURE_2D, glow::BGRA, glow::UNSIGNED_BYTE);
                gl.pixel_store_i32(glow::UNPACK_ROW_LENGTH, (frame.stride() / 4) as i32);
                if self.size == size {
                    gl.tex_sub_image_2d(target, 0, 0, 0, width, height, format, kind, pixels);
                } else {
                    gl.tex_image_2d(target, 0, glow::RGBA8 as i32, width, height, 0, format, kind, pixels);
                    self.size = size;
                }
                gl.pixel_store_i32(glow::UNPACK_ROW_LENGTH, 0);
            }
            let from_bottom = area_height - (hole.y + hole.height) * scale;
            gl.viewport(hole.x * scale, from_bottom, hole.width * scale, hole.height * scale);
            gl.disable(glow::BLEND);
            gl.use_program(Some(self.program));
            gl.bind_vertex_array(Some(self.vertices));
            gl.draw_arrays(glow::TRIANGLE_STRIP, 0, 4);
            gl.bind_vertex_array(None);
            gl.use_program(None);
        }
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
