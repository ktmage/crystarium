#![no_std]

extern crate alloc;

use alloc::string::String;
use core::alloc::{GlobalAlloc, Layout};
use core::panic::PanicInfo;
use core::ptr::{null_mut, read, write};

wit_bindgen::generate!({
    path: "../wit",
    world: "sender-plugin",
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
        if config.len() == 9 {
            let result = crate::test::tick_events::tick_waterfall::emit(1, 100).await?;
            if result != 100 {
                return Err(Error {
                    kind: String::from("waterfall-result"),
                    detail: None,
                });
            }
            let result = crate::test::tick_events::tick_waterfall::emit(2, 200).await?;
            if result != 9 {
                return Err(Error {
                    kind: String::from("waterfall-result"),
                    detail: None,
                });
            }
            return Ok(());
        }
        if config.len() == 8 {
            let outcomes = crate::test::tick_events::tick_parallel::emit(42).await?;
            let failed_first = matches!(
                outcomes.first(),
                Some(crate::test::tick_events::tick_parallel::Outcome::Failed(_))
            );
            let success_second = matches!(
                outcomes.get(1),
                Some(crate::test::tick_events::tick_parallel::Outcome::Success(
                    43
                ))
            );
            if outcomes.len() != 2 || !failed_first || !success_second {
                return Err(Error {
                    kind: String::from("parallel-outcome"),
                    detail: None,
                });
            }
            return Ok(());
        }
        if config.len() == 6 {
            let decision = crate::test::tick_events::tick_serial::emit(44).await?;
            if !matches!(
                decision,
                crate::test::tick_events::tick_serial::Decision::Stop(9)
            ) {
                return Err(Error {
                    kind: String::from("serial-decision"),
                    detail: None,
                });
            }
            return Ok(());
        }
        if config.len() == 4 {
            let decision = crate::test::tick_events::tick_bail::emit(42).await?;
            if !matches!(
                decision,
                crate::test::tick_events::tick_bail::Decision::Stop(42)
            ) {
                return Err(Error {
                    kind: String::from("bail-decision"),
                    detail: None,
                });
            }
            let decision = crate::test::tick_events::tick_bail::emit(43).await?;
            if !matches!(
                decision,
                crate::test::tick_events::tick_bail::Decision::Stop(7)
            ) {
                return Err(Error {
                    kind: String::from("bail-decision"),
                    detail: None,
                });
            }
            return Ok(());
        }
        crate::test::tick_events::tick::emit(42).await?;
        crate::test::tick_events::tick::emit(43).await?;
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

export!(Plugin);
