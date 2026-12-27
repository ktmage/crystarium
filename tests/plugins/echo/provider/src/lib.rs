#![no_std]

extern crate alloc;

use alloc::string::String;
use core::alloc::{GlobalAlloc, Layout};
use core::panic::PanicInfo;
use core::ptr::{null_mut, read, write};
use core::sync::atomic::{AtomicBool, Ordering};

wit_bindgen::generate!({
    path: "../wit",
    world: "provider-plugin",
    generate_all,
});

use crate::crystarium::plugin::types::Error;
use crate::exports::crystarium::plugin::{cleanup, start, stop};
use crate::exports::test::echo::{provider, service};

const HEAP_SIZE: usize = 1 << 20;
static mut HEAP: [u8; HEAP_SIZE] = [0; HEAP_SIZE];
static mut NEXT: usize = 0;
static CREATE_FAILURE: AtomicBool = AtomicBool::new(false);

struct Bump;

unsafe impl Sync for Bump {}

unsafe impl GlobalAlloc for Bump {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        unsafe {
            let base = core::ptr::addr_of_mut!(HEAP) as *mut u8;
            let align = layout.align();
            let mut next = read(core::ptr::addr_of!(NEXT));
            next = (next + align - 1) & !(align - 1);
            let end = next + layout.size();
            if end > HEAP_SIZE {
                return null_mut();
            }
            write(core::ptr::addr_of_mut!(NEXT), end);
            base.add(next)
        }
    }

    unsafe fn dealloc(&self, _ptr: *mut u8, _layout: Layout) {}
}

#[global_allocator]
static ALLOC: Bump = Bump;

#[unsafe(no_mangle)]
pub unsafe extern "C" fn cabi_realloc(
    old_ptr: *mut u8,
    old_len: usize,
    align: usize,
    new_len: usize,
) -> *mut u8 {
    if new_len == 0 {
        return null_mut();
    }
    let layout = match Layout::from_size_align(new_len, align.max(1)) {
        Ok(layout) => layout,
        Err(_) => return null_mut(),
    };
    let new_ptr = unsafe { alloc::alloc::alloc(layout) };
    if new_ptr.is_null() {
        return null_mut();
    }
    if !old_ptr.is_null() && old_len > 0 {
        unsafe {
            core::ptr::copy_nonoverlapping(old_ptr, new_ptr, old_len.min(new_len));
        }
    }
    new_ptr
}

#[panic_handler]
fn panic(_info: &PanicInfo) -> ! {
    loop {}
}

struct Plugin;

impl start::Guest for Plugin {
    async fn start(
        _context: crate::crystarium::plugin::context::Context,
        config: String,
    ) -> Result<(), Error> {
        CREATE_FAILURE.store(config.len() == "fail-create".len(), Ordering::Relaxed);
        Ok(())
    }
}

impl stop::Guest for Plugin {
    async fn stop() -> Result<(), Error> {
        Ok(())
    }
}

impl cleanup::Guest for Plugin {
    async fn cleanup(_context: crate::crystarium::plugin::context::Context) -> Result<(), Error> {
        Ok(())
    }
}

struct EchoService {
    prefix: String,
    _context: provider::ServiceContext,
}

impl service::GuestService for EchoService {
    async fn echo(&self, message: String) -> String {
        alloc::format!("{}:{}", self.prefix, message)
    }
}

impl service::Guest for Plugin {
    type Service = EchoService;
}

impl provider::Guest for Plugin {
    fn create(context: provider::ServiceContext) -> Result<provider::Service, Error> {
        if CREATE_FAILURE.load(Ordering::Relaxed) {
            return Err(Error {
                kind: String::from("create-failed"),
                detail: Some(String::from("configured create failure")),
            });
        }
        let layers = context.layers();
        let prefix = layers.first().cloned().unwrap_or_default();
        Ok(service::Service::new(EchoService {
            prefix,
            _context: context,
        }))
    }
}

export!(Plugin);
