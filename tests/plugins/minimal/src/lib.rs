#![no_std]

extern crate alloc;

use alloc::string::{String, ToString};
use core::alloc::{GlobalAlloc, Layout};
use core::panic::PanicInfo;
use core::ptr::{null_mut, read, write};

wit_bindgen::generate!({
    path: "wit",
    world: "plugin-minimal",
    generate_all,
});

use crate::crystarium::plugin::types::Error;
use crate::exports::crystarium::plugin::start;

const HEAP_SIZE: usize = 1 << 20;
static mut HEAP: [u8; HEAP_SIZE] = [0; HEAP_SIZE];
static mut NEXT: usize = 0;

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

fn plugin_error(kind: &str, detail: &str) -> Error {
    Error {
        kind: kind.to_string(),
        detail: Some(detail.to_string()),
    }
}

impl start::Guest for Plugin {
    async fn start(
        context: crate::crystarium::plugin::context::Context,
        config: String,
    ) -> Result<(), Error> {
        if context.activation_id() == 0 {
            return Err(plugin_error("invalid-context", "activation id is zero"));
        }
        if config.is_empty() {
            return Err(plugin_error("invalid-config", "configuration is empty"));
        }
        Ok(())
    }
}

export!(Plugin);
