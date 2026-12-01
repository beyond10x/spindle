//! The integration tests of `spindle-host`, one module per former `tests/*.rs` file, linked into
//! one test binary (`story:one-test-binary-per-crate`). Test names are unchanged under their
//! module path.
//!
//! `wasm` and `adversary_wasm` compile only for `wasm32-unknown-unknown`; every other module
//! only for native targets, so `--test spindle-host` runs the wasm cases there alone.
//!
//! On native targets the binary counts the allocations of each thread ([`allocations`]): one
//! increment of a thread-local per allocation, which `figures` reads for the runtime figures.

#[cfg(not(all(target_arch = "wasm32", target_os = "unknown")))]
mod counting {
    use std::alloc::{GlobalAlloc, Layout, System};
    use std::cell::Cell;

    struct Counting;

    thread_local! {
        static ALLOCATIONS: Cell<u64> = const { Cell::new(0) };
    }

    // SAFETY: every call is forwarded to the system allocator unchanged; the thread-local counter
    // is const-initialised and has no destructor, so touching it never allocates.
    unsafe impl GlobalAlloc for Counting {
        unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
            ALLOCATIONS.with(|count| count.set(count.get() + 1));
            // SAFETY: the caller's contract is passed on unchanged.
            unsafe { System.alloc(layout) }
        }

        unsafe fn alloc_zeroed(&self, layout: Layout) -> *mut u8 {
            ALLOCATIONS.with(|count| count.set(count.get() + 1));
            // SAFETY: the caller's contract is passed on unchanged.
            unsafe { System.alloc_zeroed(layout) }
        }

        unsafe fn dealloc(&self, pointer: *mut u8, layout: Layout) {
            // SAFETY: the caller's contract is passed on unchanged.
            unsafe { System.dealloc(pointer, layout) }
        }

        unsafe fn realloc(&self, pointer: *mut u8, layout: Layout, size: usize) -> *mut u8 {
            ALLOCATIONS.with(|count| count.set(count.get() + 1));
            // SAFETY: the caller's contract is passed on unchanged.
            unsafe { System.realloc(pointer, layout, size) }
        }
    }

    #[global_allocator]
    static ALLOCATOR: Counting = Counting;

    /// The allocations this thread made since it started, a reallocation counted as one.
    pub(crate) fn allocations() -> u64 {
        ALLOCATIONS.with(Cell::get)
    }
}

#[cfg(not(all(target_arch = "wasm32", target_os = "unknown")))]
pub(crate) use counting::allocations;

#[cfg(not(all(target_arch = "wasm32", target_os = "unknown")))]
mod admission_durations;
#[cfg(not(all(target_arch = "wasm32", target_os = "unknown")))]
mod adversary;
#[cfg(not(all(target_arch = "wasm32", target_os = "unknown")))]
mod adversary_any_filter;
#[cfg(not(all(target_arch = "wasm32", target_os = "unknown")))]
mod adversary_concurrent_reads;
#[cfg(not(all(target_arch = "wasm32", target_os = "unknown")))]
mod adversary_console;
#[cfg(not(all(target_arch = "wasm32", target_os = "unknown")))]
mod adversary_links;
#[cfg(not(all(target_arch = "wasm32", target_os = "unknown")))]
mod adversary_refusal;
#[cfg(not(all(target_arch = "wasm32", target_os = "unknown")))]
mod adversary_retry;
#[cfg(not(all(target_arch = "wasm32", target_os = "unknown")))]
mod adversary_rows;
#[cfg(not(all(target_arch = "wasm32", target_os = "unknown")))]
mod adversary_view_filters;
#[cfg(not(all(target_arch = "wasm32", target_os = "unknown")))]
mod adversary_views;
#[cfg(not(all(target_arch = "wasm32", target_os = "unknown")))]
mod adversary_w26_u1;
#[cfg(not(all(target_arch = "wasm32", target_os = "unknown")))]
mod adversary_w26_u2;
#[cfg(not(all(target_arch = "wasm32", target_os = "unknown")))]
mod adversary_w27_u8;
#[cfg(not(all(target_arch = "wasm32", target_os = "unknown")))]
mod adversary_w28_u5;
#[cfg(not(all(target_arch = "wasm32", target_os = "unknown")))]
mod adversary_w30_u1;
#[cfg(not(all(target_arch = "wasm32", target_os = "unknown")))]
mod adversary_w30_u6;
#[cfg(not(all(target_arch = "wasm32", target_os = "unknown")))]
mod adversary_w30_u7;
#[cfg(target_os = "linux")]
mod adversary_w30_u8;
#[cfg(not(all(target_arch = "wasm32", target_os = "unknown")))]
mod adversary_w31_u8;
#[cfg(not(all(target_arch = "wasm32", target_os = "unknown")))]
mod adversary_w34_u2;
#[cfg(not(all(target_arch = "wasm32", target_os = "unknown")))]
mod adversary_w34_u2_r2;
#[cfg(not(all(target_arch = "wasm32", target_os = "unknown")))]
mod adversary_w34_u3;
#[cfg(not(all(target_arch = "wasm32", target_os = "unknown")))]
mod adversary_w34_u3_r2;
#[cfg(not(all(target_arch = "wasm32", target_os = "unknown")))]
mod adversary_w35_u3;
#[cfg(not(all(target_arch = "wasm32", target_os = "unknown")))]
mod adversary_w39_u4;
#[cfg(not(all(target_arch = "wasm32", target_os = "unknown")))]
mod adversary_w42_u1;
#[cfg(not(all(target_arch = "wasm32", target_os = "unknown")))]
mod adversary_w44_u2;
#[cfg(not(all(target_arch = "wasm32", target_os = "unknown")))]
mod adversary_w45_u1;
#[cfg(not(all(target_arch = "wasm32", target_os = "unknown")))]
mod adversary_w51_u1;
#[cfg(not(all(target_arch = "wasm32", target_os = "unknown")))]
mod adversary_w56_u1;
#[cfg(not(all(target_arch = "wasm32", target_os = "unknown")))]
mod adversary_w58_u1;
#[cfg(not(all(target_arch = "wasm32", target_os = "unknown")))]
mod adversary_w59_u2;
mod adversary_wasm;
#[cfg(not(all(target_arch = "wasm32", target_os = "unknown")))]
mod adversary_world_integers;
#[cfg(not(all(target_arch = "wasm32", target_os = "unknown")))]
mod aggregates;
#[cfg(not(all(target_arch = "wasm32", target_os = "unknown")))]
mod always_and_key_filters;
#[cfg(not(all(target_arch = "wasm32", target_os = "unknown")))]
mod any_filter;
#[cfg(not(all(target_arch = "wasm32", target_os = "unknown")))]
mod computed;
#[cfg(not(all(target_arch = "wasm32", target_os = "unknown")))]
mod concurrent_reads;
#[cfg(target_os = "linux")]
mod connect;
#[cfg(not(all(target_arch = "wasm32", target_os = "unknown")))]
mod console;
#[cfg(not(all(target_arch = "wasm32", target_os = "unknown")))]
mod cross_component_reads;
#[cfg(not(all(target_arch = "wasm32", target_os = "unknown")))]
mod dead_letters;
#[cfg(not(all(target_arch = "wasm32", target_os = "unknown")))]
mod event_caller;
#[cfg(not(all(target_arch = "wasm32", target_os = "unknown")))]
mod events_range;
#[cfg(not(all(target_arch = "wasm32", target_os = "unknown")))]
mod figures;
#[cfg(not(all(target_arch = "wasm32", target_os = "unknown")))]
mod filter_through;
#[cfg(not(all(target_arch = "wasm32", target_os = "unknown")))]
mod frame;
#[cfg(not(all(target_arch = "wasm32", target_os = "unknown")))]
mod generated;
#[cfg(not(all(target_arch = "wasm32", target_os = "unknown")))]
mod grants;
#[cfg(not(all(target_arch = "wasm32", target_os = "unknown")))]
mod instance_history;
#[cfg(not(all(target_arch = "wasm32", target_os = "unknown")))]
mod list_append;
#[cfg(not(all(target_arch = "wasm32", target_os = "unknown")))]
mod mint;
#[cfg(not(all(target_arch = "wasm32", target_os = "unknown")))]
mod native;
#[cfg(not(all(target_arch = "wasm32", target_os = "unknown")))]
mod omitted_parameter;
#[cfg(not(all(target_arch = "wasm32", target_os = "unknown")))]
mod parameter_literal_filters;
#[cfg(not(all(target_arch = "wasm32", target_os = "unknown")))]
mod postgres;
#[cfg(not(all(target_arch = "wasm32", target_os = "unknown")))]
mod rally;
#[cfg(not(all(target_arch = "wasm32", target_os = "unknown")))]
mod refusal;
#[cfg(not(all(target_arch = "wasm32", target_os = "unknown")))]
mod related;
#[cfg(not(all(target_arch = "wasm32", target_os = "unknown")))]
mod retries;
#[cfg(not(all(target_arch = "wasm32", target_os = "unknown")))]
mod retry;
#[cfg(not(all(target_arch = "wasm32", target_os = "unknown")))]
mod review_filter_through;
#[cfg(not(all(target_arch = "wasm32", target_os = "unknown")))]
mod rows;
#[cfg(not(all(target_arch = "wasm32", target_os = "unknown")))]
mod supplied;
#[cfg(not(all(target_arch = "wasm32", target_os = "unknown")))]
mod telemetry;
#[cfg(not(all(target_arch = "wasm32", target_os = "unknown")))]
mod text_filters;
#[cfg(not(all(target_arch = "wasm32", target_os = "unknown")))]
mod unknown_retry;
#[cfg(not(all(target_arch = "wasm32", target_os = "unknown")))]
mod view_filter_map;
#[cfg(not(all(target_arch = "wasm32", target_os = "unknown")))]
mod views;
mod wasm;
