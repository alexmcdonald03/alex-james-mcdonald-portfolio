//! The browser API compiled to WebAssembly, so the app needs no server.
//!
//! The page writes a request into buffers from `alloc`, then calls `call`.
//! The reply is a byte of status (0 ok, 1 error) followed by JSON or a message,
//! and stays valid until the next call.

use std::cell::RefCell;

use brasswing_web::App;

thread_local! {
    static APP: App = App::default();
    static REPLY: RefCell<Vec<u8>> = const { RefCell::new(Vec::new()) };
}

/// Reserve `len` bytes for the page to write into. `call` takes them back.
#[unsafe(no_mangle)]
pub extern "C" fn alloc(len: usize) -> *mut u8 {
    Box::into_raw(vec![0u8; len].into_boxed_slice()).cast()
}

/// # Safety
/// `ptr` must come from `alloc(len)` and not have been used before.
unsafe fn take(ptr: *mut u8, len: usize) -> Result<String, std::string::FromUtf8Error> {
    let bytes = unsafe { Box::from_raw(std::ptr::slice_from_raw_parts_mut(ptr, len)) };
    String::from_utf8(bytes.into_vec())
}

/// # Safety
/// Both buffers must come from `alloc` with the same lengths; they are freed.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn call(
    path: *mut u8,
    path_len: usize,
    body: *mut u8,
    body_len: usize,
) -> *const u8 {
    let (path, body) = unsafe { (take(path, path_len), take(body, body_len)) };
    let result = match (path, body) {
        (Ok(path), Ok(body)) => APP.with(|app| app.handle(&path, &body)),
        _ => Err("request is not UTF-8".into()),
    };
    let (status, text) = match result {
        Ok(value) => (0, value.to_string()),
        Err(message) => (1, message),
    };
    REPLY.with_borrow_mut(|reply| {
        reply.clear();
        reply.push(status);
        reply.extend_from_slice(text.as_bytes());
        reply.as_ptr()
    })
}

#[unsafe(no_mangle)]
pub extern "C" fn reply_len() -> usize {
    REPLY.with_borrow(Vec::len)
}
