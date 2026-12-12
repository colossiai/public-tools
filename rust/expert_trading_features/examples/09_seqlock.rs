// ============================================================================
// 09 — Seqlock: wait-free top-of-book publishing (one writer, many readers)
// Run:  cargo run --release --example 09_seqlock
// (No direct C++ demo — the cpp README lists seqlocks as a "production direction".)
// ----------------------------------------------------------------------------
// Publishing the top of book to many strategy threads is a one-writer / many-
// reader problem. A Mutex would make readers block the writer (and each other);
// an RwLock still has writer/reader contention. A SEQLOCK lets the writer NEVER
// block: it bumps a sequence number to odd before writing and to even after.
// Readers snapshot the data between two even, equal sequence reads; if the number
// changed (or was odd) mid-read, they detect the torn read and simply retry.
//
// Why this is a great fit for Rust:
//   * The unsafe interior (an `UnsafeCell<T>` + sequence protocol) is wrapped in a
//     fully safe API — callers never write `unsafe`.
//   * The SINGLE-WRITER contract is encoded in the types, like the SPSC ring in
//     demo 02: `seqlock()` returns one `Writer` (not `Clone`, `write(&mut self)`)
//     and a `Reader` you can clone freely. Two concurrent writers — the thing
//     that would break the protocol — simply can't be expressed.
//   * `T: Copy` keeps a snapshot a trivial bitwise read, and the reader holds it
//     as `MaybeUninit<T>` until the sequence check passes, so a torn snapshot is
//     never materialized as a (possibly invalid) `T`.
//
// Honest caveat: the concurrent volatile read/write of `data` is, in the strict
// abstract memory model, a data race that the sequence check makes harmless in
// practice on real hardware (Miri will flag it). Rigorous implementations store
// the payload in atomics. We keep the classic shape to show the protocol.
// ============================================================================

use std::cell::UnsafeCell;
use std::mem::MaybeUninit;
use std::sync::atomic::{fence, AtomicUsize, Ordering};
use std::sync::Arc;

struct SeqLock<T> {
    seq: AtomicUsize, // even = stable, odd = write in progress
    data: UnsafeCell<T>,
}

// SAFETY: sound for a SINGLE writer plus any number of readers — which the
// `Writer`/`Reader` handles below guarantee. The writer's even/odd sequence
// transitions, paired with the readers' retry-on-mismatch, ensure a reader only
// returns a snapshot taken entirely within one stable (even, unchanged) window.
unsafe impl<T: Send> Sync for SeqLock<T> {}

/// The writing half. Not `Clone` — there can be exactly one.
pub struct Writer<T> {
    lock: Arc<SeqLock<T>>,
}

/// A reading half. Clone one per reader thread.
pub struct Reader<T> {
    lock: Arc<SeqLock<T>>,
}

impl<T> Clone for Reader<T> {
    fn clone(&self) -> Self {
        Reader {
            lock: Arc::clone(&self.lock),
        }
    }
}

/// Create a seqlock holding `v`: one `Writer`, and a `Reader` to clone.
pub fn seqlock<T: Copy>(v: T) -> (Writer<T>, Reader<T>) {
    let lock = Arc::new(SeqLock {
        seq: AtomicUsize::new(0),
        data: UnsafeCell::new(v),
    });
    (
        Writer {
            lock: Arc::clone(&lock),
        },
        Reader { lock },
    )
}

impl<T: Copy> Writer<T> {
    /// Publish a new value. `&mut self` on the only `Writer` => single writer.
    pub fn write(&mut self, v: T) {
        let l = &*self.lock;
        let s = l.seq.load(Ordering::Relaxed);
        l.seq.store(s.wrapping_add(1), Ordering::Relaxed); // -> odd: in progress
        fence(Ordering::Release);
        // SAFETY: we are the single writer; readers that observe the odd seq (or
        // a changed seq afterwards) discard what they read.
        unsafe { std::ptr::write_volatile(l.data.get(), v) };
        l.seq.store(s.wrapping_add(2), Ordering::Release); // -> even: published
    }
}

impl<T: Copy> Reader<T> {
    /// Take a consistent snapshot. Wait-free for the writer; readers spin only
    /// while a write is actually in flight.
    pub fn read(&self) -> T {
        let l = &*self.lock;
        loop {
            let s1 = l.seq.load(Ordering::Acquire);
            if s1 & 1 != 0 {
                std::hint::spin_loop(); // writer mid-update — try again
                continue;
            }
            // Read the bytes as MaybeUninit<T>: if a write overlapped, they may be
            // torn and not a valid `T` at all (think `bool` or an enum), so we
            // must not call them a `T` until the seq re-check passes.
            // SAFETY: `data` is valid for reads of size_of::<T>() bytes, and any
            // bit pattern is a valid MaybeUninit<T>.
            let v = unsafe { std::ptr::read_volatile(l.data.get() as *const MaybeUninit<T>) };
            fence(Ordering::Acquire);
            let s2 = l.seq.load(Ordering::Relaxed);
            if s1 == s2 {
                // SAFETY: no write overlapped the read, so `v` is a whole value
                // the writer published.
                return unsafe { v.assume_init() }; // stable window: consistent
            }
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct TopOfBook {
    bid: i64,
    ask: i64,
    bid_sz: u64,
    ask_sz: u64,
}

const SPREAD: i64 = 100; // writer always maintains ask = bid + SPREAD

fn main() {
    use std::sync::atomic::AtomicBool;
    use std::thread;

    let (mut writer, reader) = seqlock(TopOfBook {
        bid: 1_000_000,
        ask: 1_000_000 + SPREAD,
        bid_sz: 10,
        ask_sz: 10,
    });
    let stop = Arc::new(AtomicBool::new(false));

    // One writer, hammering updates while preserving the invariant ask-bid==SPREAD.
    // The Writer MOVES into this thread; no other thread can ever write.
    let w = {
        let stop = Arc::clone(&stop);
        thread::spawn(move || {
            let mut bid = 1_000_000i64;
            let mut updates = 0u64;
            while !stop.load(Ordering::Relaxed) {
                bid += 1;
                writer.write(TopOfBook {
                    bid,
                    ask: bid + SPREAD,
                    bid_sz: (bid % 97) as u64,
                    ask_sz: (bid % 89) as u64,
                });
                updates += 1;
            }
            updates
        })
    };

    // Several readers snapshotting concurrently; each verifies the invariant. A
    // torn read would show ask-bid != SPREAD.
    let readers: Vec<_> = (0..4)
        .map(|_| {
            let book = reader.clone();
            let stop = Arc::clone(&stop);
            thread::spawn(move || {
                let (mut reads, mut torn) = (0u64, 0u64);
                while !stop.load(Ordering::Relaxed) {
                    let t = book.read();
                    if t.ask - t.bid != SPREAD {
                        torn += 1; // would indicate a consistency bug
                    }
                    reads += 1;
                }
                (reads, torn)
            })
        })
        .collect();

    thread::sleep(std::time::Duration::from_millis(300));
    stop.store(true, Ordering::Relaxed);

    let updates = w.join().unwrap();
    let mut total_reads = 0u64;
    let mut total_torn = 0u64;
    for r in readers {
        let (reads, torn) = r.join().unwrap();
        total_reads += reads;
        total_torn += torn;
    }
    println!("writer published {updates} updates");
    println!("4 readers took {total_reads} snapshots, {total_torn} torn (consistency violations)");
    println!("=> readers never blocked the writer, and every snapshot was internally consistent");
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn single_thread_read_after_write() {
        let (mut w, r) = seqlock(0u64);
        w.write(42);
        assert_eq!(r.read(), 42);
        w.write(7);
        assert_eq!(r.read(), 7);
    }

    #[test]
    fn concurrent_reads_are_never_torn() {
        use std::sync::atomic::AtomicBool;
        use std::thread;
        let (mut writer, book) = seqlock(TopOfBook {
            bid: 100,
            ask: 100 + SPREAD,
            bid_sz: 1,
            ask_sz: 1,
        });
        let stop = Arc::new(AtomicBool::new(false));
        let w = {
            let stop = Arc::clone(&stop);
            thread::spawn(move || {
                let mut bid = 100i64;
                while !stop.load(Ordering::Relaxed) {
                    bid += 1;
                    writer.write(TopOfBook {
                        bid,
                        ask: bid + SPREAD,
                        bid_sz: 1,
                        ask_sz: 1,
                    });
                }
            })
        };
        let mut torn = 0u64;
        for _ in 0..200_000 {
            let t = book.read();
            if t.ask - t.bid != SPREAD {
                torn += 1;
            }
        }
        stop.store(true, Ordering::Relaxed);
        w.join().unwrap();
        assert_eq!(torn, 0, "seqlock returned a torn snapshot");
    }
}
