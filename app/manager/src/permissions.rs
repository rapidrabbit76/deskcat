use std::ffi::{CStr, c_char, c_void};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum Bluetooth {
    #[default]
    Unknown,
    Denied,
    Restricted,
    Allowed,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum Login {
    #[default]
    Unsupported,
    Off,
    On,
    Pending,
}

unsafe extern "C" {
    fn deskcat_bluetooth() -> i32;
    fn deskcat_login() -> i32;
    fn deskcat_set_login(on: bool) -> bool;
    fn deskcat_open_bluetooth();
    fn deskcat_open_audio();
    fn deskcat_open_login();
    fn deskcat_languages(append: extern "C" fn(*mut c_void, *const c_char), context: *mut c_void);
    fn deskcat_activate_existing() -> bool;
    fn deskcat_is_visible() -> bool;
}

pub fn bluetooth() -> Bluetooth {
    match unsafe { deskcat_bluetooth() } {
        1 => Bluetooth::Denied,
        2 => Bluetooth::Restricted,
        3 => Bluetooth::Allowed,
        _ => Bluetooth::Unknown,
    }
}

pub fn login() -> Login {
    match unsafe { deskcat_login() } {
        1 => Login::Off,
        2 => Login::On,
        3 => Login::Pending,
        _ => Login::Unsupported,
    }
}

pub fn set_login(on: bool) -> Result<(), String> {
    if unsafe { deskcat_set_login(on) } {
        Ok(())
    } else {
        Err("로그인 항목을 변경할 수 없습니다.".into())
    }
}

pub fn open_bluetooth() {
    unsafe { deskcat_open_bluetooth() }
}

pub fn open_audio() {
    unsafe { deskcat_open_audio() }
}

pub fn open_login() {
    unsafe { deskcat_open_login() }
}

pub fn preferred_languages() -> Vec<String> {
    extern "C" fn append(context: *mut c_void, tag: *const c_char) {
        // The native loop calls synchronously, with a borrowed NSString UTF-8 buffer.
        let languages = unsafe { &mut *context.cast::<Vec<String>>() };
        let tag = unsafe { CStr::from_ptr(tag) };
        languages.push(tag.to_string_lossy().into_owned());
    }
    let mut languages = Vec::new();
    unsafe { deskcat_languages(append, (&raw mut languages).cast()) };
    languages
}

pub fn activate_existing() -> bool {
    unsafe { deskcat_activate_existing() }
}

pub fn is_visible() -> bool {
    unsafe { deskcat_is_visible() }
}
