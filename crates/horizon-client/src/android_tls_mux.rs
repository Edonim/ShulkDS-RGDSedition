//! Single-key `pthread_key_t` multiplexer for `libhorizon_android.so`.
//!
//! Rust's `aarch64-linux-android` target implements `std::thread_local!` with `pthread_key_create`
//! (`LazyKey`), while Android Bionic limits the entire process (ART + framework + GPU driver +
//! native code) to 128 `pthread_key_t` slots (`PTHREAD_KEYS_MAX`). Horizon 26.4.1 defines >260
//! runtime `thread_local!` statics across its workspace crates, exhausting Bionic's limit and
//! aborting inside `LazyKey::lazy_init` as soon as the integrated server starts ticking.
//!
//! Linker `--wrap` redirects only calls originating from `libhorizon_android.so` here:
//! - Allocates exactly ONE real Bionic `pthread_key_t` (`MASTER_KEY`).
//! - Provides `MAX_KEYS` (2048) virtual keys offset at `KEY_BASE` (`0x4000_0000`).
//! - Any key `< KEY_BASE` transparently passes through to Bionic's real functions.
//! - Per-thread tables are allocated directly via `mmap`/`munmap` so this never re-enters `malloc`
//!   or `mimalloc`, and cleaned up with POSIX 4-pass destructor iteration on thread exit.

use core::ffi::{c_int, c_void};
use core::mem::size_of;
use core::ptr::null_mut;
use core::sync::atomic::{AtomicBool, AtomicI32, AtomicU8, AtomicU64, AtomicUsize, Ordering};

const MAX_KEYS: usize = 2048;
const KEY_BASE: c_int = 0x4000_0000;
const PTHREAD_DESTRUCTOR_ITERATIONS: usize = 4;

const PROT_READ: c_int = 1;
const PROT_WRITE: c_int = 2;
const MAP_PRIVATE: c_int = 0x02;
const MAP_ANONYMOUS: c_int = 0x20;
const MAP_FAILED: *mut c_void = usize::MAX as *mut c_void;

const EAGAIN: c_int = 11;
const ENOMEM: c_int = 12;
const EINVAL: c_int = 22;

type DtorFn = unsafe extern "C" fn(*mut c_void);

#[repr(C)]
struct SlotEntry {
    value: *mut c_void,
    seq: u64,
}

#[repr(C)]
struct ThreadTable {
    entries: [SlotEntry; MAX_KEYS],
}

const TABLE_BYTES: usize = size_of::<ThreadTable>();

/// `0` = uninitialized, `1` = initializing, `2` = ready.
static MASTER_STATE: AtomicU8 = AtomicU8::new(0);
static MASTER_KEY: AtomicI32 = AtomicI32::new(-1);

static SLOT_LOCK: AtomicBool = AtomicBool::new(false);
/// Per-slot generation counter: even = free, odd = active.
static SEQ: [AtomicU64; MAX_KEYS] = [const { AtomicU64::new(0) }; MAX_KEYS];
/// Per-slot destructor function address (`0` = none).
static DTORS: [AtomicUsize; MAX_KEYS] = [const { AtomicUsize::new(0) }; MAX_KEYS];

unsafe extern "C" {
    fn __real_pthread_key_create(key: *mut c_int, dtor: Option<DtorFn>) -> c_int;
    fn __real_pthread_key_delete(key: c_int) -> c_int;
    fn __real_pthread_getspecific(key: c_int) -> *mut c_void;
    fn __real_pthread_setspecific(key: c_int, value: *const c_void) -> c_int;
    fn mmap(
        addr: *mut c_void,
        length: usize,
        prot: c_int,
        flags: c_int,
        fd: c_int,
        offset: isize,
    ) -> *mut c_void;
    fn munmap(addr: *mut c_void, length: usize) -> c_int;
}

#[inline]
fn lock_slots() {
    while SLOT_LOCK
        .compare_exchange_weak(false, true, Ordering::Acquire, Ordering::Relaxed)
        .is_err()
    {
        while SLOT_LOCK.load(Ordering::Relaxed) {
            core::hint::spin_loop();
        }
    }
}

#[inline]
fn unlock_slots() {
    SLOT_LOCK.store(false, Ordering::Release);
}

fn ensure_master_key() -> Option<c_int> {
    if MASTER_STATE.load(Ordering::Acquire) == 2 {
        return Some(MASTER_KEY.load(Ordering::Relaxed));
    }
    loop {
        match MASTER_STATE.compare_exchange(0, 1, Ordering::AcqRel, Ordering::Acquire) {
            Ok(_) => {
                let mut key: c_int = -1;
                let rc = unsafe { __real_pthread_key_create(&mut key, Some(thread_exit_dtor)) };
                if rc == 0 {
                    MASTER_KEY.store(key, Ordering::Relaxed);
                    MASTER_STATE.store(2, Ordering::Release);
                    return Some(key);
                }
                MASTER_STATE.store(0, Ordering::Release);
                return None;
            }
            Err(2) => return Some(MASTER_KEY.load(Ordering::Relaxed)),
            Err(_) => {
                while MASTER_STATE.load(Ordering::Acquire) == 1 {
                    core::hint::spin_loop();
                }
            }
        }
    }
}

unsafe extern "C" fn thread_exit_dtor(raw: *mut c_void) {
    if raw.is_null() {
        return;
    }
    let mk = MASTER_KEY.load(Ordering::Relaxed);
    // Keep the table visible via `pthread_getspecific` while destructors run so destructors
    // touching other thread-locals reuse this table instead of mapping a new one.
    unsafe {
        let _ = __real_pthread_setspecific(mk, raw);
    }
    let table = unsafe { &mut *(raw as *mut ThreadTable) };
    for _ in 0..PTHREAD_DESTRUCTOR_ITERATIONS {
        let mut ran_any = false;
        for i in 0..MAX_KEYS {
            let entry = &mut table.entries[i];
            if entry.value.is_null() {
                continue;
            }
            let seq = SEQ[i].load(Ordering::Acquire);
            if (seq & 1) == 1 && entry.seq == seq {
                let val = entry.value;
                entry.value = null_mut();
                let dtor_addr = DTORS[i].load(Ordering::Acquire);
                if dtor_addr != 0 {
                    let dtor: DtorFn = unsafe { core::mem::transmute(dtor_addr) };
                    unsafe { dtor(val) };
                    ran_any = true;
                }
            } else {
                entry.value = null_mut();
            }
        }
        if !ran_any {
            break;
        }
    }
    unsafe {
        let _ = __real_pthread_setspecific(mk, null_mut());
        let _ = munmap(raw, TABLE_BYTES);
    }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn __wrap_pthread_key_create(
    key: *mut c_int,
    dtor: Option<DtorFn>,
) -> c_int {
    if key.is_null() {
        return EINVAL;
    }
    if ensure_master_key().is_none() {
        return EAGAIN;
    }
    lock_slots();
    for i in 0..MAX_KEYS {
        let seq = SEQ[i].load(Ordering::Relaxed);
        if (seq & 1) == 0 {
            DTORS[i].store(dtor.map_or(0, |f| f as usize), Ordering::Relaxed);
            SEQ[i].store(seq.wrapping_add(1), Ordering::Release);
            unlock_slots();
            unsafe { *key = KEY_BASE + i as c_int };
            return 0;
        }
    }
    unlock_slots();
    EAGAIN
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn __wrap_pthread_key_delete(key: c_int) -> c_int {
    if key < KEY_BASE {
        return unsafe { __real_pthread_key_delete(key) };
    }
    let idx = (key - KEY_BASE) as usize;
    if idx >= MAX_KEYS {
        return EINVAL;
    }
    lock_slots();
    let seq = SEQ[idx].load(Ordering::Relaxed);
    if (seq & 1) == 0 {
        unlock_slots();
        return EINVAL;
    }
    DTORS[idx].store(0, Ordering::Relaxed);
    SEQ[idx].store(seq.wrapping_add(1), Ordering::Release);
    unlock_slots();
    0
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn __wrap_pthread_getspecific(key: c_int) -> *mut c_void {
    if key < KEY_BASE {
        return unsafe { __real_pthread_getspecific(key) };
    }
    let idx = (key - KEY_BASE) as usize;
    if idx >= MAX_KEYS || MASTER_STATE.load(Ordering::Acquire) != 2 {
        return null_mut();
    }
    let raw = unsafe { __real_pthread_getspecific(MASTER_KEY.load(Ordering::Relaxed)) };
    if raw.is_null() {
        return null_mut();
    }
    let seq = SEQ[idx].load(Ordering::Acquire);
    if (seq & 1) == 0 {
        return null_mut();
    }
    let entry = unsafe { &(*(raw as *const ThreadTable)).entries[idx] };
    if entry.seq == seq {
        entry.value
    } else {
        null_mut()
    }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn __wrap_pthread_setspecific(key: c_int, value: *const c_void) -> c_int {
    if key < KEY_BASE {
        return unsafe { __real_pthread_setspecific(key, value) };
    }
    let idx = (key - KEY_BASE) as usize;
    if idx >= MAX_KEYS {
        return EINVAL;
    }
    let Some(mk) = ensure_master_key() else {
        return EINVAL;
    };
    let seq = SEQ[idx].load(Ordering::Acquire);
    if (seq & 1) == 0 {
        return EINVAL;
    }
    let mut raw = unsafe { __real_pthread_getspecific(mk) };
    if raw.is_null() {
        if value.is_null() {
            return 0;
        }
        raw = unsafe {
            mmap(
                null_mut(),
                TABLE_BYTES,
                PROT_READ | PROT_WRITE,
                MAP_PRIVATE | MAP_ANONYMOUS,
                -1,
                0,
            )
        };
        if raw == MAP_FAILED || raw.is_null() {
            return ENOMEM;
        }
        let rc = unsafe { __real_pthread_setspecific(mk, raw) };
        if rc != 0 {
            unsafe {
                let _ = munmap(raw, TABLE_BYTES);
            }
            return rc;
        }
    }
    let entry = unsafe { &mut (*(raw as *mut ThreadTable)).entries[idx] };
    entry.seq = seq;
    entry.value = value as *mut c_void;
    0
}
