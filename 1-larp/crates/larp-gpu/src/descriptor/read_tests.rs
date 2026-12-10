use std::cell::{Cell, RefCell};
use std::sync::mpsc::{Sender, channel};
use std::time::Duration;

#[derive(Debug, PartialEq)]
enum Step {
    Slept { spins: u32, duration: Duration },
    Copied,
}

thread_local! {
    static SPINS: Cell<u32> = const { Cell::new(0) };
    static STEPS: RefCell<Option<Sender<(Step, Sender<()>)>>> = const { RefCell::new(None) };
}

// Only the instrumented reader pauses. Dropping the reply lets it continue.
fn pause_at(step: Step) {
    STEPS.with_borrow(|steps| {
        if let Some(steps) = steps {
            let (resume, wait) = channel();
            if steps.send((step, resume)).is_ok() {
                let _ = wait.recv();
            }
        }
    });
}

pub(super) fn spin_loop() {
    std::hint::spin_loop();
    SPINS.set(SPINS.get().saturating_add(1));
}

pub(super) fn sleep(duration: Duration) {
    std::thread::sleep(duration);
    pause_at(Step::Slept {
        spins: SPINS.replace(0),
        duration,
    });
}

pub(super) fn read_words<const N: usize>(handle: u64) -> [u32; N] {
    let words = super::read_words(handle);
    pause_at(Step::Copied);
    words
}

#[test]
fn contended_reader_retries_until_the_record_is_published() {
    #[repr(align(32))]
    struct Slot([u32; 8]);
    let mut slot = Slot([0; 8]);
    let record = &raw mut slot.0;
    let handle = record as u64;
    let first = [1; 8];
    let last = [2; 8];

    std::thread::scope(|scope| {
        let (steps, events) = channel();
        let next = || {
            events
                .recv_timeout(Duration::from_secs(10))
                .expect("reader did not reach checkpoint")
        };
        let writer = super::writing(handle);
        // SAFETY: this aligned slot outlives the reader; it has not started yet.
        unsafe { (*record)[0] = first[0] };
        let reader = scope.spawn(move || {
            STEPS.set(Some(steps));
            super::read_record::<8>(handle)
        });

        let (step, resume) = next();
        assert_eq!(
            step,
            Step::Slept {
                spins: super::READ_SPINS,
                duration: Duration::from_millis(1)
            }
        );
        // SAFETY: the reader is paused after sleeping. Finish the partial record.
        unsafe { record.write(first) };
        drop(writer);
        drop(resume);

        // Other tests may briefly write a different slot in the same stripe.
        let resume = loop {
            let (step, resume) = next();
            if step == Step::Copied {
                break resume;
            }
        };
        let writer = super::writing(handle);
        // SAFETY: the reader copied the first record and is paused before validation.
        unsafe { record.write(last) };
        drop(writer);
        drop(events);
        drop(resume);
        assert_eq!(reader.join().unwrap(), last);
    });
}

#[test]
fn stripes_asked_for_are_a_power_of_two_in_range() {
    use super::{STRIPES, stripes_said};
    assert_eq!(STRIPES, 4096);
    assert_eq!(stripes_said(None), STRIPES);
    assert_eq!(stripes_said(Some("")), STRIPES);
    assert_eq!(stripes_said(Some("64")), 64);
    assert_eq!(stripes_said(Some(" 1024 ")), 1024);
    assert_eq!(stripes_said(Some("4096")), 4096);
    // Not a power of two, out of range, not a number: the default.
    for said in ["100", "32", "8192", "0", "many"] {
        assert_eq!(stripes_said(Some(said)), STRIPES, "{said}");
    }
}

#[test]
fn a_direct_read_gives_the_words_the_read_by_the_stripe_gives() {
    #[repr(align(32))]
    struct Slot([u32; 8]);
    let slot = Slot([super::VIEW_TAG, 7, 9, 1, 2, 3, 4, 5]);
    let handle = &raw const slot.0 as u64;
    let words = super::direct_record(handle);
    assert_eq!(words, slot.0);
    assert_eq!(words, super::read_record::<8>(handle));
    // What the words name is what the record read by its stripe names.
    let (direct, striped) = (super::record_of(&words), super::staged_record(handle));
    assert_eq!(direct.map(|r| (r.i, r.generation, r.carried)), striped.map(|r| (r.i, r.generation, r.carried)));
    // No view's record: neither a staged record nor a view.
    let none = Slot([0; 8]);
    let words = super::direct_record(&raw const none.0 as u64);
    assert!(super::record_of(&words).is_none() && super::view_of(&words).is_none());
}

#[test]
fn a_write_at_a_record_another_thread_read_direct_is_seen() {
    use super::direct_seen::{read, written};
    #[repr(align(32))]
    struct Slot([u32; 8]);
    let slots = [const { Slot([0; 8]) }; 2];
    let (handle, other) = (&raw const slots[0].0 as u64, &raw const slots[1].0 as u64);
    // Nothing read there yet: no write of it counts.
    assert!(!std::thread::scope(|s| s.spawn(|| written(handle)).join().unwrap()));
    read(handle);
    // The reader's own write (a table it fills again) does not count;
    // another thread's just after does, at that record only.
    assert!(!written(handle));
    let (there, beside) = std::thread::scope(|s| s.spawn(|| (written(handle), written(other))).join().unwrap());
    assert!(there && !beside);
}
