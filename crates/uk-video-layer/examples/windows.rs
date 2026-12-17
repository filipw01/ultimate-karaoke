//! The layer under plain GTK windows with a WebKit view, without Tauri and without a player: a test picture that moves.
//! It makes no sound and closes by itself.
//!
//!     cargo run --release -p uk-video-layer --example windows -- [--layer subsurface|cairo|gl] [--windows 3]
//!         [--seconds 6] [--fps 30] [--fullscreen] [--steps] [--two]
//!
//! What to see: a red, a green and a blue stripe with a white bar that wanders, sharp text of the page over it, and a
//! button that counts clicks. `--steps` resizes the first window, takes the video away and brings it back, hides and
//! shows the window. The last lines say what became of the pictures. With `--fullscreen` each window goes to a monitor
//! of its own. `--two`: a second, square hole in the upper right corner with the same picture, over the first.

#[cfg(not(target_os = "linux"))]
fn main() {
    println!("the layer is not written for this system yet");
}

#[cfg(target_os = "linux")]
fn main() {
    linux::main();
}

#[cfg(target_os = "linux")]
mod linux {
    use std::cell::RefCell;
    use std::os::fd::{AsFd, OwnedFd};
    use std::rc::Rc;
    use std::sync::atomic::{AtomicBool, Ordering};
    use std::sync::{Arc, Mutex};
    use std::time::{Duration, Instant};

    use gtk::{glib, prelude::*};
    use uk_video_layer::{Frame, LayerKind, Rect, SharedMemory, VideoLayer, VideoPicture, VideoSink};
    use webkit2gtk::{WebView, WebViewExt};

    const WIDTH: usize = 1280;
    const HEIGHT: usize = 720;
    const SLOT: usize = WIDTH * HEIGHT * 4;
    const SLOTS: usize = 8;

    /// What `uk-media` does for the app: slots in one shared file, free again when nobody holds the frame.
    struct Pool {
        file: OwnedFd,
        base: usize,
        busy: [AtomicBool; SLOTS],
    }

    struct TestFrame {
        pool: Arc<Pool>,
        slot: usize,
        seq: u64,
    }

    impl Pool {
        fn new() -> Self {
            use rustix::fs::{MemfdFlags, ftruncate, memfd_create};
            use rustix::mm::{MapFlags, ProtFlags, mmap};
            let file = memfd_create("uk-test-frames", MemfdFlags::CLOEXEC).expect("shared memory");
            ftruncate(&file, (SLOT * SLOTS) as u64).expect("shared memory");
            let (access, shared) = (ProtFlags::READ | ProtFlags::WRITE, MapFlags::SHARED);
            // SAFETY: a new mapping of our own file, as large as the file, never unmapped.
            let base = unsafe { mmap(std::ptr::null_mut(), SLOT * SLOTS, access, shared, &file, 0) }.expect("mmap");
            Self { file, base: base as usize, busy: Default::default() }
        }

        fn draw(self: &Arc<Self>, seq: u64) -> Option<TestFrame> {
            let slot = self.busy.iter().position(|busy| !busy.swap(true, Ordering::Acquire))?;
            // SAFETY: the slot was free, so nobody else reads or writes it.
            let pixels = unsafe { std::slice::from_raw_parts_mut((self.base + slot * SLOT) as *mut u32, WIDTH * HEIGHT) };
            let bar = seq as usize * 8 % WIDTH;
            for row in pixels.as_chunks_mut::<WIDTH>().0 {
                for (stripe, color) in row.chunks_mut(WIDTH / 3 + 1).zip([0xe02020, 0x20c040, 0x3050e0]) {
                    stripe.fill(color);
                }
                row[bar..(bar + 16).min(WIDTH)].fill(0xff_ffff);
            }
            Some(TestFrame { pool: self.clone(), slot, seq })
        }

        fn held(&self) -> usize {
            self.busy.iter().filter(|busy| busy.load(Ordering::Acquire)).count()
        }
    }

    impl Drop for TestFrame {
        fn drop(&mut self) {
            self.pool.busy[self.slot].store(false, Ordering::Release);
        }
    }

    impl Frame for TestFrame {
        fn size(&self) -> (usize, usize) {
            (WIDTH, HEIGHT)
        }

        fn stride(&self) -> usize {
            WIDTH * 4
        }

        fn seq(&self) -> u64 {
            self.seq
        }

        fn bytes(&self) -> &[u8] {
            // SAFETY: inside the mapping; nobody writes while the frame exists.
            unsafe { std::slice::from_raw_parts((self.pool.base + self.slot * SLOT) as *const u8, SLOT) }
        }

        fn shared_memory(&self) -> SharedMemory<'_> {
            SharedMemory { file: self.pool.file.as_fd(), len: SLOT * SLOTS, offset: self.slot * SLOT }
        }
    }

    /// The page says in its title where its hole is and how often the button was clicked.
    const PAGE: &str = r##"<!doctype html><meta charset="utf-8"><style>
        html, body { margin: 0; height: 100%; background: transparent; overflow: hidden; font: 15px system-ui; color: #eef }
        #hole { position: absolute; inset: 0; margin: auto; aspect-ratio: 16/9; max-width: 100%; max-height: 100% }
        .main #hole { inset: 48px 24px 24px 220px; box-shadow: 0 0 0 4000px #14171f }
        #second { position: absolute; top: 12px; right: 12px; width: 200px; height: 200px; display: none }
        .two #second { display: block; outline: 2px solid #fff }
        p { position: absolute; left: 12px; top: 2px; background: #000a; border-radius: 8px; padding: 4px 10px }
        button { position: absolute; right: 16px; bottom: 16px; font: 600 16px system-ui; color: #fff; background: #3b6cff;
                 border: 0; border-radius: 10px; padding: 12px 20px }
        </style><body class="CLASS"><div id="hole"></div><div id="second"></div><p>Zażółć gęślą jaźń. 0123456789</p><button>0</button><script>
        let clicks = 0
        const hole = document.querySelector("#hole"), button = document.querySelector("button")
        const tell = () => {
            const r = hole.getBoundingClientRect()
            const edges = [r.left, r.top, r.right, r.bottom].map(Math.round)
            document.title = [edges[0], edges[1], edges[2] - edges[0], edges[3] - edges[1], clicks].join(" ")
        }
        button.onclick = () => { button.textContent = ++clicks; tell() }
        new ResizeObserver(tell).observe(hole); addEventListener("resize", tell); tell()
        </script>"##;

    struct Shown {
        window: gtk::ApplicationWindow,
        /// What the page said last.
        hole: RefCell<Option<Rect>>,
        clicks: RefCell<String>,
        layer: RefCell<Option<VideoLayer>>,
        pictures: RefCell<Vec<VideoPicture>>,
    }

    fn open(app: &gtk::Application, index: usize, fullscreen: bool, two: bool, setting: Option<LayerKind>) -> Rc<Shown> {
        let window = gtk::ApplicationWindow::new(app);
        window.set_title(&format!("uk-video-layer {index}"));
        window.set_default_size(if index == 0 { 1100 } else { 800 }, if index == 0 { 700 } else { 450 });
        // As Tauri makes a transparent window.
        window.set_visual(gtk::prelude::WidgetExt::screen(&window).and_then(|screen| screen.rgba_visual()).as_ref());
        window.set_app_paintable(true);
        let view = WebView::new();
        view.set_background_color(&gtk::gdk::RGBA::new(0.0, 0.0, 0.0, 0.0));
        let content = gtk::Box::new(gtk::Orientation::Vertical, 0);
        content.pack_start(&view, true, true, 0);
        window.add(&content);

        let shown = Rc::new(Shown {
            window,
            hole: RefCell::default(),
            clicks: RefCell::default(),
            layer: RefCell::default(),
            pictures: RefCell::default(),
        });
        let layer = VideoLayer::attach(&shown.window, view.upcast_ref(), setting);
        match layer {
            Ok(layer) => {
                shown.pictures.replace((0..if two { 2 } else { 1 }).map(|_| layer.picture()).collect());
                shown.layer.replace(Some(layer));
            }
            Err(error) => println!("window {index}: {error}"),
        }
        let told = shown.clone();
        view.connect_title_notify(move |view| {
            let title = view.title().unwrap_or_default();
            let Some((hole, clicks)) = title.rsplit_once(' ') else { return };
            let numbers: Vec<i32> = hole.split(' ').filter_map(|n| n.parse().ok()).collect();
            let [x, y, width, height] = numbers[..] else { return };
            told.clicks.replace(clicks.into());
            let hole = Some(Rect { x, y, width, height });
            if told.hole.replace(hole) != hole {
                told.set_rect(hole);
            }
        });
        let class = [if index == 0 && !fullscreen { "main" } else { "" }, if two { "two" } else { "" }].join(" ");
        view.load_html(&PAGE.replace("CLASS", &class), None);
        if fullscreen && let Some(screen) = gtk::gdk::Screen::default() {
            // X11 takes the monitor the window is on.
            if let Some(monitor) = shown.window.display().monitor(index as i32) {
                shown.window.move_(monitor.geometry().x(), monitor.geometry().y());
            }
            shown.window.fullscreen_on_monitor(&screen, index as i32);
        }
        shown.window.show_all();
        shown
    }

    impl Shown {
        fn set_rect(&self, hole: Option<Rect>) {
            let pictures = self.pictures.borrow();
            if let Some(first) = pictures.first() {
                first.set_rect(hole);
            }
            if let Some(second) = pictures.get(1) {
                let x = self.window.child().map_or(0, |view| view.allocated_width()) - 212;
                second.set_rect(hole.map(|_| Rect { x, y: 12, width: 200, height: 200 }));
            }
        }
    }

    fn later(seconds: f64, f: impl FnOnce() + 'static) {
        glib::timeout_add_local_once(Duration::from_secs_f64(seconds), f);
    }

    pub fn main() {
        let args: Vec<String> = std::env::args().skip(1).collect();
        let has = |name: &str| args.iter().any(|arg| arg == name);
        let value = |name: &str| args.iter().position(|arg| arg == name).and_then(|at| args.get(at + 1)).cloned();
        let number = |name: &str, other: f64| value(name).and_then(|v| v.parse().ok()).unwrap_or(other);
        let setting = value("--layer").and_then(|name| name.parse().ok());
        let (count, seconds, fps) =
            (number("--windows", 1.0) as usize, number("--seconds", 6.0).min(60.0), number("--fps", 30.0));
        let (fullscreen, steps, two) = (has("--fullscreen"), has("--steps"), has("--two"));

        let app = gtk::Application::new(None, gtk::gio::ApplicationFlags::NON_UNIQUE);
        app.connect_activate(move |app| {
            let windows: Vec<_> = (0..count).map(|index| open(app, index, fullscreen, two, setting)).collect();
            let sinks: Vec<VideoSink> = windows
                .iter()
                .flat_map(|window| window.pictures.borrow().iter().map(VideoPicture::sink).collect::<Vec<_>>())
                .collect();
            let pool = Arc::new(Pool::new());
            let running = Arc::new(AtomicBool::new(true));
            let without_slot = Arc::new(Mutex::new(0));
            let player = {
                let (pool, running, without_slot) = (pool.clone(), running.clone(), without_slot.clone());
                std::thread::spawn(move || {
                    let start = Instant::now();
                    for seq in 0.. {
                        let due = Duration::from_secs_f64(seq as f64 / fps);
                        std::thread::sleep(due.saturating_sub(start.elapsed()));
                        if !running.load(Ordering::Relaxed) {
                            break;
                        }
                        match pool.draw(seq) {
                            Some(frame) => {
                                let frame: Arc<dyn Frame> = Arc::new(frame);
                                sinks.iter().for_each(|sink| sink.show(frame.clone()));
                            }
                            None => *without_slot.lock().unwrap() += 1,
                        }
                    }
                    // A sink may outlive its window.
                    sinks
                })
            };
            if steps {
                let step = |at: f64, name: &'static str, f: fn(&Shown)| {
                    let window = windows[0].clone();
                    later(at, move || {
                        println!("step {name}");
                        f(&window);
                    });
                };
                step(2.0, "smaller", |w| w.window.resize(700, 480));
                step(3.0, "larger", |w| w.window.resize(1300, 800));
                step(4.0, "no video", |w| w.set_rect(None));
                step(5.0, "video", |w| w.set_rect(*w.hole.borrow()));
                step(6.0, "hidden", |w| w.window.hide());
                step(7.0, "shown", |w| w.window.show());
                step(8.0, "detached", |w| drop(w.layer.take()));
            }
            let app = app.clone();
            later(seconds, move || {
                running.store(false, Ordering::Relaxed);
                for (index, window) in windows.iter().enumerate() {
                    let clicks = window.clicks.borrow();
                    match window.layer.take() {
                        Some(layer) => {
                            let stats: Vec<_> = window.pictures.take().iter().map(VideoPicture::stats).collect();
                            println!("window {index}: {} {stats:?}, {clicks} clicks", layer.kind());
                        }
                        None => println!("window {index}: no layer any more, {clicks} clicks"),
                    }
                }
                let sinks = player.join().expect("the player thread");
                if let Some(frame) = pool.draw(0) {
                    let frame: Arc<dyn Frame> = Arc::new(frame);
                    sinks.iter().for_each(|sink| sink.show(frame.clone()));
                    sinks.iter().for_each(VideoSink::clear);
                }
                println!("no free slot {} times, still held at the end: {}", without_slot.lock().unwrap(), pool.held());
                app.quit();
            });
        });
        app.run_with_args::<&str>(&[]);
    }
}
