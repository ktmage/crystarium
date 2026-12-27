#![no_std]

extern crate alloc;

use alloc::string::String;
use core::alloc::{GlobalAlloc, Layout};
use core::panic::PanicInfo;
use core::ptr::{null_mut, read, write};

wit_bindgen::generate!({
    path: "../wit",
    world: "consumer-plugin",
    generate_all,
});

use crate::crystarium::plugin::types::Error;
use crate::exports::crystarium::plugin::{cleanup, start, stop};

const HEAP_SIZE: usize = 1 << 20;
static mut HEAP: [u8; HEAP_SIZE] = [0; HEAP_SIZE];
static mut NEXT: usize = 0;

struct Bump;

unsafe impl Sync for Bump {}

unsafe impl GlobalAlloc for Bump {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        unsafe {
            let base = core::ptr::addr_of_mut!(HEAP) as *mut u8;
            let base_addr = base as usize;
            let align = layout.align();
            let next = read(core::ptr::addr_of!(NEXT));
            let start = (base_addr + next + align - 1) & !(align - 1);
            let end = (start - base_addr) + layout.size();
            if end > HEAP_SIZE {
                return null_mut();
            }
            write(core::ptr::addr_of_mut!(NEXT), end);
            start as *mut u8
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
        context: crate::crystarium::plugin::context::Context,
        _config: String,
    ) -> Result<(), Error> {
        if context.activation_id() == 0 {
            return Err(Error {
                kind: String::from("invalid-context"),
                detail: None,
            });
        }
        let service = crate::test::echo::client::get(String::from("{\"from\":\"v2\"}")).await?;
        let _ = service
            .echo(String::from("hello"), String::from("v2"))
            .await;
        Ok(())
    }
}

impl stop::Guest for Plugin {
    async fn stop() -> Result<(), Error> {
        Ok(())
    }
}

impl cleanup::Guest for Plugin {
    async fn cleanup(context: crate::crystarium::plugin::context::Context) -> Result<(), Error> {
        if context.activation_id() == 0 {
            return Err(Error {
                kind: String::from("cleanup-context"),
                detail: None,
            });
        }
        Ok(())
    }
}

export!(Plugin);
