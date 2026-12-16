//! Real mouse clicks through the compositor (KWin's fake input), for the nested test compositor only.
//! usage: kwin-click x,y [x,y …]   (global logical coordinates)
use wayland_client::globals::{registry_queue_init, GlobalListContents};
use wayland_client::protocol::wl_registry;
use wayland_client::{Connection, Dispatch, QueueHandle};
use wayland_protocols_plasma::fake_input::client::org_kde_kwin_fake_input::{self, OrgKdeKwinFakeInput};

struct S;
impl Dispatch<wl_registry::WlRegistry, GlobalListContents> for S {
    fn event(_: &mut S, _: &wl_registry::WlRegistry, _: wl_registry::Event, _: &GlobalListContents, _: &Connection, _: &QueueHandle<S>) {}
}
impl Dispatch<OrgKdeKwinFakeInput, ()> for S {
    fn event(_: &mut S, _: &OrgKdeKwinFakeInput, _: org_kde_kwin_fake_input::Event, _: &(), _: &Connection, _: &QueueHandle<S>) {}
}

fn main() {
    assert_eq!(std::env::var("WAYLAND_DISPLAY").as_deref(), Ok("nested"), "only inside bench/nested.sh");
    let conn = Connection::connect_to_env().unwrap();
    let (globals, mut q) = registry_queue_init::<S>(&conn).unwrap();
    let f: OrgKdeKwinFakeInput = globals.bind(&q.handle(), 1..=4, ()).expect("fake input");
    f.authenticate("s1".into(), "test clicks".into());
    let pause = |q: &mut wayland_client::EventQueue<S>| {
        q.roundtrip(&mut S).unwrap();
        std::thread::sleep(std::time::Duration::from_millis(80));
    };
    for a in std::env::args().skip(1) {
        let (x, y) = a.split_once(',').unwrap();
        f.pointer_motion_absolute(x.parse().unwrap(), y.parse().unwrap());
        pause(&mut q);
        f.button(0x110, 1);
        pause(&mut q);
        f.button(0x110, 0);
        pause(&mut q);
    }
}
