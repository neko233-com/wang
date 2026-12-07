use std::cell::{Cell, RefCell};
use std::collections::{HashMap, VecDeque};
use std::rc::{Rc, Weak};

use serde_json::Value as JsonValue;

#[derive(Clone, Debug)]
pub struct Obj {
    pub key: String,
    pub name: String,
    pub fields: Vec<(String, Value)>,
}

impl Obj {
    pub fn get(&self, name: &str) -> Option<&Value> {
        self.fields.iter().find(|(n, _)| n == name).map(|(_, v)| v)
    }

    pub fn get_mut(&mut self, name: &str) -> Option<&mut Value> {
        self.fields
            .iter_mut()
            .find(|(n, _)| n == name)
            .map(|(_, v)| v)
    }
}

/// A non-capturing reference to a module-level function.
#[derive(Clone, Debug)]
pub struct FnValue {
    pub module: usize,
    pub name: String,
}

#[derive(Clone, Debug)]
pub enum Value {
    Void,
    Bool(bool),
    Int(i64),
    UInt(u64),
    Float(f64),
    Str(Rc<str>),
    Json(Rc<RefCell<JsonValue>>),
    Array(Rc<RefCell<Vec<Value>>>),
    List(Rc<RefCell<Vec<Value>>>),
    Map(Rc<RefCell<Vec<(Value, Value)>>>),
    Set(Rc<RefCell<Vec<Value>>>),
    Queue(Rc<RefCell<std::collections::VecDeque<Value>>>),
    Obj(Rc<RefCell<Obj>>),
    Fn(Rc<FnValue>),
}

impl Value {
    pub fn str(value: impl Into<String>) -> Value {
        Value::Str(Rc::from(value.into()))
    }

    pub fn array(values: Vec<Value>) -> Value {
        let handle = Rc::new(RefCell::new(values));
        track(HeapSlot::Array(Rc::downgrade(&handle)));
        Value::Array(handle)
    }

    pub fn list(values: Vec<Value>) -> Value {
        let handle = Rc::new(RefCell::new(values));
        track(HeapSlot::List(Rc::downgrade(&handle)));
        Value::List(handle)
    }

    pub fn map(values: Vec<(Value, Value)>) -> Value {
        let handle = Rc::new(RefCell::new(values));
        track(HeapSlot::Map(Rc::downgrade(&handle)));
        Value::Map(handle)
    }

    pub fn set(values: Vec<Value>) -> Value {
        let handle = Rc::new(RefCell::new(values));
        track(HeapSlot::Set(Rc::downgrade(&handle)));
        Value::Set(handle)
    }

    pub fn queue(values: VecDeque<Value>) -> Value {
        let handle = Rc::new(RefCell::new(values));
        track(HeapSlot::Queue(Rc::downgrade(&handle)));
        Value::Queue(handle)
    }

    pub fn obj(object: Obj) -> Value {
        let handle = Rc::new(RefCell::new(object));
        track(HeapSlot::Obj(Rc::downgrade(&handle)));
        Value::Obj(handle)
    }

    pub fn fn_ref(module: usize, name: impl Into<String>) -> Value {
        Value::Fn(Rc::new(FnValue {
            module,
            name: name.into(),
        }))
    }

    pub fn json(value: JsonValue) -> Value {
        Value::Json(Rc::new(RefCell::new(value)))
    }

    pub fn type_name(&self) -> String {
        match self {
            Value::Void => "void".to_string(),
            Value::Bool(_) => "bool".to_string(),
            Value::Int(_) => "int".to_string(),
            Value::UInt(_) => "uint".to_string(),
            Value::Float(_) => "float64".to_string(),
            Value::Str(_) => "string".to_string(),
            Value::Json(_) => "json".to_string(),
            Value::Array(_) => "array".to_string(),
            Value::List(_) => "list".to_string(),
            Value::Map(_) => "map".to_string(),
            Value::Set(_) => "set".to_string(),
            Value::Queue(_) => "queue".to_string(),
            Value::Obj(obj) => obj.borrow().name.clone(),
            Value::Fn(_) => "fn".to_string(),
        }
    }

    pub fn display(&self) -> String {
        match self {
            Value::Void => String::new(),
            Value::Bool(v) => v.to_string(),
            Value::Int(v) => v.to_string(),
            Value::UInt(v) => v.to_string(),
            Value::Float(v) => format_float(*v),
            Value::Str(s) => s.to_string(),
            Value::Json(v) => serde_json::to_string(&*v.borrow()).unwrap_or_default(),
            Value::Array(items) => {
                let items = items.borrow();
                let inner: Vec<String> = items.iter().map(|v| v.display()).collect();
                format!("[{}]", inner.join(", "))
            }
            Value::List(items) => {
                let items = items.borrow();
                let inner: Vec<String> = items.iter().map(|v| v.display()).collect();
                format!("[{}]", inner.join(", "))
            }
            Value::Map(map) => {
                let map = map.borrow();
                let inner: Vec<String> = map
                    .iter()
                    .map(|(k, v)| format!("{}: {}", k.display(), v.display()))
                    .collect();
                format!("{{{}}}", inner.join(", "))
            }
            Value::Set(set) => {
                let set = set.borrow();
                let inner: Vec<String> = set.iter().map(|v| v.display()).collect();
                format!("{{{}}}", inner.join(", "))
            }
            Value::Queue(queue) => {
                let queue = queue.borrow();
                let inner: Vec<String> = queue.iter().map(|v| v.display()).collect();
                format!("<{}>", inner.join(", "))
            }
            Value::Obj(obj) => {
                let obj = obj.borrow();
                let inner: Vec<String> = obj
                    .fields
                    .iter()
                    .map(|(n, v)| format!("{}: {}", n, v.display()))
                    .collect();
                format!("{} {{ {} }}", obj.name, inner.join(", "))
            }
            Value::Fn(f) => format!("<fn {}>", f.name),
        }
    }

    pub fn as_i64(&self) -> Option<i64> {
        match self {
            Value::Int(v) => Some(*v),
            Value::UInt(v) => Some(*v as i64),
            Value::Float(v) => Some(*v as i64),
            _ => None,
        }
    }

    pub fn as_u64(&self) -> Option<u64> {
        match self {
            Value::UInt(v) => Some(*v),
            Value::Int(v) => Some(*v as u64),
            Value::Float(v) => Some(*v as u64),
            _ => None,
        }
    }

    pub fn as_f64(&self) -> Option<f64> {
        match self {
            Value::Int(v) => Some(*v as f64),
            Value::UInt(v) => Some(*v as f64),
            Value::Float(v) => Some(*v),
            _ => None,
        }
    }

    pub fn is_truthy_number(&self) -> Option<f64> {
        self.as_f64()
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct GcStats {
    pub live: usize,
    pub collected: usize,
}

type HeapArray = Rc<RefCell<Vec<Value>>>;
type HeapMap = Rc<RefCell<Vec<(Value, Value)>>>;
type HeapQueue = Rc<RefCell<VecDeque<Value>>>;
type HeapObj = Rc<RefCell<Obj>>;

enum HeapSlot {
    Array(Weak<RefCell<Vec<Value>>>),
    List(Weak<RefCell<Vec<Value>>>),
    Map(Weak<RefCell<Vec<(Value, Value)>>>),
    Set(Weak<RefCell<Vec<Value>>>),
    Queue(Weak<RefCell<VecDeque<Value>>>),
    Obj(Weak<RefCell<Obj>>),
}

thread_local! {
    static HEAP: RefCell<Vec<HeapSlot>> = RefCell::new(Vec::new());
    static ALLOCATED: Cell<usize> = const { Cell::new(0) };
    static GC_THRESHOLD: Cell<usize> = const { Cell::new(4096) };
}

fn track(slot: HeapSlot) {
    HEAP.with(|heap| heap.borrow_mut().push(slot));
    let due = ALLOCATED.with(|count| {
        let next = count.get() + 1;
        count.set(next);
        next >= GC_THRESHOLD.with(Cell::get)
    });
    if due {
        ALLOCATED.with(|count| count.set(0));
        // Automatic cycle collection at an allocation threshold. Reference
        // counting reclaims acyclic garbage immediately; this only sweeps
        // unreachable cycles.
        collect_cycles();
    }
}

enum Live {
    Array(HeapArray),
    List(HeapArray),
    Map(HeapMap),
    Set(HeapArray),
    Queue(HeapQueue),
    Obj(HeapObj),
}

impl HeapSlot {
    fn upgrade(&self) -> Option<Live> {
        match self {
            HeapSlot::Array(weak) => weak.upgrade().map(Live::Array),
            HeapSlot::List(weak) => weak.upgrade().map(Live::List),
            HeapSlot::Map(weak) => weak.upgrade().map(Live::Map),
            HeapSlot::Set(weak) => weak.upgrade().map(Live::Set),
            HeapSlot::Queue(weak) => weak.upgrade().map(Live::Queue),
            HeapSlot::Obj(weak) => weak.upgrade().map(Live::Obj),
        }
    }

    fn is_alive(&self) -> bool {
        match self {
            HeapSlot::Array(weak)
            | HeapSlot::List(weak)
            | HeapSlot::Set(weak) => weak.strong_count() > 0,
            HeapSlot::Map(weak) => weak.strong_count() > 0,
            HeapSlot::Queue(weak) => weak.strong_count() > 0,
            HeapSlot::Obj(weak) => weak.strong_count() > 0,
        }
    }
}

impl Live {
    fn pointer(&self) -> usize {
        match self {
            Live::Array(rc) | Live::List(rc) | Live::Set(rc) => {
                Rc::as_ptr(rc) as *const () as usize
            }
            Live::Map(rc) => Rc::as_ptr(rc) as *const () as usize,
            Live::Queue(rc) => Rc::as_ptr(rc) as *const () as usize,
            Live::Obj(rc) => Rc::as_ptr(rc) as *const () as usize,
        }
    }

    /// Strong count minus the snapshot handle held by the collector itself.
    fn external_strong(&self) -> usize {
        let strong = match self {
            Live::Array(rc) | Live::List(rc) | Live::Set(rc) => Rc::strong_count(rc),
            Live::Map(rc) => Rc::strong_count(rc),
            Live::Queue(rc) => Rc::strong_count(rc),
            Live::Obj(rc) => Rc::strong_count(rc),
        };
        strong.saturating_sub(1)
    }

    fn edges(&self, by_ptr: &HashMap<usize, usize>) -> Vec<usize> {
        let mut edges = Vec::new();
        let mut push = |value: &Value| {
            if let Some(ptr) = heap_pointer(value) {
                if let Some(&index) = by_ptr.get(&ptr) {
                    edges.push(index);
                }
            }
        };
        match self {
            Live::Array(rc) | Live::List(rc) | Live::Set(rc) => {
                if let Ok(values) = rc.try_borrow() {
                    for value in values.iter() {
                        push(value);
                    }
                }
            }
            Live::Map(rc) => {
                if let Ok(entries) = rc.try_borrow() {
                    for (key, value) in entries.iter() {
                        push(key);
                        push(value);
                    }
                }
            }
            Live::Queue(rc) => {
                if let Ok(values) = rc.try_borrow() {
                    for value in values.iter() {
                        push(value);
                    }
                }
            }
            Live::Obj(rc) => {
                if let Ok(object) = rc.try_borrow() {
                    for (_, value) in object.fields.iter() {
                        push(value);
                    }
                }
            }
        }
        edges
    }

    /// A mutable borrow held by the interpreter means edges cannot be fully
    /// inspected; the collector must abort rather than risk clearing a live
    /// child that is only reachable through the borrowed container.
    fn can_inspect(&self) -> bool {
        match self {
            Live::Array(rc) | Live::List(rc) | Live::Set(rc) => rc.try_borrow().is_ok(),
            Live::Map(rc) => rc.try_borrow().is_ok(),
            Live::Queue(rc) => rc.try_borrow().is_ok(),
            Live::Obj(rc) => rc.try_borrow().is_ok(),
        }
    }

    fn clear(&self) -> bool {        match self {
            Live::Array(rc) | Live::List(rc) | Live::Set(rc) => {
                if let Ok(mut values) = rc.try_borrow_mut() {
                    let had = !values.is_empty();
                    values.clear();
                    return had;
                }
            }
            Live::Map(rc) => {
                if let Ok(mut entries) = rc.try_borrow_mut() {
                    let had = !entries.is_empty();
                    entries.clear();
                    return had;
                }
            }
            Live::Queue(rc) => {
                if let Ok(mut values) = rc.try_borrow_mut() {
                    let had = !values.is_empty();
                    values.clear();
                    return had;
                }
            }
            Live::Obj(rc) => {
                if let Ok(mut object) = rc.try_borrow_mut() {
                    let had = !object.fields.is_empty();
                    object.fields.clear();
                    return had;
                }
            }
        }
        false
    }
}

fn heap_pointer(value: &Value) -> Option<usize> {
    match value {
        Value::Array(rc) | Value::List(rc) | Value::Set(rc) => {
            Some(Rc::as_ptr(rc) as *const () as usize)
        }
        Value::Map(rc) => Some(Rc::as_ptr(rc) as *const () as usize),
        Value::Queue(rc) => Some(Rc::as_ptr(rc) as *const () as usize),
        Value::Obj(rc) => Some(Rc::as_ptr(rc) as *const () as usize),
        _ => None,
    }
}

/// Synchronous trial-deletion cycle collector.
///
/// Objects with no external strong reference are marked; unreachable cycles are
/// broken by clearing their containers. The algorithm is O(live heap). It runs
/// automatically once per 4096 tracked allocations, or explicitly via
/// `gc.collect()`; ordinary gameplay frames pay nothing between sweeps.
/// Number of live tracked heap slots, without running a collection.
///
/// This is an O(live heap) read used by `wang analysis`; it only upgrades
/// weak handles and never clears containers.
pub fn heap_live_count() -> usize {
    HEAP.with(|heap| heap.borrow().iter().filter(|slot| slot.is_alive()).count())
}

pub fn collect_cycles() -> GcStats {    let mut live = Vec::new();
    HEAP.with(|heap| {
        let mut slots = heap.borrow_mut();
        slots.retain(HeapSlot::is_alive);
        for slot in slots.iter() {
            if let Some(object) = slot.upgrade() {
                live.push(object);
            }
        }
    });
    let count = live.len();
    if count == 0 {
        return GcStats { live: 0, collected: 0 };
    }
    if live.iter().any(|object| !object.can_inspect()) {
        // A container is borrowed by the interpreter (e.g. mid-`push`).
        // Skip this sweep; the next allocation threshold retries.
        return GcStats { live: count, collected: 0 };
    }

    let mut by_ptr = HashMap::with_capacity(count);
    for (index, object) in live.iter().enumerate() {
        by_ptr.insert(object.pointer(), index);
    }

    let mut internal = vec![0usize; count];
    let mut edges = vec![Vec::new(); count];
    for (index, object) in live.iter().enumerate() {
        let out = object.edges(&by_ptr);
        for &target in &out {
            internal[target] += 1;
        }
        edges[index] = out;
    }

    let mut marked = vec![false; count];
    let mut stack = Vec::new();
    for (index, object) in live.iter().enumerate() {
        if object.external_strong() > internal[index] {
            marked[index] = true;
            stack.push(index);
        }
    }
    while let Some(index) = stack.pop() {
        for &target in &edges[index] {
            if !marked[target] {
                marked[target] = true;
                stack.push(target);
            }
        }
    }

    let mut collected = 0;
    for (index, object) in live.iter().enumerate() {
        if !marked[index] && object.clear() {
            collected += 1;
        }
    }
    GcStats {
        live: count - collected,
        collected,
    }
}

pub fn format_float(v: f64) -> String {
    if v.is_nan() {
        return "NaN".to_string();
    }
    if v.is_infinite() {
        return if v.is_sign_negative() { "-Inf".to_string() } else { "Inf".to_string() };
    }
    if v.fract() == 0.0 && v.abs() < 1e16 {
        format!("{:.1}", v)
    } else {
        let s = format!("{}", v);
        s
    }
}

/// Structural equality, with a depth limit to keep cyclic structures safe.
pub fn values_equal(a: &Value, b: &Value) -> bool {
    equal_depth(a, b, 0)
}

fn equal_depth(a: &Value, b: &Value, depth: usize) -> bool {
    if depth > 32 {
        return false;
    }
    match (a, b) {
        (Value::Void, Value::Void) => true,
        (Value::Bool(a), Value::Bool(b)) => a == b,
        (Value::Int(a), Value::Int(b)) => a == b,
        (Value::UInt(a), Value::UInt(b)) => a == b,
        (Value::Float(a), Value::Float(b)) => a == b,
        (Value::Int(a), Value::UInt(b)) => *a >= 0 && *a as u64 == *b,
        (Value::UInt(a), Value::Int(b)) => *b >= 0 && *a == *b as u64,
        (Value::Int(a), Value::Float(b)) => *a as f64 == *b,
        (Value::Float(a), Value::Int(b)) => *a == *b as f64,
        (Value::Float(a), Value::UInt(b)) => *a == *b as f64,
        (Value::UInt(a), Value::Float(b)) => *a as f64 == *b,
        (Value::Str(a), Value::Str(b)) => a == b,
        (Value::Json(a), Value::Json(b)) => *a.borrow() == *b.borrow(),
        (Value::Array(a), Value::Array(b)) => {
            if Rc::ptr_eq(a, b) {
                return true;
            }
            let a = a.borrow();
            let b = b.borrow();
            a.len() == b.len()
                && a.iter()
                    .zip(b.iter())
                    .all(|(x, y)| equal_depth(x, y, depth + 1))
        }
        (Value::List(a), Value::List(b)) => {
            if Rc::ptr_eq(a, b) {
                return true;
            }
            let a = a.borrow();
            let b = b.borrow();
            a.len() == b.len()
                && a.iter()
                    .zip(b.iter())
                    .all(|(x, y)| equal_depth(x, y, depth + 1))
        }
        (Value::Map(a), Value::Map(b)) => {
            if Rc::ptr_eq(a, b) {
                return true;
            }
            let a = a.borrow();
            let b = b.borrow();
            a.len() == b.len()
                && a.iter().all(|(ak, av)| {
                    b.iter()
                        .find(|(bk, _)| equal_depth(ak, bk, depth + 1))
                        .map(|(_, bv)| equal_depth(av, bv, depth + 1))
                        .unwrap_or(false)
                })
        }
        (Value::Set(a), Value::Set(b)) => {
            if Rc::ptr_eq(a, b) {
                return true;
            }
            let a = a.borrow();
            let b = b.borrow();
            a.len() == b.len()
                && a.iter()
                    .all(|x| b.iter().any(|y| equal_depth(x, y, depth + 1)))
        }
        (Value::Queue(a), Value::Queue(b)) => {
            if Rc::ptr_eq(a, b) {
                return true;
            }
            let a = a.borrow();
            let b = b.borrow();
            a.len() == b.len()
                && a.iter()
                    .zip(b.iter())
                    .all(|(x, y)| equal_depth(x, y, depth + 1))
        }
        (Value::Obj(a), Value::Obj(b)) => {
            if Rc::ptr_eq(a, b) {
                return true;
            }
            let a = a.borrow();
            let b = b.borrow();
            a.key == b.key
                && a.fields.len() == b.fields.len()
                && a.fields.iter().all(|(name, av)| {
                    b.get(name)
                        .map(|bv| equal_depth(av, bv, depth + 1))
                        .unwrap_or(false)
                })
        }
        (Value::Fn(a), Value::Fn(b)) => a.module == b.module && a.name == b.name,
        _ => false,
    }
}
