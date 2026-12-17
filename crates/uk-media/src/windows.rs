//! What Windows knows of its speakers. The declarations are by hand, from `mmdeviceapi.h`, `combaseapi.h` and `winreg.h`.

use std::ffi::c_void;
use std::ptr::{null, null_mut};

type HResult = i32;

#[repr(C)]
struct Guid(u32, u16, u16, [u8; 8]);

/// `BCDE0395-E52F-467C-8E3D-C4579291692E`
const DEVICE_ENUMERATOR: Guid = Guid(0xBCDE_0395, 0xE52F, 0x467C, [0x8E, 0x3D, 0xC4, 0x57, 0x92, 0x91, 0x69, 0x2E]);
/// `A95664D2-9614-4F35-A746-DE8DB63617E6`
const I_DEVICE_ENUMERATOR: Guid = Guid(0xA956_64D2, 0x9614, 0x4F35, [0xA7, 0x46, 0xDE, 0x8D, 0xB6, 0x36, 0x17, 0xE6]);

const COINIT_MULTITHREADED: u32 = 0;
const CLSCTX_ALL: u32 = 0x17;
/// `EDataFlow.eRender`
const RENDER: i32 = 0;
/// `ERole.eMultimedia`: music and video, what Windows' sound settings switch.
const MULTIMEDIA: i32 = 1;

#[link(name = "ole32")]
unsafe extern "system" {
    fn CoInitializeEx(reserved: *const c_void, flags: u32) -> HResult;
    fn CoUninitialize();
    fn CoCreateInstance(
        class: *const Guid,
        outer: *const c_void,
        context: u32,
        interface: *const Guid,
        object: *mut *mut c_void,
    ) -> HResult;
    fn CoTaskMemFree(memory: *mut c_void);
}

/// The methods up to the one used, in their order.
#[repr(C)]
struct EnumeratorMethods {
    query_interface: *const c_void,
    add_ref: *const c_void,
    release: unsafe extern "system" fn(*mut c_void) -> u32,
    enum_audio_endpoints: *const c_void,
    get_default_audio_endpoint: unsafe extern "system" fn(*mut c_void, i32, i32, *mut *mut c_void) -> HResult,
}

#[repr(C)]
struct DeviceMethods {
    query_interface: *const c_void,
    add_ref: *const c_void,
    release: unsafe extern "system" fn(*mut c_void) -> u32,
    activate: *const c_void,
    open_property_store: *const c_void,
    get_id: unsafe extern "system" fn(*mut c_void, *mut *mut u16) -> HResult,
}

/// mpv's id of the speakers Windows plays on now.
pub fn default_output() -> Option<String> {
    // SAFETY: the calls and their order are those of the COM documentation; every object is released once.
    unsafe {
        // Fails on a thread that has COM in its other mode already; it works there too and is not ours to end.
        let initialized = CoInitializeEx(null(), COINIT_MULTITHREADED) >= 0;
        let id = default_endpoint();
        if initialized {
            CoUninitialize();
        }
        // "{0.0.0.00000000}.{3ed2a6a1-…}" → "wasapi/{3ed2a6a1-…}"
        let id = id?;
        id.rfind('.').map(|dot| format!("wasapi/{}", &id[dot + 1..]))
    }
}

/// # Safety
/// COM is initialized on this thread.
unsafe fn default_endpoint() -> Option<String> {
    unsafe {
        let mut enumerator = null_mut();
        if CoCreateInstance(&DEVICE_ENUMERATOR, null(), CLSCTX_ALL, &I_DEVICE_ENUMERATOR, &mut enumerator) < 0 {
            return None;
        }
        let methods = &**enumerator.cast::<*const EnumeratorMethods>();
        let mut device = null_mut();
        let found = (methods.get_default_audio_endpoint)(enumerator, RENDER, MULTIMEDIA, &mut device);
        (methods.release)(enumerator);
        // A computer without speakers has none.
        if found < 0 || device.is_null() {
            return None;
        }
        let methods = &**device.cast::<*const DeviceMethods>();
        let mut text: *mut u16 = null_mut();
        let named = (methods.get_id)(device, &mut text);
        (methods.release)(device);
        if named < 0 || text.is_null() {
            return None;
        }
        let length = (0..).take_while(|i| *text.add(*i) != 0).count();
        let id = String::from_utf16_lossy(std::slice::from_raw_parts(text, length));
        CoTaskMemFree(text.cast());
        Some(id)
    }
}

const HKEY_LOCAL_MACHINE: *const c_void = 0x8000_0002_u32 as i32 as isize as *const c_void;
const RRF_RT_REG_SZ: u32 = 0x2;
const RRF_RT_REG_DWORD: u32 = 0x10;

#[link(name = "advapi32")]
unsafe extern "system" {
    fn RegGetValueW(
        key: *const c_void,
        sub_key: *const u16,
        value: *const u16,
        flags: u32,
        kind: *mut u32,
        data: *mut c_void,
        size: *mut u32,
    ) -> i32;
}

/// The bus that found a speaker and its form factor, as Windows keeps them with its audio devices.
pub fn endpoint_of(mpv_id: &str) -> (Option<String>, Option<u32>) {
    /// `PKEY_Device_EnumeratorName`
    const ENUMERATOR: &str = "{a45c254e-df1c-4efd-8020-67d146a850e0},24";
    /// `PKEY_AudioEndpoint_FormFactor`
    const FORM_FACTOR: &str = "{1da5d803-d492-4edd-8c23-e0c0ffee7f0e},0";
    let Some(guid) = mpv_id.strip_prefix("wasapi/") else { return (None, None) };
    let key = format!(r"SOFTWARE\Microsoft\Windows\CurrentVersion\MMDevices\Audio\Render\{guid}\Properties");
    let mut text = [0u16; 128];
    let enumerator = read(&key, ENUMERATOR, RRF_RT_REG_SZ, &mut text).map(|bytes| {
        let text = &text[..(bytes / 2).min(text.len())];
        String::from_utf16_lossy(text).trim_end_matches('\0').to_owned()
    });
    let mut number = [0u32; 1];
    let form_factor = read(&key, FORM_FACTOR, RRF_RT_REG_DWORD, &mut number).map(|_| number[0]);
    (enumerator, form_factor)
}

/// Returns how many bytes it has read.
fn read<T>(key: &str, value: &str, flags: u32, into: &mut [T]) -> Option<usize> {
    let wide = |s: &str| s.encode_utf16().chain([0]).collect::<Vec<u16>>();
    let (key, value) = (wide(key), wide(value));
    let mut size = u32::try_from(size_of_val(into)).ok()?;
    // SAFETY: both names end with a zero and `size` is the size of `into`.
    let result = unsafe {
        RegGetValueW(HKEY_LOCAL_MACHINE, key.as_ptr(), value.as_ptr(), flags, null_mut(), into.as_mut_ptr().cast(), &mut size)
    };
    (result == 0).then_some(size as usize)
}
