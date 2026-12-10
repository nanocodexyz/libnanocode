use std::{
    alloc::{Layout, alloc, dealloc, realloc},
    ffi::{c_int, c_void},
    ptr::null_mut,
    sync::OnceLock,
};

use rusqlite::ffi;
use sdk::durability::StoreError;

const HEADER: usize = 16;

fn layout(size: usize) -> Layout {
    unsafe { Layout::from_size_align_unchecked(size + HEADER, HEADER) }
}

unsafe extern "C" fn allocate(size: c_int) -> *mut c_void {
    let size = size as usize;
    let base = unsafe { alloc(layout(size)) };
    if base.is_null() {
        return null_mut();
    }
    unsafe {
        base.cast::<usize>().write(size);
        base.add(HEADER).cast()
    }
}

unsafe extern "C" fn release(pointer: *mut c_void) {
    if pointer.is_null() {
        return;
    }
    unsafe {
        let base = pointer.cast::<u8>().sub(HEADER);
        dealloc(base, layout(base.cast::<usize>().read()));
    }
}

unsafe extern "C" fn resize(pointer: *mut c_void, size: c_int) -> *mut c_void {
    let size = size as usize;
    unsafe {
        let base = pointer.cast::<u8>().sub(HEADER);
        let grown = realloc(base, layout(base.cast::<usize>().read()), size + HEADER);
        if grown.is_null() {
            return null_mut();
        }
        grown.cast::<usize>().write(size);
        grown.add(HEADER).cast()
    }
}

unsafe extern "C" fn size_of(pointer: *mut c_void) -> c_int {
    unsafe { pointer.cast::<u8>().sub(HEADER).cast::<usize>().read() as c_int }
}

unsafe extern "C" fn roundup(size: c_int) -> c_int {
    (size + 7) & !7
}

unsafe extern "C" fn initialize(_: *mut c_void) -> c_int {
    ffi::SQLITE_OK
}

unsafe extern "C" fn shutdown(_: *mut c_void) {}

pub fn install() -> Result<(), StoreError> {
    assert!(HEADER.is_power_of_two());
    static INSTALLED: OnceLock<c_int> = OnceLock::new();
    let code = *INSTALLED.get_or_init(|| {
        if !crate::allocator::hooked() {
            return ffi::SQLITE_OK;
        }
        let methods = ffi::sqlite3_mem_methods {
            xMalloc: Some(allocate),
            xFree: Some(release),
            xRealloc: Some(resize),
            xSize: Some(size_of),
            xRoundup: Some(roundup),
            xInit: Some(initialize),
            xShutdown: Some(shutdown),
            pAppData: null_mut(),
        };
        unsafe { ffi::sqlite3_config(ffi::SQLITE_CONFIG_MALLOC, &raw const methods) }
    });
    if code == ffi::SQLITE_OK {
        Ok(())
    } else {
        Err(StoreError::Backend(format!(
            "SQLite refused the host's allocator with code {code}"
        )))
    }
}
