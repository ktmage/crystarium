#![no_std]

extern crate alloc;

use alloc::string::String;
use core::alloc::{GlobalAlloc, Layout};
use core::panic::PanicInfo;
use core::ptr::{null_mut, read, write};

wit_bindgen::generate!({
    path: "../wit",
    world: "receiver-plugin",
    generate_all,
});

use crate::crystarium::plugin::types::Error;
use crate::exports::crystarium::plugin::{cleanup, start, stop};
use crate::exports::test::tick_events::{
    tick_bail_handler, tick_handler, tick_parallel_handler, tick_serial_handler,
    tick_waterfall_handler,
};
use crate::test::tick_events::{
    tick_bail_subscribe, tick_parallel_subscribe, tick_serial_subscribe, tick_subscribe,
    tick_waterfall_subscribe,
};

const HEAP_SIZE: usize = 1 << 20;
static mut HEAP: [u8; HEAP_SIZE] = [0; HEAP_SIZE];
static mut NEXT: usize = 0;
static mut SUBSCRIPTION: Option<tick_subscribe::Subscription> = None;
static mut BAIL_SUBSCRIPTION: Option<tick_bail_subscribe::Subscription> = None;
static mut SERIAL_SUBSCRIPTION: Option<tick_serial_subscribe::Subscription> = None;
static mut PARALLEL_SUBSCRIPTION: Option<tick_parallel_subscribe::Subscription> = None;
static mut WATERFALL_SUBSCRIPTION: Option<tick_waterfall_subscribe::Subscription> = None;
static mut DROP_ON_FIRST: bool = true;
static mut BAIL_KIND: u8 = 0;
static mut SERIAL_KIND: u8 = 0;
static mut PARALLEL_KIND: u8 = 0;
static mut WATERFALL_KIND: u8 = 0;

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

fn take_subscription() {
    let subscription = unsafe { core::ptr::replace(core::ptr::addr_of_mut!(SUBSCRIPTION), None) };
    if let Some(subscription) = subscription {
        drop(subscription);
    }
}

fn take_bail_subscription() {
    let subscription =
        unsafe { core::ptr::replace(core::ptr::addr_of_mut!(BAIL_SUBSCRIPTION), None) };
    if let Some(subscription) = subscription {
        drop(subscription);
    }
}

fn take_serial_subscription() {
    let subscription =
        unsafe { core::ptr::replace(core::ptr::addr_of_mut!(SERIAL_SUBSCRIPTION), None) };
    if let Some(subscription) = subscription {
        drop(subscription);
    }
}

fn take_parallel_subscription() {
    let subscription =
        unsafe { core::ptr::replace(core::ptr::addr_of_mut!(PARALLEL_SUBSCRIPTION), None) };
    if let Some(subscription) = subscription {
        drop(subscription);
    }
}

fn take_waterfall_subscription() {
    let subscription =
        unsafe { core::ptr::replace(core::ptr::addr_of_mut!(WATERFALL_SUBSCRIPTION), None) };
    if let Some(subscription) = subscription {
        drop(subscription);
    }
}

struct Plugin;

impl start::Guest for Plugin {
    async fn start(
        _context: crate::crystarium::plugin::context::Context,
        config: String,
    ) -> Result<(), Error> {
        if config.len() == 14 || config.len() == 15 {
            let subscription = tick_waterfall_subscribe::subscribe(0).await?;
            unsafe {
                write(
                    core::ptr::addr_of_mut!(WATERFALL_SUBSCRIPTION),
                    Some(subscription),
                );
                write(
                    core::ptr::addr_of_mut!(WATERFALL_KIND),
                    if config.len() == 15 { 1 } else { 2 },
                );
            }
            return Ok(());
        }
        if config.len() == 11 || config.len() == 13 {
            let subscription = tick_parallel_subscribe::subscribe(0).await?;
            unsafe {
                write(
                    core::ptr::addr_of_mut!(PARALLEL_SUBSCRIPTION),
                    Some(subscription),
                );
                write(
                    core::ptr::addr_of_mut!(PARALLEL_KIND),
                    if config.len() == 13 { 1 } else { 2 },
                );
            }
            return Ok(());
        }
        if config.len() == 6 {
            let subscription = tick_serial_subscribe::subscribe(0).await?;
            unsafe {
                write(
                    core::ptr::addr_of_mut!(SERIAL_SUBSCRIPTION),
                    Some(subscription),
                );
                write(core::ptr::addr_of_mut!(SERIAL_KIND), 1);
            }
            return Ok(());
        }
        if config.len() == 8 || config.len() == 9 {
            let priority = if config.len() == 8 { -1 } else { 0 };
            let subscription = tick_bail_subscribe::subscribe(priority).await?;
            unsafe {
                write(
                    core::ptr::addr_of_mut!(BAIL_SUBSCRIPTION),
                    Some(subscription),
                );
                write(
                    core::ptr::addr_of_mut!(BAIL_KIND),
                    if config.len() == 8 { 1 } else { 2 },
                );
            }
            return Ok(());
        }
        let priority = if config.len() == 4 { -1 } else { 0 };
        let subscription = tick_subscribe::subscribe(priority).await?;
        unsafe {
            write(core::ptr::addr_of_mut!(SUBSCRIPTION), Some(subscription));
            write(core::ptr::addr_of_mut!(DROP_ON_FIRST), config.len() != 5);
        }
        Ok(())
    }
}

impl stop::Guest for Plugin {
    async fn stop() -> Result<(), Error> {
        take_subscription();
        take_bail_subscription();
        take_serial_subscription();
        take_parallel_subscription();
        take_waterfall_subscription();
        Ok(())
    }
}

impl cleanup::Guest for Plugin {
    async fn cleanup(_context: crate::crystarium::plugin::context::Context) -> Result<(), Error> {
        Ok(())
    }
}

impl tick_handler::Guest for Plugin {
    async fn handle(value: u32) -> Result<(), Error> {
        if value == 42 && unsafe { read(core::ptr::addr_of!(DROP_ON_FIRST)) } {
            take_subscription();
        }
        Ok(())
    }
}

impl tick_bail_handler::Guest for Plugin {
    async fn handle(value: u32) -> Result<tick_bail_handler::Decision, Error> {
        let kind = unsafe { read(core::ptr::addr_of!(BAIL_KIND)) };
        if kind == 1 && value == 42 {
            Ok(tick_bail_handler::Decision::Stop(42))
        } else if kind == 2 && value == 43 {
            Ok(tick_bail_handler::Decision::Stop(7))
        } else {
            Ok(tick_bail_handler::Decision::Continue)
        }
    }
}

impl tick_serial_handler::Guest for Plugin {
    async fn handle(value: u32) -> Result<tick_serial_handler::Decision, Error> {
        let kind = unsafe { read(core::ptr::addr_of!(SERIAL_KIND)) };
        if kind == 1 && value == 44 {
            Ok(tick_serial_handler::Decision::Stop(9))
        } else {
            Ok(tick_serial_handler::Decision::Continue)
        }
    }
}

impl tick_parallel_handler::Guest for Plugin {
    async fn handle(value: u32) -> Result<u32, Error> {
        let kind = unsafe { read(core::ptr::addr_of!(PARALLEL_KIND)) };
        if kind == 1 {
            Err(Error {
                kind: String::from("parallel-handler"),
                detail: None,
            })
        } else {
            Ok(value + 1)
        }
    }
}

impl tick_waterfall_handler::Guest for Plugin {
    async fn handle(value: u32, next: tick_waterfall_handler::Next) -> Result<u32, Error> {
        let kind = unsafe { read(core::ptr::addr_of!(WATERFALL_KIND)) };
        if kind == 1 && value == 1 {
            next.call(11).await
        } else if kind == 2 && value == 11 {
            next.call(12).await
        } else if kind == 1 {
            Ok(value + 7)
        } else {
            Ok(value + 5)
        }
    }
}

export!(Plugin);
