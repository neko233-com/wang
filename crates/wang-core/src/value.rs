use std::cell::RefCell;
use std::rc::Rc;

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
}

impl Value {
    pub fn str(value: impl Into<String>) -> Value {
        Value::Str(Rc::from(value.into()))
    }

    pub fn array(values: Vec<Value>) -> Value {
        Value::Array(Rc::new(RefCell::new(values)))
    }

    pub fn json(value: JsonValue) -> Value {
        Value::Json(Rc::new(RefCell::new(value)))
    }

    pub fn type_name(&self) -> String {
        match self {
            Value::Void => "void".to_string(),
            Value::Bool(_) => "bool".to_string(),
            Value::Int(_) => "i64".to_string(),
            Value::UInt(_) => "u64".to_string(),
            Value::Float(_) => "f64".to_string(),
            Value::Str(_) => "string".to_string(),
            Value::Json(_) => "json".to_string(),
            Value::Array(_) => "array".to_string(),
            Value::List(_) => "list".to_string(),
            Value::Map(_) => "map".to_string(),
            Value::Set(_) => "set".to_string(),
            Value::Queue(_) => "queue".to_string(),
            Value::Obj(obj) => obj.borrow().name.clone(),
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
        _ => false,
    }
}
