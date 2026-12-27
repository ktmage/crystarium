#![no_std]

extern crate alloc;

use alloc::string::{String, ToString};
use core::alloc::{GlobalAlloc, Layout};
use core::panic::PanicInfo;
use core::ptr::{null_mut, read, write};

wit_bindgen::generate!({
    path: "wit",
    world: "plugin",
    generate_all,
});

use crate::crystarium::plugin::types::Error;
use crate::exports::crystarium::plugin::{cleanup, effect, start, stop, validate};

const HEAP_SIZE: usize = 1 << 20;
static mut HEAP: [u8; HEAP_SIZE] = [0; HEAP_SIZE];
static mut NEXT: usize = 0;
static mut FAIL_STOP: bool = false;
static mut STOP_ATTEMPTS: u32 = 0;
static mut FAIL_CLEANUP: bool = false;
static mut CLEANUP_ATTEMPTS: u32 = 0;
static mut EFFECT_EXPECTED: bool = false;
static mut EFFECT_DISPOSED: bool = false;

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
        unsafe {
            write(
                core::ptr::addr_of_mut!(FAIL_STOP),
                config.len() == "fail-stop".len(),
            );
            write(core::ptr::addr_of_mut!(STOP_ATTEMPTS), 0);
            write(
                core::ptr::addr_of_mut!(FAIL_CLEANUP),
                config.len() == "cleanup-fail".len(),
            );
            write(core::ptr::addr_of_mut!(CLEANUP_ATTEMPTS), 0);
            write(
                core::ptr::addr_of_mut!(EFFECT_EXPECTED),
                config.len() == "effect-call".len(),
            );
            write(core::ptr::addr_of_mut!(EFFECT_DISPOSED), false);
        }
        if config.len() == "effect-call".len() {
            context.effect().await?;
        }
        if config.len() == "child".len() {
            context
                .install("child".to_string(), "{}".to_string())
                .await?;
        }
        if config.len() == "future".len() {
            let future = context.activation_future().await?;
            let value = future.await;
            if value != context.activation_id() {
                return Err(plugin_error(
                    "future-mismatch",
                    "the activation future returned a different activation id",
                ));
            }
        }
        if config.len() == "streams".len() {
            let mut stream = context.activation_stream().await?;
            let first = stream.next().await;
            let second = stream.next().await;
            if first != Some(context.activation_id()) || second.is_some() {
                return Err(plugin_error(
                    "stream-mismatch",
                    "the activation stream did not yield exactly the activation id",
                ));
            }
        }
        if config.len() == "dropstream".len() {
            let stream = context.activation_stream().await?;
            drop(stream);
        }
        Ok(())
    }
}

impl stop::Guest for Plugin {
    async fn stop() -> Result<(), Error> {
        let should_fail = unsafe {
            if read(core::ptr::addr_of!(FAIL_STOP)) && read(core::ptr::addr_of!(STOP_ATTEMPTS)) == 0
            {
                write(core::ptr::addr_of_mut!(STOP_ATTEMPTS), 1);
                true
            } else {
                false
            }
        };
        if should_fail {
            return Err(plugin_error("stop-failed", "the first stop fails"));
        }
        Ok(())
    }
}

impl validate::Guest for Plugin {
    async fn validate(config: String) -> Result<(), Error> {
        if config.len() == 3 {
            return Err(plugin_error(
                "invalid-config",
                "this test plugin rejects a three-byte configuration",
            ));
        }
        Ok(())
    }
}

impl cleanup::Guest for Plugin {
    async fn cleanup(_context: crate::crystarium::plugin::context::Context) -> Result<(), Error> {
        let should_fail = unsafe {
            if read(core::ptr::addr_of!(FAIL_CLEANUP))
                && read(core::ptr::addr_of!(CLEANUP_ATTEMPTS)) == 0
            {
                write(core::ptr::addr_of_mut!(CLEANUP_ATTEMPTS), 1);
                true
            } else {
                false
            }
        };
        if should_fail {
            return Err(plugin_error("cleanup-failed", "the first cleanup fails"));
        }
        if unsafe {
            read(core::ptr::addr_of!(EFFECT_EXPECTED))
                && !read(core::ptr::addr_of!(EFFECT_DISPOSED))
        } {
            return Err(plugin_error(
                "effect-not-disposed",
                "the activation effect was not disposed",
            ));
        }
        Ok(())
    }
}

struct EffectResource;

impl effect::GuestEffect for EffectResource {
    async fn dispose(&self) -> Result<(), Error> {
        unsafe {
            write(core::ptr::addr_of_mut!(EFFECT_DISPOSED), true);
        }
        Ok(())
    }
}

impl effect::Guest for Plugin {
    type Effect = EffectResource;

    async fn create() -> Result<effect::Effect, Error> {
        Ok(effect::Effect::new(EffectResource))
    }
}

export!(Plugin);
