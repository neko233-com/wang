//! Windows VM only. The System observer belongs to this one integration image,
//! not wang-core. Count requests, not the OS heap size. Collect on the calling
//! thread only: the fixture makes no tasks, callbacks or host I/O.
#![cfg(all(target_os = "windows", target_arch = "x86_64", target_env = "msvc"))]

use std::alloc::{GlobalAlloc, Layout, System};
use std::cell::{Cell, RefCell};
use std::collections::BTreeMap;
use std::mem::size_of;
use std::rc::Rc;
use wang_core::{driver::build_sources, BufferHost, Value, Vm};

const SOURCE: &str = include_str!("support/float32_column_storage.wang.txt");
const ROWS: usize = 1_000_000;
const PAYLOAD: usize = 4_000_000;
const LIMIT: usize = 32_768;

// old=0 for fresh allocations; new=0 for deallocation. Addresses are only
// compared as integers, never converted back to pointers or dereferenced.
struct Event {
    old: usize,
    new: usize,
    bytes: usize,
}

thread_local! {
    static ACTIVE: Cell<bool> = const { Cell::new(false) };
    static LOST: Cell<bool> = const { Cell::new(false) };
    static LOG: RefCell<Vec<Event>> = const { RefCell::new(Vec::new()) };
}

fn record(old: usize, new: usize, bytes: usize) {
    // A const, no-Drop native TLS flag also keeps unrelated threads and TLS
    // destruction off the logging path. No formatting, locks or growth here.
    if !ACTIVE.try_with(Cell::get).unwrap_or(false) {
        return;
    }
    let logged = LOG.try_with(|cell| {
        let Ok(mut events) = cell.try_borrow_mut() else {
            return false;
        };
        if events.len() >= LIMIT || events.len() >= events.capacity() {
            return false;
        }
        events.push(Event { old, new, bytes });
        true
    });
    if !logged.unwrap_or(false) || (bytes != 0 && new == 0) {
        let _ = LOST.try_with(|flag| flag.set(true));
    }
}

#[global_allocator]
static SYSTEM: ObservedSystem = ObservedSystem;

struct ObservedSystem;

// SAFETY: every request, layout and pointer passes unchanged to System.
// Logging cannot unwind or retain references to the observed allocations.
unsafe impl GlobalAlloc for ObservedSystem {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        let ptr = unsafe { System.alloc(layout) };
        record(0, ptr as usize, layout.size());
        ptr
    }

    unsafe fn alloc_zeroed(&self, layout: Layout) -> *mut u8 {
        let ptr = unsafe { System.alloc_zeroed(layout) };
        record(0, ptr as usize, layout.size());
        ptr
    }

    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        let old = ptr as usize;
        unsafe { System.dealloc(ptr, layout) };
        record(old, 0, 0);
    }

    unsafe fn realloc(&self, ptr: *mut u8, layout: Layout, size: usize) -> *mut u8 {
        let old = ptr as usize;
        let next = unsafe { System.realloc(ptr, layout, size) };
        record(old, next as usize, size);
        next
    }
}

struct Disarm;
impl Drop for Disarm {
    fn drop(&mut self) {
        ACTIVE.with(|flag| flag.set(false));
    }
}

fn observe<T>(rows: usize, phase: &str, action: impl FnOnce() -> T) -> (T, Vec<Event>) {
    assert!(!ACTIVE.with(Cell::get));
    LOG.with(|cell| *cell.borrow_mut() = Vec::with_capacity(LIMIT));
    LOST.with(|flag| flag.set(false));
    let result = {
        let _guard = Disarm;
        ACTIVE.with(|flag| flag.set(true));
        action()
    };
    assert!(!LOST.with(Cell::get), "incomplete allocation trace: {phase}");
    let events = LOG.with(RefCell::take);
    let allocs = events.iter().filter(|e| e.old == 0).count();
    let frees = events.iter().filter(|e| e.new == 0).count();
    let resizes = events.len() - allocs - frees;
    let max = events.iter().map(|e| e.bytes).max().unwrap_or(0);
    println!(
        "vm-calls rows={rows} phase={phase} alloc={allocs} realloc={resizes} \
         free={frees} max_request={max}"
    );
    (result, events)
}

// Keep only requests still live at return. An input allocated before the
// interval (e.g. the argument Vec) can be released inside it. It never
// contributes to column storage. A realloc replaces even an in-place entry.
fn returned(events: &[Event]) -> BTreeMap<usize, usize> {
    let mut live = BTreeMap::new();
    for e in events {
        if e.old != 0 {
            live.remove(&e.old);
        }
        if e.new != 0 {
            assert!(live.insert(e.new, e.bytes).is_none());
        }
    }
    live
}

type Buffer = Rc<RefCell<Vec<u8>>>;

#[derive(Debug, PartialEq)]
struct Metadata {
    bytes_rc: usize,
    object_rc: usize,
    fields: usize,
    names: usize,
}

fn identify(column: &Value, rows: usize, events: &[Event]) -> (Buffer, Metadata) {
    let Value::Obj(owner) = column else {
        panic!("expected the column object");
    };
    let object = owner.borrow();
    assert_eq!(object.name, "Float32Column");
    assert_eq!(object.fields.len(), 2);
    assert!(matches!(object.get("rows"), Some(Value::Int(n)) if *n == rows as i64));
    let Some(Value::Bytes(buffer)) = object.get("data") else {
        panic!("expected bytes");
    };
    let data = buffer.borrow();
    let len = data.len();
    let cap = data.capacity();
    assert_eq!(len, rows * size_of::<f32>());
    assert_eq!(cap, len);
    assert!(data.iter().all(|&v| v == 0));

    let live = returned(events);
    let mut owned = BTreeMap::new();
    // Rc::as_ptr points inside its allocation. Find that enclosing request;
    // do not assume an Rc prefix size or a field offset. Reject overlap
    // between two supposedly independent allocations.
    let mut claim = |address: usize, span: usize| {
        assert!(span > 0);
        let (&base, &size) = live.range(..=address).next_back().expect("missing request");
        assert!(address.checked_add(span).unwrap() <= base.checked_add(size).unwrap());
        assert!(owned.insert(base, size).is_none(), "overlapping roles");
        size
    };
    let payload = claim(data.as_ptr() as usize, cap);
    assert_eq!(payload, len);
    let bytes_rc = claim(Rc::as_ptr(buffer) as usize, size_of::<RefCell<Vec<u8>>>());
    let object_rc = claim(
        Rc::as_ptr(owner) as usize,
        size_of::<RefCell<wang_core::value::Obj>>(),
    );
    let fields = claim(
        object.fields.as_ptr() as usize,
        object.fields.capacity() * size_of::<(String, Value)>(),
    );
    let mut names = claim(object.key.as_ptr() as usize, object.key.capacity());
    names += claim(object.name.as_ptr() as usize, object.name.capacity());
    for (name, _) in &object.fields {
        names += claim(name.as_ptr() as usize, name.capacity());
    }
    assert_eq!(owned.len(), 8); // data, 2 Rc blocks, field slots, 4 names
    // A retained request count is not a count of all calls: resizing these
    // blocks during construction would require separate attribution.
    for &base in owned.keys() {
        let new = events.iter().rev().find(|e| e.new == base).unwrap();
        assert_eq!(new.old, 0, "retained block was reallocated");
    }
    let fixed = bytes_rc + object_rc + fields + names;
    assert_eq!(owned.values().sum::<usize>(), fixed + payload);
    let vec_header = size_of::<Vec<u8>>(); // embedded in bytes_rc, not additive
    let other_live = live.len() - owned.len();
    println!(
        "vm-column rows={rows} len={len} cap={cap} request={payload} \
         vec_header_within_rc={vec_header} bytes_rc={bytes_rc} object_rc={object_rc} \
         fields={fields} names={names} fixed={fixed} owned_requests={} other_live={other_live}",
        owned.len()
    );
    if rows == ROWS {
        assert_eq!(payload, PAYLOAD);
        assert_eq!(events.iter().filter(|e| e.bytes >= PAYLOAD).count(), 1);
        assert_eq!(events.iter().map(|e| e.bytes).max(), Some(PAYLOAD));
    }
    (Rc::clone(buffer), Metadata { bytes_rc, object_rc, fields, names })
}

fn sample(vm: &mut Vm<BufferHost>, rows: usize) -> Metadata {
    // Prepare every argument array outside the observed interval.
    let args = vec![Value::Int(rows as i64)];
    let (returned, events) = observe(rows, "make", || vm.run_function(0, "make", args));
    let column = returned.unwrap();
    let (buffer, metadata) = identify(&column, rows, &events);
    let address = buffer.borrow().as_ptr() as usize;
    for phase in ["write_samples", "read_samples"] {
        let args = vec![column.clone()];
        let (result, calls) = observe(rows, phase, || vm.run_function(0, phase, args));
        result.unwrap();
        assert!(calls.iter().all(|e| e.old != address && e.bytes < PAYLOAD));
        let Value::Obj(owner) = &column else {
            unreachable!()
        };
        assert!(matches!(
            owner.borrow().get("data"), Some(Value::Bytes(b)) if Rc::ptr_eq(b, &buffer)
        ));
        let data = buffer.borrow();
        assert_eq!(data.as_ptr() as usize, address);
        assert_eq!((data.len(), data.capacity()), (rows * 4, rows * 4));
        let mid = (rows / 2) * 4;
        let last = data.len() - 4;
        assert_eq!(&data[..4], &1.5f32.to_le_bytes());
        assert_eq!(&data[mid..mid + 4], &(-12.5f32).to_le_bytes());
        assert_eq!(&data[last..], &(-0.0f32).to_le_bytes());
        assert!(data[4..mid].iter().chain(&data[mid + 4..last]).all(|&v| v == 0));
    }
    metadata
}

#[test]
fn float32_column_backing_and_headers_are_separate_from_vm_traffic() {
    let project = build_sources("main.wang", &[("main.wang".into(), SOURCE.into())]).unwrap();
    let mut vm = Vm::new(BufferHost::new());
    vm.load(project, false).unwrap();
    let control = sample(&mut vm, 5);
    assert_eq!(sample(&mut vm, ROWS), control);
}
