//! libmpv low-level FFI bindings.
//!
//! Mirrors the libmpv C API surface RustyDookie needs:
//! context creation, option setting, initialization, command dispatch,
//! property observation, and render-context video output.
//!
//! Link against `libmpv-2.dll` (shipped beside the exe) via `mpv.lib`.

pub mod player;

use libc::{c_char, c_int, c_double, c_uint, c_void, size_t};
use std::ffi::{CStr, CString};
use std::os::raw::c_ulong;

pub mod player;

// ---------------------------------------------------------------------------
// Opaque types
// ---------------------------------------------------------------------------

#[repr(C)]
pub struct mpv_handle {}

#[repr(C)]
pub struct mpv_render_context {}

#[repr(C)]
pub struct mpv_render_param {}

#[repr(C)]
pub struct mpv_event {}

#[repr(C)]
pub struct mpv_node {}

#[repr(C)]
pub struct mpv_format {}

#[repr(C)]
pub struct mpv_node_array {}

#[repr(C)]
pub struct mpv_node_list {}

#[repr(C)]
pub struct mpv_node_map {}

// ---------------------------------------------------------------------------
// Enums (C-compatible repr)
// ---------------------------------------------------------------------------

#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum mpv_event_id {
    MPV_EVENT_NONE = 0,
    MPV_EVENT_SHUTDOWN = 1,
    MPV_EVENT_LOG_MESSAGE = 2,
    MPV_EVENT_GET_PROPERTY_REPLY = 100,
    MPV_EVENT_SET_PROPERTY_REPLY = 101,
    MPV_EVENT_COMMAND_REPLY = 102,
    MPV_EVENT_START_FILE = 103,
    MPV_EVENT_END_FILE = 104,
    MPV_EVENT_FILE_LOADED = 105,
    MPV_EVENT_TICK = 106,
    MPV_EVENT_SCRIPT_OP_DISPATCH = 107,
    MPV_EVENT_PROPERTY_CHANGE = 108,
    MPV_EVENT_CHAPTER_CHANGE = 109,
    MPV_EVENT_TRACKS_CHANGED = 110,
    MPV_EVENT_SEEK = 111,
    MPV_EVENT_PLAYBACK_RESTART = 112,
    MPV_EVENT_QUEUE_OVERFLOW = 113,
    MPV_EVENT_HOOK = 114,
    MPV_EVENT_CLIENT_MESSAGE = 115,
    MPV_EVENT_AUDIO_RECONFIG = 116,
    MPV_EVENT_VIDEO_RECONFIG = 117,
    MPV_EVENT_DISCONNECT = 118,
}

#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum mpv_format {
    MPV_FORMAT_NONE = 0,
    MPV_FORMAT_STRING = 1,
    MPV_FORMAT_INT64 = 2,
    MPV_FORMAT_INT = 3,
    MPV_FORMAT_FLAG = 4,
    MPV_FORMAT_DOUBLE = 5,
    MPV_FORMAT_NODE = 6,
    MPV_FORMAT_NODE_MAP = 7,
    MPV_FORMAT_NODE_ARRAY = 8,
    MPV_FORMAT_BYTE_ARRAY = 9,
}

#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum mpv_render_api_type {
    MPV_RENDER_API_OPENGL = 0,
    MPV_RENDER_API_OPENGL_ES = 1,
    MPV_RENDER_API_VULKAN = 2,
    MPV_RENDER_API_D3D11 = 3,
}

// ---------------------------------------------------------------------------
// mpv_event struct layout
// ---------------------------------------------------------------------------

#[repr(C)]
pub struct mpv_event {
    pub event_id: mpv_event_id,
    pub error: c_int,
    pub reply_userdata: c_uint,
    pub n_args: size_t,
    pub args: *mut *const c_char,
    pub data: *mut c_void,
}

// ---------------------------------------------------------------------------
// mpv_render_param
// ---------------------------------------------------------------------------

#[repr(C)]
pub struct mpv_render_param {
    pub _type: c_int,
    pub data: *mut c_void,
}

// ---------------------------------------------------------------------------
// Function type aliases
// ---------------------------------------------------------------------------

type mpv_create_t = unsafe extern "C" fn() -> *mut mpv_handle;
type mpv_destroy_t = unsafe extern "C" fn(*mut mpv_handle);
type mpv_terminate_destroy_t = unsafe extern "C" fn(*mut mpv_handle);
type mpv_set_option_string_t =
    unsafe extern "C" fn(*mut mpv_handle, *const c_char, *const c_char) -> c_int;
type mpv_option_string_t =
    unsafe extern "C" fn(*mut mpv_handle, *const c_char) -> *mut c_char;
type mpv_initialize_t = unsafe extern "C" fn(*mut mpv_handle) -> c_int;
type mpv_command_string_t =
    unsafe extern "C" fn(*mut mpv_handle, *const c_char) -> c_int;
type mpv_command_t =
    unsafe extern "C" fn(*mut mpv_handle, *mut *mut c_char) -> c_int;
type mpv_command_async_t =
    unsafe extern "C" fn(*mut mpv_handle, c_uint, *mut *mut c_char) -> c_int;
type mpv_command_node_async_t =
    unsafe extern "C" fn(*mut mpv_handle, c_uint, *mut mpv_node) -> c_int;
type mpv_wakeup_t = unsafe extern "C" fn(*mut mpv_handle);
type mpv_event_wait_t =
    unsafe extern "C" fn(*mut mpv_handle, c_double) -> *const mpv_event;
type mpv_get_property_string_t =
    unsafe extern "C" fn(*mut mpv_handle, *const c_char) -> *mut c_char;
type mpv_get_property_t =
    unsafe extern "C" fn(*mut mpv_handle, *const c_char, mpv_format, *mut c_void) -> c_int;
type mpv_set_property_string_t =
    unsafe extern "C" fn(*mut mpv_handle, *const c_char, *const c_char) -> c_int;
type mpv_set_property_t =
    unsafe extern "C" fn(*mut mpv_handle, *const c_char, mpv_format, *const c_void) -> c_int;
type mpv_observe_property_t =
    unsafe extern "C" fn(*mut mpv_handle, c_uint, *const c_char, mpv_format) -> c_int;
type mpv_unobserve_property_t =
    unsafe extern "C" fn(*mut mpv_handle, c_uint) -> c_int;
type mpv_request_log_messages_t =
    unsafe extern "C" fn(*mut mpv_handle, *const c_char) -> c_int;
type mpv_request_log_message_t =
    unsafe extern "C" fn(*mut mpv_handle) -> *mut c_char;
type mpv_free_t = unsafe extern "C" fn(*mut c_void);

// Render context
type mpv_render_get_api_type_t = unsafe extern "C" fn(*mut mpv_handle) -> *const c_char;
type mpv_render_context_create_t =
    unsafe extern "C" fn(*mut *mut mpv_render_context, *mut mpv_handle, *const c_void) -> c_int;
type mpv_render_context_render_t =
    unsafe extern "C" fn(*mut mpv_render_context, *const mpv_render_param, c_int);
type mpv_render_context_resize_t =
    unsafe extern "C" fn(*mut mpv_render_context, c_int, c_int);
type mpv_render_context_set_update_callback_t =
    unsafe extern "C" fn(*mut mpv_render_context, unsafe extern "C" fn(*mut c_void), *mut c_void);
type mpv_render_context_uninit_t =
    unsafe extern "C" fn(*mut mpv_render_context);
type mpv_render_context_report_swap_t =
    unsafe extern "C" fn(*mut mpv_render_context);

// ---------------------------------------------------------------------------
// Dynamic library loader
// ---------------------------------------------------------------------------

struct LibMpv {
    lib: libloading::Library,
    create: mpv_create_t,
    destroy: mpv_destroy_t,
    terminate_destroy: mpv_terminate_destroy_t,
    set_option_string: mpv_set_option_string_t,
    option_string: mpv_option_string_t,
    initialize: mpv_initialize_t,
    command_string: mpv_command_string_t,
    command: mpv_command_t,
    command_async: mpv_command_async_t,
    command_node_async: mpv_command_node_async_t,
    wakeup: mpv_wakeup_t,
    event_wait: mpv_event_wait_t,
    get_property_string: mpv_get_property_string_t,
    get_property: mpv_get_property_t,
    set_property_string: mpv_set_property_string_t,
    set_property: mpv_set_property_t,
    observe_property: mpv_observe_property_t,
    unobserve_property: mpv_unobserve_property_t,
    request_log_messages: mpv_request_log_messages_t,
    request_log_message: mpv_request_log_message_t,
    free: mpv_free_t,
    render_get_api_type: mpv_render_get_api_type_t,
    render_context_create: mpv_render_context_create_t,
    render_context_render: mpv_render_context_render_t,
    render_context_resize: mpv_render_context_resize_t,
    render_context_set_update_callback: mpv_render_context_set_update_callback_t,
    render_context_uninit: mpv_render_context_uninit_t,
    render_context_report_swap: mpv_render_context_report_swap_t,
}

impl LibMpv {
    /// Load `libmpv-2.dll` from the executable directory first (portable layout),
    /// then fall back to the system path.
    unsafe fn load() -> Result<Self, String> {
        let exe_dir = std::env::current_exe()
            .ok()
            .and_then(|p| p.parent().map(|p| p.to_path_buf()));
        let candidates: Vec<std::path::PathBuf> = exe_dir
            .iter()
            .flat_map(|d| vec![d.join("libmpv-2.dll"), d.join("libmpv.dll")])
            .collect();
        candidates.push(std::path::PathBuf::from("libmpv-2.dll"));

        let mut last_err: Option<String> = None;
        for path in &candidates {
            match libloading::Library::new(path) {
                Ok(lib) => {
                    let sym = |name: &str| -> Result<_, String> {
                        unsafe { lib.get::<*mut c_void>(name.as_bytes()) }
                            .map(|p| std::mem::transmute::<*mut c_void, _>(p))
                            .map_err(|e| format!("{}: {}", name, e))
                    };

                    return Ok(Self {
                        lib,
                        create: sym("mpv_create")?,
                        destroy: sym("mpv_destroy")?,
                        terminate_destroy: sym("mpv_terminate_destroy")?,
                        set_option_string: sym("mpv_set_option_string")?,
                        option_string: sym("mpv_option_string")?,
                        initialize: sym("mpv_initialize")?,
                        command_string: sym("mpv_command_string")?,
                        command: sym("mpv_command")?,
                        command_async: sym("mpv_command_async")?,
                        command_node_async: sym("mpv_command_node_async")?,
                        wakeup: sym("mpv_wakeup")?,
                        event_wait: sym("mpv_event_wait")?,
                        get_property_string: sym("mpv_get_property_string")?,
                        get_property: sym("mpv_get_property")?,
                        set_property_string: sym("mpv_set_option_string")?,
                        set_property: sym("mpv_set_property")?,
                        observe_property: sym("mpv_observe_property")?,
                        unobserve_property: sym("mpv_unobserve_property")?,
                        request_log_messages: sym("mpv_request_log_messages")?,
                        request_log_message: sym("mpv_request_log_message")?,
                        free: sym("mpv_free")?,
                        render_get_api_type: sym("mpv_render_get_api_type")?,
                        render_context_create: sym("mpv_render_context_create")?,
                        render_context_render: sym("mpv_render_context_render")?,
                        render_context_resize: sym("mpv_render_context_resize")?,
                        render_context_set_update_callback: sym(
                            "mpv_render_context_set_update_callback",
                        )?,
                        render_context_uninit: sym("mpv_render_context_uninit")?,
                        render_context_report_swap: sym("mpv_render_context_report_swap")?,
                    });
                }
                Err(e) => last_err = Some(format!("{:?}: {}", path, e)),
            }
        }
        Err(format!(
            "could not load libmpv-2.dll (tried {:?}). last error: {:?}",
            candidates, last_err
        ))
    }
}

unsafe impl Send for LibMpv {}
unsafe impl Sync for LibMpv {}

static LIBMPV: std::sync::OnceLock<LibMpv> = std::sync::OnceLock::new();

fn lib() -> Result<&'static LibMpv, String> {
    LIBMPV.get_or_try_init(|| unsafe { LibMpv::load() })
}

// ---------------------------------------------------------------------------
// Safe wrappers
// ---------------------------------------------------------------------------

fn cstr(s: &str) -> CString {
    CString::new(s).expect("string contained interior nul")
}

pub fn mpv_create() -> Result<*mut mpv_handle, String> {
    let lib = lib()?;
    Ok(unsafe { (lib.create)() })
}

pub fn mpv_destroy(handle: *mut mpv_handle) {
    if let Ok(lib) = lib() {
        unsafe { (lib.destroy)(handle) };
    }
}

pub fn mpv_terminate_destroy(handle: *mut mpv_handle) {
    if let Ok(lib) = lib() {
        unsafe { (lib.terminate_destroy)(handle) };
    }
}

pub fn mpv_set_option_string(handle: *mut mpv_handle, name: &str, value: &str) -> c_int {
    let lib = lib().unwrap();
    let name = cstr(name);
    let value = cstr(value);
    unsafe { (lib.set_option_string)(handle, name.as_ptr(), value.as_ptr()) }
}

pub fn mpv_option_string(handle: *mut mpv_handle, name: &str) -> Option<String> {
    let lib = lib().unwrap();
    let name = cstr(name);
    let ptr = unsafe { (lib.option_string)(handle, name.as_ptr()) };
    if ptr.is_null() {
        None
    } else {
        let s = unsafe { CStr::from_ptr(ptr).to_string_lossy().into_owned() };
        unsafe { (lib.free)(ptr as *mut c_void) };
        Some(s)
    }
}

pub fn mpv_initialize(handle: *mut mpv_handle) -> c_int {
    let lib = lib().unwrap();
    unsafe { (lib.initialize)(handle) }
}

pub fn mpv_command_string(handle: *mut mpv_handle, cmd: &str) -> c_int {
    let lib = lib().unwrap();
    let cmd = cstr(cmd);
    unsafe { (lib.command_string)(handle, cmd.as_ptr()) }
}

pub fn mpv_command(handle: *mut mpv_handle, args: &[*const c_char]) -> c_int {
    let lib = lib().unwrap();
    unsafe { (lib.command)(handle, args.as_ptr() as *mut *mut c_char) }
}

pub fn mpv_command_async(
    handle: *mut mpv_handle,
    reply_userdata: c_uint,
    args: &[*const c_char],
) -> c_int {
    let lib = lib().unwrap();
    unsafe { (lib.command_async)(handle, reply_userdata, args.as_ptr() as *mut *mut c_char) }
}

pub fn mpv_wakeup(handle: *mut mpv_handle) {
    if let Ok(lib) = lib() {
        unsafe { (lib.wakeup)(handle) };
    }
}

pub fn mpv_event_wait(handle: *mut mpv_handle, timeout: c_double) -> Option<&'static mpv_event> {
    let lib = lib().unwrap();
    let ptr = unsafe { (lib.event_wait)(handle, timeout) };
    if ptr.is_null() {
        None
    } else {
        Some(unsafe { &*(ptr as *const mpv_event) })
    }
}

pub fn mpv_get_property_string(handle: *mut mpv_handle, name: &str) -> Option<String> {
    let lib = lib().unwrap();
    let name = cstr(name);
    let ptr = unsafe { (lib.get_property_string)(handle, name.as_ptr()) };
    if ptr.is_null() {
        None
    } else {
        let s = unsafe { CStr::from_ptr(ptr).to_string_lossy().into_owned() };
        unsafe { (lib.free)(ptr as *mut c_void) };
        Some(s)
    }
}

pub fn mpv_get_property<T>(
    handle: *mut mpv_handle,
    name: &str,
    fmt: mpv_format,
) -> Result<T, c_int>
where
    T: Copy,
{
    let lib = lib().unwrap();
    let name = cstr(name);
    let mut out: T = unsafe { std::mem::zeroed() };
    let err = unsafe {
        (lib.get_property)(
            handle,
            name.as_ptr(),
            fmt,
            &mut out as *mut T as *mut c_void,
        )
    };
    if err < 0 {
        Err(err)
    } else {
        Ok(out)
    }
}

pub fn mpv_set_property_string(handle: *mut mpv_handle, name: &str, value: &str) -> c_int {
    let lib = lib().unwrap();
    let name = cstr(name);
    let value = cstr(value);
    unsafe { (lib.set_property_string)(handle, name.as_ptr(), value.as_ptr()) }
}

pub fn mpv_set_property<T: Copy>(
    handle: *mut mpv_handle,
    name: &str,
    fmt: mpv_format,
    value: T,
) -> c_int {
    let lib = lib().unwrap();
    let name = cstr(name);
    unsafe { (lib.set_property)(handle, name.as_ptr(), fmt, &value as *const T as *const c_void) }
}

pub fn mpv_observe_property(
    handle: *mut mpv_handle,
    id: c_uint,
    name: &str,
    fmt: mpv_format,
) -> c_int {
    let lib = lib().unwrap();
    let name = cstr(name);
    unsafe { (lib.observe_property)(handle, id, name.as_ptr(), fmt) }
}

pub fn mpv_unobserve_property(handle: *mut mpv_handle, id: c_uint) -> c_int {
    if let Ok(lib) = lib() {
        unsafe { (lib.unobserve_property)(handle, id) }
    } else {
        -1
    }
}

pub fn mpv_request_log_messages(handle: *mut mpv_handle, level: &str) -> c_int {
    let lib = lib().unwrap();
    let level = cstr(level);
    unsafe { (lib.request_log_messages)(handle, level.as_ptr()) }
}

pub fn mpv_free(ptr: *mut c_void) {
    if let Ok(lib) = lib() {
        unsafe { (lib.free)(ptr) };
    }
}

// ---------------------------------------------------------------------------
// Render context
// ---------------------------------------------------------------------------

pub fn mpv_render_get_api_type(handle: *mut mpv_handle) -> Option<String> {
    let lib = lib().unwrap();
    let ptr = unsafe { (lib.render_get_api_type)(handle) };
    if ptr.is_null() {
        None
    } else {
        Some(unsafe { CStr::from_ptr(ptr).to_string_lossy().into_owned() })
    }
}

pub struct RenderContext {
    ptr: *mut mpv_render_context,
}

impl RenderContext {
    pub fn create(handle: *mut mpv_handle, params: &[mpv_render_param]) -> Result<Self, c_int> {
        let lib = lib().unwrap();
        let mut out: *mut mpv_render_context = std::ptr::null_mut();
        let err = unsafe {
            (lib.render_context_create)(
                &mut out,
                handle,
                params.as_ptr() as *const mpv_render_param,
            )
        };
        if err < 0 {
            return Err(err);
        }
        Ok(Self { ptr: out })
    }

    pub fn render(&self, params: &[mpv_render_param]) {
        let lib = lib().unwrap();
        unsafe {
            (lib.render_context_render)(
                self.ptr,
                params.as_ptr() as *const mpv_render_param,
                params.len() as c_int,
            )
        };
    }

    pub fn resize(&self, width: c_int, height: c_int) {
        let lib = lib().unwrap();
        unsafe { (lib.render_context_resize)(self.ptr, width, height) };
    }

    pub fn set_update_callback(
        &self,
        cb: unsafe extern "C" fn(*mut c_void),
        user_data: *mut c_void,
    ) {
        let lib = lib().unwrap();
        unsafe { (lib.render_context_set_update_callback)(self.ptr, cb, user_data) };
    }

    pub fn report_swap(&self) {
        let lib = lib().unwrap();
        unsafe { (lib.render_context_report_swap)(self.ptr) };
    }
}

impl Drop for RenderContext {
    fn drop(&mut self) {
        if let Ok(lib) = lib() {
            unsafe { (lib.render_context_uninit)(self.ptr) };
        }
    }
}

// ---------------------------------------------------------------------------
// Convenience: build a C arg vector
// ---------------------------------------------------------------------------

pub fn c_args(args: &[&str]) -> Vec<*const c_char> {
    args.iter().map(|s| cstr(s.as_str()).into_raw()).collect()
}

pub fn free_c_args(args: Vec<*const c_char>) {
    for p in args {
        if !p.is_null() {
            unsafe {
                drop(CString::from_raw(p as *mut c_char));
            }
        }
    }
}

