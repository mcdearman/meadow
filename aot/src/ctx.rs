//! **A green thread's context**: everything the runtime keeps for one thread
//! -- its heap, its stack segments, its literals and top-level values, its
//! transaction -- apart from every other thread's, so that none of it is ever
//! touched by two OS threads at once and counting needs no atomics.
//!
//! A thread moves between OS threads (`crate::sched`), so what is "current"
//! is set by the worker that resumes it, and read through [`get`] -- which is
//! never inlined. That matters: code that waits, and so may resume on another
//! OS thread, must not keep an OS thread's thread-local address from before
//! the wait, and a call LLVM cannot see into, made after the wait, is what
//! stops it.

use crate::heap::{Heap, Word};
use crate::segments::SendSegment;
use std::cell::Cell;
use std::collections::HashMap;

/// A transaction in progress (`crate::sched`): when it began, the `TVar`s it
/// read and the version of each it saw, and its writes -- values in this
/// thread's heap -- one level per `orElse` being tried.
pub struct Txn {
    pub start: u64,
    pub reads: Vec<(usize, u64)>,
    pub writes: Vec<Vec<(usize, Word, i64)>>,
}

/// What a waiting thread asks of the scheduler, which acts on it once the
/// thread has stopped: see `crate::sched`.
pub enum Request {
    Yield,
    Await(usize),
    Receive(usize),
    Wait(Vec<(usize, u64)>),
    /// The thread failed with this message, and is done.
    Failed(String),
}

/// What a thread is woken with.
pub enum Wake {
    Nothing,
    Value(crate::parcel::Parcel),
    Fail(String),
}

pub struct Ctx {
    pub heap: Heap,
    /// The regions open on this thread, innermost last: while there is one,
    /// what the thread allocates goes into it rather than into the heap. See
    /// `crate::region`, and `Std.Compact`'s `withRegion`.
    ///
    /// Next to the heap on purpose. Every allocation and every free asks
    /// whether this is empty, so it wants to be in the line the heap is
    /// already in rather than a cache miss of its own.
    pub arenas: Vec<crate::region::Arena>,
    /// The memory of the region that closed last, kept until the next one
    /// opens: see `crate::region::end`, which says why it is not freed there.
    pub cooling: Vec<(*mut Word, usize)>,
    /// The segments running, innermost last: see `crate::segments`.
    pub running: Vec<*const ()>,
    /// Suspended segments, by the number their stack objects hold, with the
    /// handler each was suspended for.
    pub(crate) suspended: Vec<Option<(SendSegment, u32)>>,
    pub next_handler: u32,
    /// String literals, made once per thread, by their bytes' address.
    pub literals: HashMap<usize, Word>,
    /// Top-level values, once computed on this thread: see `GlobalGet`.
    pub globals: Vec<Option<(Word, i64)>>,
    /// What the leak check does not count: see `crate::prims::roots`.
    pub kept: Vec<(Word, i64)>,
    pub txn: Option<Txn>,
    pub request: Option<Request>,
    pub wake: Wake,
    /// Stacks of segments that have finished, to be used again: making one
    /// reserves memory and sets guard pages, which a program full of
    /// handlers would otherwise do at every `handle`.
    pub(crate) stacks: Vec<corosensei::stack::DefaultStack>,
    /// The regions open on this thread, innermost last: while there is one,
    /// what the thread allocates goes into it rather than into the heap. See
    /// `crate::region`, and `Std.Compact`'s `withRegion`.
    /// Where a call puts the arguments that do not fit in registers.
    pub spill: [Word; 256],
    /// The thread's number: 0 is `main`.
    pub tid: usize,
}

// Safety: a context is used by one OS thread at a time -- the one running its
// thread -- and handed between them by the scheduler, under its lock.
unsafe impl Send for Ctx {}

impl Ctx {
    pub fn new(tid: usize) -> Box<Ctx> {
        Box::new(Ctx {
            heap: Heap::new(),
            running: Vec::new(),
            suspended: Vec::new(),
            next_handler: 1,
            literals: HashMap::new(),
            globals: Vec::new(),
            kept: Vec::new(),
            txn: None,
            request: None,
            wake: Wake::Nothing,
            stacks: Vec::new(),
            arenas: Vec::new(),
            cooling: Vec::new(),
            spill: [0; 256],
            tid,
        })
    }
}

impl Drop for Ctx {
    fn drop(&mut self) {
        // Dropping a suspended segment unwinds it, which a runtime that aborts
        // on a panic cannot do: they are let go, and their memory with them.
        for (s, _) in self.suspended.drain(..).flatten() {
            std::mem::forget(s);
        }
    }
}

thread_local! {
    static CURRENT: Cell<*mut Ctx> = const { Cell::new(std::ptr::null_mut()) };
}

/// The one context of a program that cannot spawn: see [`threaded`].
static mut ONLY: *mut Ctx = std::ptr::null_mut();

unsafe extern "C" {
    /// Whether the program spawns a thread anywhere: the emitted module says
    /// so, since it knows what the program does. See `meadow_llvm::emit`.
    static meadow_threaded: u8;
}

/// Whether the program can ever have a second thread. When it cannot there is
/// nothing to move between OS threads, so the one context is a static, and
/// reading it is a load rather than a thread-local's lookup.
#[inline(always)]
pub fn threaded() -> bool {
    // Safety: a constant the emitted module defines.
    unsafe { meadow_threaded != 0 }
}

/// The running thread's context.
#[inline(always)]
pub fn get() -> *mut Ctx {
    if !threaded() {
        // Safety: set before the program runs, and never changed after.
        return unsafe { ONLY };
    }
    current()
}

/// The running thread's context, when threads move between OS threads. Never
/// inlined: see the module docs.
#[inline(never)]
fn current() -> *mut Ctx {
    let c = CURRENT.with(Cell::get);
    if c.is_null() {
        crate::fail("the native runtime ran outside every thread")
    }
    c
}

/// Whether there is a running thread's context on this OS thread.
#[inline(never)]
pub fn present() -> bool {
    if !threaded() {
        // Safety: as `get`.
        return !unsafe { ONLY }.is_null();
    }
    !CURRENT.with(Cell::get).is_null()
}

/// Make `c` the running thread's context on this OS thread.
#[inline(never)]
pub fn set(c: *mut Ctx) {
    if !threaded() {
        // Safety: the program has one thread, and this is called before it
        // runs.
        unsafe { ONLY = c };
        return;
    }
    CURRENT.with(|cur| cur.set(c));
}
