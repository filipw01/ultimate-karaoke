//! GTK: a widget under the WebKit widget in a `GtkOverlay`. `gl`: a GtkGLArea, one texture upload per window and
//! frame. `cairo`: a GtkDrawingArea that scales the frame on the CPU. Both repaint through GTK's frame clock, together
//! with the web view.
use crate::frames::{now_ns, FrameBus};
use crate::stats::WindowStats;
use glow::HasContext;
use gtk::{cairo, glib, prelude::*};
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::atomic::{AtomicBool, Ordering::*};
use std::sync::Arc;

pub type Rect = Rc<Cell<(i32, i32, i32, i32)>>;

/// Puts `under` below the web view, in the same place.
fn stack(webview: &gtk::Widget, under: &gtk::Widget) {
    let parent: gtk::Box = webview.parent().unwrap().downcast().expect("tao's box");
    let overlay = gtk::Overlay::new();
    parent.remove(webview);
    overlay.add(under);
    overlay.add_overlay(webview);
    parent.pack_start(&overlay, true, true, 0);
    parent.show_all();
}

/// Queues one redraw per frame on the main thread (not one per callback, if GTK is behind).
fn redraw_on_frame(bus: &FrameBus, stats: Arc<WindowStats>, w: &gtk::Widget) {
    let w = Arc::new(glib::SendWeakRef::from(w.downgrade()));
    let queued = Arc::new(AtomicBool::new(false));
    bus.subscribe(move |_| {
        stats.sent();
        if !queued.swap(true, AcqRel) {
            let (w, queued) = (w.clone(), queued.clone());
            glib::MainContext::default().invoke_with_priority(glib::Priority::HIGH, move || {
                queued.store(false, Release);
                if let Some(w) = w.upgrade() {
                    w.queue_draw();
                }
            });
        }
    });
}

pub fn cairo(webview: &gtk::Widget, bus: Arc<FrameBus>, stats: Arc<WindowStats>) -> Rect {
    let area = gtk::DrawingArea::new();
    let rect: Rect = Default::default();
    stack(webview, area.upcast_ref());
    redraw_on_frame(&bus, stats.clone(), area.upcast_ref());
    let (r, last) = (rect.clone(), Cell::new(0));
    area.connect_draw(move |_, cr| {
        let Some(f) = bus.latest() else { return glib::Propagation::Proceed };
        let (x, y, w, h) = r.get();
        let s = unsafe { cairo::ImageSurface::create_for_data_unsafe(f.ptr(), cairo::Format::Rgb24, f.w as i32, f.h as i32, f.stride as i32) }.unwrap();
        cr.translate(x as f64, y as f64);
        cr.scale(w as f64 / f.w as f64, h as f64 / f.h as f64);
        let _ = cr.set_source_surface(&s, 0.0, 0.0);
        cr.source().set_filter(cairo::Filter::Bilinear);
        let _ = cr.paint();
        if last.replace(f.seq) != f.seq {
            stats.shown(f.seq, f.published_ns, now_ns());
        }
        glib::Propagation::Proceed
    });
    rect
}

struct Gl {
    gl: glow::Context,
    program: glow::Program,
    vao: glow::VertexArray,
    tex: glow::Texture,
    size: (usize, usize),
}

pub fn gl(webview: &gtk::Widget, bus: Arc<FrameBus>, stats: Arc<WindowStats>) -> Rect {
    let area = gtk::GLArea::new();
    area.set_has_alpha(true);
    area.set_auto_render(true);
    let rect: Rect = Default::default();
    let state: Rc<RefCell<Option<Gl>>> = Default::default();
    {
        let state = state.clone();
        area.connect_realize(move |a| {
            a.make_current();
            match a.error() {
                Some(e) => eprintln!("GLArea: {e}"),
                None => *state.borrow_mut() = Some(unsafe { Gl::new() }),
            }
        });
    }
    let (r, last) = (rect.clone(), Cell::new(0));
    let b = bus.clone();
    let st = stats.clone();
    area.connect_render(move |a, _| {
        let mut g = state.borrow_mut();
        let Some(g) = g.as_mut() else { return glib::Propagation::Stop };
        let k = a.scale_factor();
        let (x, y, w, h) = r.get();
        let full = a.allocated_height() * k;
        let f = b.latest();
        unsafe {
            g.gl.clear_color(0.0, 0.0, 0.0, 0.0);
            g.gl.clear(glow::COLOR_BUFFER_BIT);
            if let Some(f) = f {
                g.gl.bind_texture(glow::TEXTURE_2D, Some(g.tex));
                if last.get() != f.seq {
                    g.gl.pixel_store_i32(glow::UNPACK_ROW_LENGTH, (f.stride / 4) as i32);
                    let px = glow::PixelUnpackData::Slice(Some(f.bytes()));
                    if g.size != (f.w, f.h) {
                        g.gl.tex_image_2d(glow::TEXTURE_2D, 0, glow::RGBA8 as i32, f.w as i32, f.h as i32, 0, glow::BGRA, glow::UNSIGNED_BYTE, px);
                        g.size = (f.w, f.h);
                    } else {
                        g.gl.tex_sub_image_2d(glow::TEXTURE_2D, 0, 0, 0, f.w as i32, f.h as i32, glow::BGRA, glow::UNSIGNED_BYTE, px);
                    }
                    g.gl.pixel_store_i32(glow::UNPACK_ROW_LENGTH, 0);
                }
                g.gl.viewport(x * k, full - (y + h) * k, w * k, h * k);
                g.gl.disable(glow::BLEND);
                g.gl.use_program(Some(g.program));
                g.gl.bind_vertex_array(Some(g.vao));
                g.gl.draw_arrays(glow::TRIANGLE_STRIP, 0, 4);
                g.gl.bind_vertex_array(None);
                g.gl.use_program(None);
                if last.replace(f.seq) != f.seq {
                    st.shown(f.seq, f.published_ns, now_ns());
                }
            }
        }
        glib::Propagation::Stop
    });
    stack(webview, area.upcast_ref());
    redraw_on_frame(&bus, stats, area.upcast_ref());
    rect
}

impl Gl {
    unsafe fn new() -> Self {
        // GTK itself calls OpenGL through libepoxy, which is loaded already: the same functions, for EGL and GLX.
        let epoxy = libloading::Library::new("libepoxy.so.0").expect("libepoxy");
        let gl = glow::Context::from_loader_function(|n| {
            epoxy.get::<*const *const std::ffi::c_void>(format!("epoxy_{n}\0").as_bytes()).map(|p| **p).unwrap_or(std::ptr::null())
        });
        std::mem::forget(epoxy);
        let es = gl.version().is_embedded;
        let head = if es { "#version 300 es\nprecision mediump float;\n" } else { "#version 150\n" };
        let program = gl.create_program().unwrap();
        for (kind, src) in [
            (glow::VERTEX_SHADER, "out vec2 uv; void main() { vec2 p = vec2(gl_VertexID & 1, gl_VertexID >> 1); uv = vec2(p.x, 1.0 - p.y); gl_Position = vec4(p * 2.0 - 1.0, 0.0, 1.0); }"),
            (glow::FRAGMENT_SHADER, "in vec2 uv; out vec4 c; uniform sampler2D t; void main() { c = vec4(texture(t, uv).rgb, 1.0); }"),
        ] {
            let s = gl.create_shader(kind).unwrap();
            gl.shader_source(s, &format!("{head}{src}"));
            gl.compile_shader(s);
            assert!(gl.get_shader_compile_status(s), "{}", gl.get_shader_info_log(s));
            gl.attach_shader(program, s);
        }
        gl.link_program(program);
        assert!(gl.get_program_link_status(program), "{}", gl.get_program_info_log(program));
        let tex = gl.create_texture().unwrap();
        gl.bind_texture(glow::TEXTURE_2D, Some(tex));
        for (k, v) in [(glow::TEXTURE_MIN_FILTER, glow::LINEAR), (glow::TEXTURE_MAG_FILTER, glow::LINEAR), (glow::TEXTURE_WRAP_S, glow::CLAMP_TO_EDGE), (glow::TEXTURE_WRAP_T, glow::CLAMP_TO_EDGE)] {
            gl.tex_parameter_i32(glow::TEXTURE_2D, k, v as i32);
        }
        eprintln!("GLArea: {} / {}", gl.get_parameter_string(glow::RENDERER), gl.get_parameter_string(glow::VERSION));
        let vao = gl.create_vertex_array().unwrap();
        Self { gl, program, vao, tex, size: (0, 0) }
    }
}
