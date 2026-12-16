//! Presses keys and moves the pointer in the nested KWin of tools/nested.sh, through KWin's fake-input protocol:
//! the events then take the same way through the compositor as those of a real keyboard.
//!
//! Steps are arguments, done in order:
//!   wait:MS  click:X,Y  tap:CODE,COUNT,HOLD_MS,GAP_MS  hold:CODE,MS  down:CODE  up:CODE
//!   type:CODE CODE …  wheel:VALUE,COUNT,GAP_MS
//! Codes are those of linux/input-event-codes.h (57 = Space).

use std::{thread::sleep, time::Duration};

use wayland_client::{Connection, Dispatch, QueueHandle, globals::{GlobalListContents, registry_queue_init}, protocol::wl_registry};
use wayland_protocols_plasma::fake_input::client::org_kde_kwin_fake_input::OrgKdeKwinFakeInput as FakeInput;

struct State;
impl Dispatch<wl_registry::WlRegistry, GlobalListContents> for State {
    fn event(_: &mut Self, _: &wl_registry::WlRegistry, _: wl_registry::Event, _: &GlobalListContents, _: &Connection, _: &QueueHandle<Self>) {}
}
impl Dispatch<FakeInput, ()> for State {
    fn event(_: &mut Self, _: &FakeInput, _: <FakeInput as wayland_client::Proxy>::Event, _: &(), _: &Connection, _: &QueueHandle<Self>) {}
}

fn main() {
    // Never on the desktop of whoever uses this computer.
    assert_eq!(std::env::var("WAYLAND_DISPLAY").as_deref(), Ok("wayland-s5"), "only inside tools/nested.sh");

    let connection = Connection::connect_to_env().expect("wayland");
    let (globals, mut queue) = registry_queue_init::<State>(&connection).expect("registry");
    let input: FakeInput = globals.bind(&queue.handle(), 4..=5, ()).expect("KWin's fake input");
    input.authenticate("s5 keyinject".into(), "test".into());
    queue.roundtrip(&mut State).expect("roundtrip");

    let pause = |ms: u64| {
        connection.flush().expect("flush");
        sleep(Duration::from_millis(ms));
    };
    let key = |code: u32, down: bool| input.keyboard_key(code, u32::from(down));
    for step in std::env::args().skip(1) {
        println!("[inject] {step}");
        let (name, rest) = step.split_once(':').expect("name:values");
        let n: Vec<f64> = rest.split([',', ' ']).filter_map(|v| v.parse().ok()).collect();
        match name {
            "wait" => pause(n[0] as u64),
            "click" => {
                input.pointer_motion_absolute(n[0], n[1]);
                pause(60);
                input.button(0x110, 1);
                pause(40);
                input.button(0x110, 0);
                pause(100);
            }
            "tap" => {
                for _ in 0..n[1] as u32 {
                    key(n[0] as u32, true);
                    pause(n[2] as u64);
                    key(n[0] as u32, false);
                    pause(n[3] as u64);
                }
            }
            "hold" => {
                key(n[0] as u32, true);
                pause(n[1] as u64);
                key(n[0] as u32, false);
                pause(100);
            }
            "down" => { key(n[0] as u32, true); pause(40) }
            "up" => { key(n[0] as u32, false); pause(40) }
            "type" => {
                for code in &n {
                    key(*code as u32, true);
                    pause(30);
                    key(*code as u32, false);
                    pause(90);
                }
            }
            "wheel" => {
                for _ in 0..n[1] as u32 {
                    input.axis(0, n[0]);
                    pause(n[2] as u64);
                }
            }
            other => panic!("unknown step {other}"),
        }
    }
    queue.roundtrip(&mut State).expect("roundtrip");
}
