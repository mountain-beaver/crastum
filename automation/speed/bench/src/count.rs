//! Load independent counters: Rust allocations and SQLite statements and VM steps.
use rusqlite::ffi as sql;
use std::alloc::{GlobalAlloc, Layout, System};
use std::ffi::{c_char, c_int, c_uint, c_void};
use std::sync::atomic::{AtomicU64, Ordering::Relaxed};

static ALLOCS: AtomicU64 = AtomicU64::new(0);
static BYTES: AtomicU64 = AtomicU64::new(0);
static STMTS: AtomicU64 = AtomicU64::new(0);
static STEPS: AtomicU64 = AtomicU64::new(0);

pub struct Counting;

unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, l: Layout) -> *mut u8 {
        ALLOCS.fetch_add(1, Relaxed);
        BYTES.fetch_add(l.size() as u64, Relaxed);
        unsafe { System.alloc(l) }
    }
    unsafe fn dealloc(&self, p: *mut u8, l: Layout) {
        unsafe { System.dealloc(p, l) }
    }
    unsafe fn realloc(&self, p: *mut u8, l: Layout, n: usize) -> *mut u8 {
        ALLOCS.fetch_add(1, Relaxed);
        BYTES.fetch_add(n as u64, Relaxed);
        unsafe { System.realloc(p, l, n) }
    }
}

unsafe extern "C" fn profile(
    _: c_uint,
    _: *mut c_void,
    stmt: *mut c_void,
    _: *mut c_void,
) -> c_int {
    let n = unsafe { sql::sqlite3_stmt_status(stmt.cast(), sql::SQLITE_STMTSTATUS_VM_STEP, 1) };
    STMTS.fetch_add(1, Relaxed);
    STEPS.fetch_add(n as u64, Relaxed);
    0
}

unsafe extern "C" fn hook(
    db: *mut sql::sqlite3,
    _: *mut *mut c_char,
    _: *const sql::sqlite3_api_routines,
) -> c_int {
    unsafe {
        sql::sqlite3_trace_v2(
            db,
            sql::SQLITE_TRACE_PROFILE as c_uint,
            Some(profile),
            std::ptr::null_mut(),
        )
    };
    0
}

/// Every connection opened after this call is counted.
pub fn install() {
    unsafe { sql::sqlite3_auto_extension(Some(hook)) };
}

/// Runs `f` and returns [allocations, allocated bytes, statements, VM steps].
pub fn of(f: impl FnOnce()) -> [u64; 4] {
    let read = || {
        [
            ALLOCS.load(Relaxed),
            BYTES.load(Relaxed),
            STMTS.load(Relaxed),
            STEPS.load(Relaxed),
        ]
    };
    let before = read();
    f();
    let after = read();
    std::array::from_fn(|i| after[i] - before[i])
}
