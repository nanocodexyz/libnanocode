use std::{
    alloc::{GlobalAlloc, Layout, System},
    cell::UnsafeCell,
    ffi::c_void,
    mem::MaybeUninit,
    sync::atomic::{AtomicU8, Ordering},
};

#[repr(C)]
#[derive(Clone, Copy)]
pub struct Allocator {
    pub context: *mut c_void,
    pub allocate: Option<
        unsafe extern "C" fn(context: *mut c_void, size: usize, alignment: usize) -> *mut c_void,
    >,
    pub reallocate: Option<
        unsafe extern "C" fn(
            context: *mut c_void,
            pointer: *mut c_void,
            old_size: usize,
            new_size: usize,
            alignment: usize,
        ) -> *mut c_void,
    >,
    pub release: Option<
        unsafe extern "C" fn(
            context: *mut c_void,
            pointer: *mut c_void,
            size: usize,
            alignment: usize,
        ),
    >,
}

const UNSET: u8 = 0;
const SYSTEM: u8 = 1;
const INSTALLING: u8 = 2;
const HOOKED: u8 = 3;

struct Hooks(UnsafeCell<MaybeUninit<Allocator>>);

unsafe impl Sync for Hooks {}

static STATE: AtomicU8 = AtomicU8::new(UNSET);
static HOOKS: Hooks = Hooks(UnsafeCell::new(MaybeUninit::uninit()));

struct Global;

#[global_allocator]
static GLOBAL: Global = Global;

fn hooks() -> Option<&'static Allocator> {
    loop {
        match STATE.load(Ordering::Acquire) {
            HOOKED => return Some(unsafe { (*HOOKS.0.get()).assume_init_ref() }),
            SYSTEM => return None,
            _ => {
                let _ = STATE.compare_exchange(UNSET, SYSTEM, Ordering::AcqRel, Ordering::Acquire);
                std::hint::spin_loop();
            }
        }
    }
}

pub fn hooked() -> bool {
    STATE.load(Ordering::Acquire) == HOOKED
}

unsafe impl GlobalAlloc for Global {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        match hooks() {
            Some(Allocator {
                context,
                allocate: Some(allocate),
                ..
            }) => unsafe { allocate(*context, layout.size(), layout.align()).cast() },
            _ => unsafe { System.alloc(layout) },
        }
    }

    unsafe fn dealloc(&self, pointer: *mut u8, layout: Layout) {
        match hooks() {
            Some(Allocator {
                context,
                release: Some(release),
                ..
            }) => unsafe { release(*context, pointer.cast(), layout.size(), layout.align()) },
            _ => unsafe { System.dealloc(pointer, layout) },
        }
    }

    unsafe fn realloc(&self, pointer: *mut u8, layout: Layout, size: usize) -> *mut u8 {
        match hooks() {
            Some(Allocator {
                context,
                reallocate: Some(reallocate),
                ..
            }) => unsafe {
                reallocate(
                    *context,
                    pointer.cast(),
                    layout.size(),
                    size,
                    layout.align(),
                )
                .cast()
            },
            Some(_) => unsafe {
                let grown = self.alloc(Layout::from_size_align_unchecked(size, layout.align()));
                if !grown.is_null() {
                    std::ptr::copy_nonoverlapping(pointer, grown, layout.size().min(size));
                    self.dealloc(pointer, layout);
                }
                grown
            },
            None => unsafe { System.realloc(pointer, layout, size) },
        }
    }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn nanocode_set_allocator(allocator: *const Allocator) -> bool {
    let Some(allocator) = (unsafe { allocator.as_ref() }) else {
        return false;
    };
    if allocator.allocate.is_none() || allocator.release.is_none() {
        return false;
    }
    if STATE
        .compare_exchange(UNSET, INSTALLING, Ordering::AcqRel, Ordering::Acquire)
        .is_err()
    {
        return false;
    }
    unsafe { (*HOOKS.0.get()).write(*allocator) };
    STATE.store(HOOKED, Ordering::Release);
    assert_eq!(STATE.load(Ordering::Acquire), HOOKED);
    true
}
