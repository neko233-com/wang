use std::cell::RefCell;
use std::rc::Rc;

use serde_json::{Map as JsonMap, Value as JsonValue};

use crate::host::Host;
use crate::interp::{RuntimeError, Vm};
use crate::source::Span;
use crate::value::{values_equal, Value};

type R<T> = Result<T, RuntimeError>;

fn err(module: usize, span: Span, message: impl Into<String>) -> RuntimeError {
    RuntimeError::new(module, span, message)
}

fn arg(args: &[Value], index: usize, module: usize, span: Span) -> R<Value> {
    args.get(index)
        .cloned()
        .ok_or_else(|| err(module, span, format!("missing argument #{}", index + 1)))
}

fn as_str(value: &Value, module: usize, span: Span) -> R<String> {
    match value {
        Value::Str(s) => Ok(s.to_string()),
        other => Err(err(
            module,
            span,
            format!("expected `string`, found `{}`", other.type_name()),
        )),
    }
}

fn as_i64(value: &Value, module: usize, span: Span) -> R<i64> {
    value.as_i64().ok_or_else(|| {
        err(
            module,
            span,
            format!("expected an integer, found `{}`", value.type_name()),
        )
    })
}

fn as_f64(value: &Value, module: usize, span: Span) -> R<f64> {
    value.as_f64().ok_or_else(|| {
        err(
            module,
            span,
            format!("expected a number, found `{}`", value.type_name()),
        )
    })
}

fn as_bool(value: &Value, module: usize, span: Span) -> R<bool> {
    match value {
        Value::Bool(b) => Ok(*b),
        other => Err(err(
            module,
            span,
            format!("expected `bool`, found `{}`", other.type_name()),
        )),
    }
}

fn as_json(value: &Value, module: usize, span: Span) -> R<Rc<RefCell<JsonValue>>> {
    match value {
        Value::Json(v) => Ok(v.clone()),
        other => Err(err(
            module,
            span,
            format!("expected `json`, found `{}`", other.type_name()),
        )),
    }
}

pub fn call_builtin<H: Host>(
    vm: &mut Vm<H>,
    name: &str,
    args: Vec<Value>,
    module: usize,
    span: Span,
) -> Result<Value, RuntimeError> {
    match name {
        "io.print" | "io.println" | "io.eprintln" => {
            let value = arg(&args, 0, module, span)?;
            let mut text = value.display();
            if name != "io.print" {
                text.push('\n');
            }
            if name == "io.eprintln" {
                vm.host().eprint(&text);
            } else {
                vm.host().print(&text);
            }
            Ok(Value::Void)
        }
        "io.read_line" => Ok(Value::str(vm.host().read_line().unwrap_or_default())),
        "io.flush" => Ok(Value::Void),
        "math.abs" => Ok(Value::Float(as_f64(&arg(&args, 0, module, span)?, module, span)?.abs())),
        "math.sqrt" => Ok(Value::Float(as_f64(&arg(&args, 0, module, span)?, module, span)?.sqrt())),
        "math.floor" => Ok(Value::Float(as_f64(&arg(&args, 0, module, span)?, module, span)?.floor())),
        "math.ceil" => Ok(Value::Float(as_f64(&arg(&args, 0, module, span)?, module, span)?.ceil())),
        "math.round" => Ok(Value::Float(as_f64(&arg(&args, 0, module, span)?, module, span)?.round())),
        "math.sin" => Ok(Value::Float(as_f64(&arg(&args, 0, module, span)?, module, span)?.sin())),
        "math.cos" => Ok(Value::Float(as_f64(&arg(&args, 0, module, span)?, module, span)?.cos())),
        "math.tan" => Ok(Value::Float(as_f64(&arg(&args, 0, module, span)?, module, span)?.tan())),
        "math.log" => Ok(Value::Float(as_f64(&arg(&args, 0, module, span)?, module, span)?.ln())),
        "math.exp" => Ok(Value::Float(as_f64(&arg(&args, 0, module, span)?, module, span)?.exp())),
        "math.atan2" => {
            let a = as_f64(&arg(&args, 0, module, span)?, module, span)?;
            let b = as_f64(&arg(&args, 1, module, span)?, module, span)?;
            Ok(Value::Float(a.atan2(b)))
        }
        "math.pow" => {
            let a = as_f64(&arg(&args, 0, module, span)?, module, span)?;
            let b = as_f64(&arg(&args, 1, module, span)?, module, span)?;
            Ok(Value::Float(a.powf(b)))
        }
        "math.min" => {
            let a = as_f64(&arg(&args, 0, module, span)?, module, span)?;
            let b = as_f64(&arg(&args, 1, module, span)?, module, span)?;
            Ok(Value::Float(a.min(b)))
        }
        "math.max" => {
            let a = as_f64(&arg(&args, 0, module, span)?, module, span)?;
            let b = as_f64(&arg(&args, 1, module, span)?, module, span)?;
            Ok(Value::Float(a.max(b)))
        }
        "math.iabs" => Ok(Value::Int(as_i64(&arg(&args, 0, module, span)?, module, span)?.wrapping_abs())),
        "math.imin" => {
            let a = as_i64(&arg(&args, 0, module, span)?, module, span)?;
            let b = as_i64(&arg(&args, 1, module, span)?, module, span)?;
            Ok(Value::Int(a.min(b)))
        }
        "math.imax" => {
            let a = as_i64(&arg(&args, 0, module, span)?, module, span)?;
            let b = as_i64(&arg(&args, 1, module, span)?, module, span)?;
            Ok(Value::Int(a.max(b)))
        }
        "math.pi" => Ok(Value::Float(std::f64::consts::PI)),
        "math.random" => Ok(Value::Float(vm.random_f64())),
        "time.now_ms" => Ok(Value::Int(vm.host().now_ms())),
        "time.sleep_ms" => {
            let ms = as_i64(&arg(&args, 0, module, span)?, module, span)?;
            vm.host().sleep_ms(ms.max(0) as u64);
            Ok(Value::Void)
        }
        "random.int" => {
            let min = as_i64(&arg(&args, 0, module, span)?, module, span)?;
            let max = as_i64(&arg(&args, 1, module, span)?, module, span)?;
            if max <= min {
                return Ok(Value::Int(min));
            }
            let range = (max - min) as u64;
            Ok(Value::Int(min + (vm.random_u64() % range) as i64))
        }
        "random.float" => Ok(Value::Float(vm.random_f64())),
        "len" => {
            let value = arg(&args, 0, module, span)?;
            match value {
                Value::Str(s) => Ok(Value::Int(s.chars().count() as i64)),
                Value::Array(items) => Ok(Value::Int(items.borrow().len() as i64)),
                Value::List(items) => Ok(Value::Int(items.borrow().len() as i64)),
                Value::Map(map) => Ok(Value::Int(map.borrow().len() as i64)),
                Value::Set(set) => Ok(Value::Int(set.borrow().len() as i64)),
                Value::Queue(queue) => Ok(Value::Int(queue.borrow().len() as i64)),
                Value::Json(json) => {
                    let json = json.borrow();
                    Ok(Value::Int(
                        json.as_array()
                            .map(|a| a.len())
                            .or_else(|| json.as_object().map(|o| o.len()))
                            .or_else(|| json.as_str().map(|s| s.chars().count()))
                            .unwrap_or(0) as i64,
                    ))
                }
                other => Err(err(
                    module,
                    span,
                    format!("`len` does not support `{}`", other.type_name()),
                )),
            }
        }
        "to_string" => Ok(Value::str(arg(&args, 0, module, span)?.display())),
        "parse_i32" => {
            let s = as_str(&arg(&args, 0, module, span)?, module, span)?;
            s.trim()
                .parse::<i32>()
                .map(|v| Value::Int(v as i64))
                .map_err(|_| err(module, span, format!("cannot parse `{}` as i32", s)))
        }
        "parse_i64" => {
            let s = as_str(&arg(&args, 0, module, span)?, module, span)?;
            s.trim()
                .parse::<i64>()
                .map(Value::Int)
                .map_err(|_| err(module, span, format!("cannot parse `{}` as i64", s)))
        }
        "parse_f64" => {
            let s = as_str(&arg(&args, 0, module, span)?, module, span)?;
            s.trim()
                .parse::<f64>()
                .map(Value::Float)
                .map_err(|_| err(module, span, format!("cannot parse `{}` as f64", s)))
        }
        "panic" => Err(err(
            module,
            span,
            as_str(&arg(&args, 0, module, span)?, module, span)?,
        )),
        "assert" => {
            let ok = as_bool(&arg(&args, 0, module, span)?, module, span)?;
            if ok {
                Ok(Value::Void)
            } else {
                Err(err(module, span, "assertion failed"))
            }
        }
        "assert_eq" => {
            let a = arg(&args, 0, module, span)?;
            let b = arg(&args, 1, module, span)?;
            if values_equal(&a, &b) {
                Ok(Value::Void)
            } else {
                Err(err(
                    module,
                    span,
                    format!(
                        "assertion failed: `{}` != `{}`",
                        a.display(),
                        b.display()
                    ),
                ))
            }
        }
        "reflect.type_of" => {
            let value = arg(&args, 0, module, span)?;
            Ok(Value::str(value.type_name()))
        }
        "reflect.kind" => {
            let target = as_str(&arg(&args, 0, module, span)?, module, span)?;
            let kind = vm
                .project()
                .map(|p| p.reflection.kind_of(&target).to_string())
                .unwrap_or_default();
            Ok(Value::str(kind))
        }
        "reflect.fields" => {
            let target = as_str(&arg(&args, 0, module, span)?, module, span)?;
            let fields = vm
                .project()
                .map(|p| p.reflection.fields_of(&target))
                .unwrap_or_default();
            Ok(Value::array(fields.into_iter().map(Value::str).collect()))
        }
        "reflect.annotations" => {
            let target = as_str(&arg(&args, 0, module, span)?, module, span)?;
            let annos = vm
                .project()
                .map(|p| p.reflection.annotation_names(&target))
                .unwrap_or_default();
            Ok(Value::array(annos.into_iter().map(Value::str).collect()))
        }
        "reflect.has" => {
            let target = as_str(&arg(&args, 0, module, span)?, module, span)?;
            let anno = as_str(&arg(&args, 1, module, span)?, module, span)?;
            let has = vm
                .project()
                .map(|p| p.reflection.has(&target, &anno))
                .unwrap_or(false);
            Ok(Value::Bool(has))
        }
        "reflect.get" => {
            let target = as_str(&arg(&args, 0, module, span)?, module, span)?;
            let anno = as_str(&arg(&args, 1, module, span)?, module, span)?;
            let key = as_str(&arg(&args, 2, module, span)?, module, span)?;
            let value = vm
                .project()
                .map(|p| p.reflection.get(&target, &anno, &key))
                .unwrap_or_default();
            Ok(Value::str(value))
        }
        "reflect.field_type" => {
            let target = as_str(&arg(&args, 0, module, span)?, module, span)?;
            let field = as_str(&arg(&args, 1, module, span)?, module, span)?;
            let ty = vm
                .project()
                .map(|p| p.reflection.field_type_of(&target, &field))
                .unwrap_or_default();
            Ok(Value::str(ty))
        }
        "reflect.field_annotations" => {
            let target = as_str(&arg(&args, 0, module, span)?, module, span)?;
            let field = as_str(&arg(&args, 1, module, span)?, module, span)?;
            let annos = vm
                .project()
                .map(|p| p.reflection.field_annotations(&target, &field))
                .unwrap_or_default();
            Ok(Value::array(annos.into_iter().map(Value::str).collect()))
        }
        "reflect.field_get" => {
            let target = as_str(&arg(&args, 0, module, span)?, module, span)?;
            let field = as_str(&arg(&args, 1, module, span)?, module, span)?;
            let anno = as_str(&arg(&args, 2, module, span)?, module, span)?;
            let key = as_str(&arg(&args, 3, module, span)?, module, span)?;
            let value = vm
                .project()
                .map(|p| p.reflection.field_get(&target, &field, &anno, &key))
                .unwrap_or_default();
            Ok(Value::str(value))
        }
        "fs.read_to_string" => fs_call(vm, "read_to_string", &args, module, span),
        "fs.write_string" => fs_call(vm, "write_string", &args, module, span),
        "fs.exists" => fs_call(vm, "exists", &args, module, span),
        "fs.remove" => fs_call(vm, "remove", &args, module, span),
        "fs.create_dir_all" => fs_call(vm, "create_dir_all", &args, module, span),
        "fs.list_dir" => fs_call(vm, "list_dir", &args, module, span),
        "fs.cwd" => fs_call(vm, "cwd", &args, module, span),
        "fs.canonicalize" => fs_call(vm, "canonicalize", &args, module, span),
        "os.getenv" => {
            let key = as_str(&arg(&args, 0, module, span)?, module, span)?;
            Ok(Value::str(vm.host().env(&key).unwrap_or_default()))
        }
        "os.args" => Ok(Value::array(
            vm.host().args().into_iter().map(Value::str).collect(),
        )),
        "os.platform" => Ok(Value::str(std::env::consts::OS)),
        "net.tcp_listen" | "net.tcp_accept" | "net.tcp_connect" | "net.tcp_send"
        | "net.tcp_recv" | "net.udp_bind" | "net.udp_send" | "net.udp_recv"
        | "net.close" | "net.set_timeout" | "net.local_addr" | "net.peer_addr" => {
            net_call(vm, name, &args, module, span)
        }
        "ws.connect" | "ws.send" | "ws.recv" | "ws.close" => {
            net_call(vm, name, &args, module, span)
        }
        "json.parse" => {
            let text = as_str(&arg(&args, 0, module, span)?, module, span)?;
            let value: JsonValue = serde_json::from_str(&text)
                .map_err(|e| err(module, span, format!("invalid json: {}", e)))?;
            Ok(Value::json(value))
        }
        "json.stringify" => {
            let json = as_json(&arg(&args, 0, module, span)?, module, span)?;
            let text = serde_json::to_string(&*json.borrow())
                .map_err(|e| err(module, span, format!("cannot serialize json: {}", e)))?;
            Ok(Value::str(text))
        }
        "json.pretty" => {
            let json = as_json(&arg(&args, 0, module, span)?, module, span)?;
            let text = serde_json::to_string_pretty(&*json.borrow())
                .map_err(|e| err(module, span, format!("cannot serialize json: {}", e)))?;
            Ok(Value::str(text))
        }
        "json.get" => {
            let json = as_json(&arg(&args, 0, module, span)?, module, span)?;
            let path = as_str(&arg(&args, 1, module, span)?, module, span)?;
            let segments = parse_json_path(&path);
            let found = json_get(&json.borrow(), &segments)
                .cloned()
                .unwrap_or(JsonValue::Null);
            Ok(Value::json(found))
        }
        "json.has" => {
            let json = as_json(&arg(&args, 0, module, span)?, module, span)?;
            let path = as_str(&arg(&args, 1, module, span)?, module, span)?;
            let segments = parse_json_path(&path);
            let guard = json.borrow();
            Ok(Value::Bool(json_get(&guard, &segments).is_some()))
        }
        "json.set" => {
            let json = as_json(&arg(&args, 0, module, span)?, module, span)?;
            let path = as_str(&arg(&args, 1, module, span)?, module, span)?;
            let new_value = as_json(&arg(&args, 2, module, span)?, module, span)?;
            let value = new_value.borrow().clone();
            let segments = parse_json_path(&path);
            json_set(&mut json.borrow_mut(), &segments, value)
                .map_err(|e| err(module, span, e))?;
            Ok(Value::Void)
        }
        "json.remove" => {
            let json = as_json(&arg(&args, 0, module, span)?, module, span)?;
            let path = as_str(&arg(&args, 1, module, span)?, module, span)?;
            let segments = parse_json_path(&path);
            json_remove(&mut json.borrow_mut(), &segments)
                .map_err(|e| err(module, span, e))?;
            Ok(Value::Void)
        }
        "json.as_string" => {
            let json = as_json(&arg(&args, 0, module, span)?, module, span)?;
            let json = json.borrow();
            let value = match &*json {
                JsonValue::String(s) => s.clone(),
                JsonValue::Null => String::new(),
                JsonValue::Bool(b) => b.to_string(),
                JsonValue::Number(n) => n.to_string(),
                other => serde_json::to_string(other).unwrap_or_default(),
            };
            Ok(Value::str(value))
        }
        "json.as_i64" => {
            let json = as_json(&arg(&args, 0, module, span)?, module, span)?;
            let json = json.borrow();
            if let Some(v) = json.as_i64() {
                Ok(Value::Int(v))
            } else if let Some(v) = json.as_f64() {
                Ok(Value::Int(v as i64))
            } else if let Some(s) = json.as_str() {
                s.trim()
                    .parse::<i64>()
                    .map(Value::Int)
                    .map_err(|_| err(module, span, format!("cannot parse `{}` as i64", s)))
            } else {
                Err(err(module, span, "json value is not a number"))
            }
        }
        "json.as_f64" => {
            let json = as_json(&arg(&args, 0, module, span)?, module, span)?;
            let json = json.borrow();
            if let Some(v) = json.as_f64() {
                Ok(Value::Float(v))
            } else if let Some(s) = json.as_str() {
                s.trim()
                    .parse::<f64>()
                    .map(Value::Float)
                    .map_err(|_| err(module, span, format!("cannot parse `{}` as f64", s)))
            } else {
                Err(err(module, span, "json value is not a number"))
            }
        }
        "json.as_bool" => {
            let json = as_json(&arg(&args, 0, module, span)?, module, span)?;
            let json = json.borrow();
            if let Some(v) = json.as_bool() {
                Ok(Value::Bool(v))
            } else if let Some(v) = json.as_i64() {
                Ok(Value::Bool(v != 0))
            } else {
                Err(err(module, span, "json value is not a bool"))
            }
        }
        "json.type" => {
            let json = as_json(&arg(&args, 0, module, span)?, module, span)?;
            let json = json.borrow();
            let ty = match &*json {
                JsonValue::Null => "null",
                JsonValue::Bool(_) => "bool",
                JsonValue::Number(n) if n.is_i64() || n.is_u64() => "int",
                JsonValue::Number(_) => "float",
                JsonValue::String(_) => "string",
                JsonValue::Array(_) => "array",
                JsonValue::Object(_) => "object",
            };
            Ok(Value::str(ty))
        }
        "json.len" => {
            let json = as_json(&arg(&args, 0, module, span)?, module, span)?;
            let json = json.borrow();
            let len = match &*json {
                JsonValue::Array(a) => a.len(),
                JsonValue::Object(o) => o.len(),
                JsonValue::String(s) => s.chars().count(),
                _ => 0,
            };
            Ok(Value::Int(len as i64))
        }
        "json.keys" => {
            let json = as_json(&arg(&args, 0, module, span)?, module, span)?;
            let json = json.borrow();
            let keys = match &*json {
                JsonValue::Object(o) => o.keys().cloned().collect::<Vec<_>>(),
                JsonValue::Array(a) => (0..a.len()).map(|i| i.to_string()).collect(),
                _ => Vec::new(),
            };
            Ok(Value::array(keys.into_iter().map(Value::str).collect()))
        }
        "json.array" => Ok(Value::json(JsonValue::Array(Vec::new()))),
        "json.object" => Ok(Value::json(JsonValue::Object(JsonMap::new()))),
        "json.null" => Ok(Value::json(JsonValue::Null)),
        "json.from_string" => Ok(Value::json(JsonValue::String(as_str(
            &arg(&args, 0, module, span)?,
            module,
            span,
        )?))),
        "json.from_i64" => Ok(Value::json(JsonValue::from(as_i64(
            &arg(&args, 0, module, span)?,
            module,
            span,
        )?))),
        "json.from_f64" => Ok(Value::json(JsonValue::from(as_f64(
            &arg(&args, 0, module, span)?,
            module,
            span,
        )?))),
        "json.from_bool" => Ok(Value::json(JsonValue::Bool(as_bool(
            &arg(&args, 0, module, span)?,
            module,
            span,
        )?))),
        "json.push" => {
            let json = as_json(&arg(&args, 0, module, span)?, module, span)?;
            let value = as_json(&arg(&args, 1, module, span)?, module, span)?;
            let value = value.borrow().clone();
            let mut json = json.borrow_mut();
            match &mut *json {
                JsonValue::Array(items) => {
                    items.push(value);
                    Ok(Value::Void)
                }
                _ => Err(err(module, span, "json.push requires an array")),
            }
        }
        "json.put" => {
            let json = as_json(&arg(&args, 0, module, span)?, module, span)?;
            let key = as_str(&arg(&args, 1, module, span)?, module, span)?;
            let value = as_json(&arg(&args, 2, module, span)?, module, span)?;
            let value = value.borrow().clone();
            let mut json = json.borrow_mut();
            match &mut *json {
                JsonValue::Object(obj) => {
                    obj.insert(key, value);
                    Ok(Value::Void)
                }
                _ => Err(err(module, span, "json.put requires an object")),
            }
        }
        "yaml.parse" => {
            let text = as_str(&arg(&args, 0, module, span)?, module, span)?;
            let yaml: serde_yaml::Value = serde_yaml::from_str(&text)
                .map_err(|e| err(module, span, format!("invalid yaml: {}", e)))?;
            let json = serde_json::to_value(yaml)
                .map_err(|e| err(module, span, format!("cannot convert yaml: {}", e)))?;
            Ok(Value::json(json))
        }
        "yaml.stringify" => {
            let json = as_json(&arg(&args, 0, module, span)?, module, span)?;
            let text = serde_yaml::to_string(&*json.borrow())
                .map_err(|e| err(module, span, format!("cannot serialize yaml: {}", e)))?;
            Ok(Value::str(text))
        }
        "list.new" => Ok(Value::List(Rc::new(RefCell::new(Vec::new())))),
        "map.new" => Ok(Value::Map(Rc::new(RefCell::new(Vec::new())))),
        "set.new" => Ok(Value::Set(Rc::new(RefCell::new(Vec::new())))),
        "queue.new" => Ok(Value::Queue(Rc::new(RefCell::new(
            std::collections::VecDeque::new(),
        )))),
        other => Err(err(module, span, format!("unknown builtin `{}`", other))),
    }
}

pub fn call_method<H: Host>(
    vm: &mut Vm<H>,
    name: &str,
    receiver: Value,
    args: Vec<Value>,
    module: usize,
    span: Span,
) -> Result<Value, RuntimeError> {
    match receiver {
        Value::Str(text) => call_string_method(name, text, args, module, span),
        Value::Array(items) => call_list_method(name, items, args, module, span),
        Value::List(items) => call_list_method(name, items, args, module, span),
        Value::Map(map) => call_map_method(name, map, args, module, span),
        Value::Set(set) => call_set_method(name, set, args, module, span),
        Value::Queue(queue) => call_queue_method(name, queue, args, module, span),
        Value::Json(json) => call_json_method(vm, name, json, args, module, span),
        other => {
            let _ = vm;
            Err(err(
                module,
                span,
                format!("`{}` has no methods", other.type_name()),
            ))
        }
    }
}

fn call_string_method(
    name: &str,
    text: Rc<str>,
    args: Vec<Value>,
    module: usize,
    span: Span,
) -> R<Value> {
    match name {
        "len" => Ok(Value::Int(text.chars().count() as i64)),
        "contains" => {
            let needle = as_str(&arg(&args, 0, module, span)?, module, span)?;
            Ok(Value::Bool(text.contains(&needle)))
        }
        "starts_with" => {
            let needle = as_str(&arg(&args, 0, module, span)?, module, span)?;
            Ok(Value::Bool(text.starts_with(&needle)))
        }
        "ends_with" => {
            let needle = as_str(&arg(&args, 0, module, span)?, module, span)?;
            Ok(Value::Bool(text.ends_with(&needle)))
        }
        "substr" => {
            let start = as_i64(&arg(&args, 0, module, span)?, module, span)?;
            let len = as_i64(&arg(&args, 1, module, span)?, module, span)?;
            if start < 0 || len < 0 {
                return Err(err(module, span, "substr start and length must be non-negative"));
            }
            let chars: Vec<char> = text.chars().collect();
            let start = start as usize;
            if start > chars.len() {
                return Err(err(module, span, "substr start is out of bounds"));
            }
            let end = (start + len as usize).min(chars.len());
            Ok(Value::str(chars[start..end].iter().collect::<String>()))
        }
        "split" => {
            let sep = as_str(&arg(&args, 0, module, span)?, module, span)?;
            let parts: Vec<Value> = if sep.is_empty() {
                text.chars().map(|c| Value::str(c.to_string())).collect()
            } else {
                text.split(&sep).map(Value::str).collect()
            };
            Ok(Value::array(parts))
        }
        "trim" => Ok(Value::str(text.trim())),
        "to_upper" => Ok(Value::str(text.to_uppercase())),
        "to_lower" => Ok(Value::str(text.to_lowercase())),
        "to_int" => text
            .trim()
            .parse::<i32>()
            .map(|v| Value::Int(v as i64))
            .map_err(|_| err(module, span, format!("cannot parse `{}` as i32", text))),
        "to_i64" => text
            .trim()
            .parse::<i64>()
            .map(Value::Int)
            .map_err(|_| err(module, span, format!("cannot parse `{}` as i64", text))),
        "to_f64" => text
            .trim()
            .parse::<f64>()
            .map(Value::Float)
            .map_err(|_| err(module, span, format!("cannot parse `{}` as f64", text))),
        "replace" => {
            let from = as_str(&arg(&args, 0, module, span)?, module, span)?;
            let to = as_str(&arg(&args, 1, module, span)?, module, span)?;
            Ok(Value::str(text.replace(&from, &to)))
        }
        "index_of" => {
            let needle = as_str(&arg(&args, 0, module, span)?, module, span)?;
            match text.find(&needle) {
                Some(byte_index) => Ok(Value::Int(text[..byte_index].chars().count() as i64)),
                None => Ok(Value::Int(-1)),
            }
        }
        _ => Err(err(module, span, format!("string has no method `{}`", name))),
    }
}

fn call_list_method(
    name: &str,
    items: Rc<RefCell<Vec<Value>>>,
    args: Vec<Value>,
    module: usize,
    span: Span,
) -> R<Value> {
    match name {
        "len" => Ok(Value::Int(items.borrow().len() as i64)),
        "push" => {
            items.borrow_mut().push(arg(&args, 0, module, span)?);
            Ok(Value::Void)
        }
        "pop" => {
            let mut items = items.borrow_mut();
            items
                .pop()
                .ok_or_else(|| err(module, span, "pop from empty list"))
        }
        "insert" => {
            let index = as_i64(&arg(&args, 0, module, span)?, module, span)?;
            let value = arg(&args, 1, module, span)?;
            let mut items = items.borrow_mut();
            if index < 0 || index as usize > items.len() {
                return Err(err(module, span, "insert index out of bounds"));
            }
            items.insert(index as usize, value);
            Ok(Value::Void)
        }
        "remove" => {
            let index = as_i64(&arg(&args, 0, module, span)?, module, span)?;
            let mut items = items.borrow_mut();
            if index < 0 || index as usize >= items.len() {
                return Err(err(module, span, "remove index out of bounds"));
            }
            Ok(items.remove(index as usize))
        }
        "clear" => {
            items.borrow_mut().clear();
            Ok(Value::Void)
        }
        "contains" => {
            let needle = arg(&args, 0, module, span)?;
            let found = items.borrow().iter().any(|v| values_equal(v, &needle));
            Ok(Value::Bool(found))
        }
        "join" => {
            let sep = as_str(&arg(&args, 0, module, span)?, module, span)?;
            let items = items.borrow();
            let parts: Vec<String> = items.iter().map(|v| v.display()).collect();
            Ok(Value::str(parts.join(&sep)))
        }
        _ => Err(err(module, span, format!("list has no method `{}`", name))),
    }
}

fn call_map_method(
    name: &str,
    map: Rc<RefCell<Vec<(Value, Value)>>>,
    args: Vec<Value>,
    module: usize,
    span: Span,
) -> R<Value> {
    match name {
        "len" => Ok(Value::Int(map.borrow().len() as i64)),
        "set" => {
            let key = arg(&args, 0, module, span)?;
            let value = arg(&args, 1, module, span)?;
            let mut map = map.borrow_mut();
            if let Some((_, slot)) = map.iter_mut().find(|(k, _)| values_equal(k, &key)) {
                *slot = value;
            } else {
                map.push((key, value));
            }
            Ok(Value::Void)
        }
        "get" => {
            let key = arg(&args, 0, module, span)?;
            let map = map.borrow();
            map.iter()
                .find(|(k, _)| values_equal(k, &key))
                .map(|(_, v)| v.clone())
                .ok_or_else(|| err(module, span, format!("key `{}` not found", key.display())))
        }
        "get_or" => {
            let key = arg(&args, 0, module, span)?;
            let fallback = arg(&args, 1, module, span)?;
            let map = map.borrow();
            Ok(map
                .iter()
                .find(|(k, _)| values_equal(k, &key))
                .map(|(_, v)| v.clone())
                .unwrap_or(fallback))
        }
        "has" => {
            let key = arg(&args, 0, module, span)?;
            let found = map.borrow().iter().any(|(k, _)| values_equal(k, &key));
            Ok(Value::Bool(found))
        }
        "remove" => {
            let key = arg(&args, 0, module, span)?;
            let mut map = map.borrow_mut();
            if let Some(pos) = map.iter().position(|(k, _)| values_equal(k, &key)) {
                Ok(map.remove(pos).1)
            } else {
                Err(err(module, span, format!("key `{}` not found", key.display())))
            }
        }
        "clear" => {
            map.borrow_mut().clear();
            Ok(Value::Void)
        }
        "keys" => Ok(Value::array(
            map.borrow().iter().map(|(k, _)| k.clone()).collect(),
        )),
        "values" => Ok(Value::array(
            map.borrow().iter().map(|(_, v)| v.clone()).collect(),
        )),
        _ => Err(err(module, span, format!("map has no method `{}`", name))),
    }
}

fn call_set_method(
    name: &str,
    set: Rc<RefCell<Vec<Value>>>,
    args: Vec<Value>,
    module: usize,
    span: Span,
) -> R<Value> {
    match name {
        "len" => Ok(Value::Int(set.borrow().len() as i64)),
        "add" => {
            let value = arg(&args, 0, module, span)?;
            let mut set = set.borrow_mut();
            if !set.iter().any(|v| values_equal(v, &value)) {
                set.push(value);
                Ok(Value::Bool(true))
            } else {
                Ok(Value::Bool(false))
            }
        }
        "has" => {
            let value = arg(&args, 0, module, span)?;
            Ok(Value::Bool(
                set.borrow().iter().any(|v| values_equal(v, &value)),
            ))
        }
        "remove" => {
            let value = arg(&args, 0, module, span)?;
            let mut set = set.borrow_mut();
            if let Some(pos) = set.iter().position(|v| values_equal(v, &value)) {
                set.remove(pos);
                Ok(Value::Bool(true))
            } else {
                Ok(Value::Bool(false))
            }
        }
        "clear" => {
            set.borrow_mut().clear();
            Ok(Value::Void)
        }
        "values" => Ok(Value::array(set.borrow().clone())),
        _ => Err(err(module, span, format!("set has no method `{}`", name))),
    }
}

fn call_queue_method(
    name: &str,
    queue: Rc<RefCell<std::collections::VecDeque<Value>>>,
    args: Vec<Value>,
    module: usize,
    span: Span,
) -> R<Value> {
    match name {
        "len" => Ok(Value::Int(queue.borrow().len() as i64)),
        "push" | "enqueue" => {
            queue.borrow_mut().push_back(arg(&args, 0, module, span)?);
            Ok(Value::Void)
        }
        "pop" | "dequeue" => queue
            .borrow_mut()
            .pop_front()
            .ok_or_else(|| err(module, span, "pop from empty queue")),
        "peek" => queue
            .borrow()
            .front()
            .cloned()
            .ok_or_else(|| err(module, span, "peek on empty queue")),
        "clear" => {
            queue.borrow_mut().clear();
            Ok(Value::Void)
        }
        _ => Err(err(module, span, format!("queue has no method `{}`", name))),
    }
}

fn call_json_method<H: Host>(
    vm: &mut Vm<H>,
    name: &str,
    json: Rc<RefCell<JsonValue>>,
    args: Vec<Value>,
    module: usize,
    span: Span,
) -> R<Value> {
    // Convenience aliases for the free `json.*` functions.
    match name {
        "stringify" => {
            let text = serde_json::to_string(&*json.borrow())
                .map_err(|e| err(module, span, format!("cannot serialize json: {}", e)))?;
            Ok(Value::str(text))
        }
        "pretty" => {
            let text = serde_json::to_string_pretty(&*json.borrow())
                .map_err(|e| err(module, span, format!("cannot serialize json: {}", e)))?;
            Ok(Value::str(text))
        }
        "get" => {
            let path = as_str(&arg(&args, 0, module, span)?, module, span)?;
            let segments = parse_json_path(&path);
            let found = json_get(&json.borrow(), &segments)
                .cloned()
                .unwrap_or(JsonValue::Null);
            Ok(Value::json(found))
        }
        "has" => {
            let path = as_str(&arg(&args, 0, module, span)?, module, span)?;
            let segments = parse_json_path(&path);
            Ok(Value::Bool(json_get(&json.borrow(), &segments).is_some()))
        }
        "set" => {
            let path = as_str(&arg(&args, 0, module, span)?, module, span)?;
            let new_value = as_json(&arg(&args, 1, module, span)?, module, span)?;
            let value = new_value.borrow().clone();
            let segments = parse_json_path(&path);
            json_set(&mut json.borrow_mut(), &segments, value)
                .map_err(|e| err(module, span, e))?;
            Ok(Value::Void)
        }
        "push" => {
            let value = as_json(&arg(&args, 0, module, span)?, module, span)?;
            let value = value.borrow().clone();
            let mut json = json.borrow_mut();
            match &mut *json {
                JsonValue::Array(items) => {
                    items.push(value);
                    Ok(Value::Void)
                }
                _ => Err(err(module, span, "json.push requires an array")),
            }
        }
        "put" => {
            let key = as_str(&arg(&args, 0, module, span)?, module, span)?;
            let value = as_json(&arg(&args, 1, module, span)?, module, span)?;
            let value = value.borrow().clone();
            let mut json = json.borrow_mut();
            match &mut *json {
                JsonValue::Object(obj) => {
                    obj.insert(key, value);
                    Ok(Value::Void)
                }
                _ => Err(err(module, span, "json.put requires an object")),
            }
        }
        "remove" => {
            let path = as_str(&arg(&args, 0, module, span)?, module, span)?;
            let segments = parse_json_path(&path);
            json_remove(&mut json.borrow_mut(), &segments)
                .map_err(|e| err(module, span, e))?;
            Ok(Value::Void)
        }
        "as_string" | "as_i64" | "as_f64" | "as_bool" | "type_name" | "len" | "keys" => {
            let mut all = vec![Value::Json(json.clone())];
            all.extend(args);
            let builtin = match name {
                "type_name" => "json.type",
                "as_string" => "json.as_string",
                "as_i64" => "json.as_i64",
                "as_f64" => "json.as_f64",
                "as_bool" => "json.as_bool",
                "len" => "json.len",
                "keys" => "json.keys",
                _ => unreachable!(),
            };
            call_builtin(vm, builtin, all, module, span)
        }
        _ => Err(err(module, span, format!("json has no method `{}`", name))),
    }
}

fn parse_json_path(path: &str) -> Vec<JsonPath> {
    let mut result = Vec::new();
    let mut current = String::new();
    let chars: Vec<char> = path.chars().collect();
    let mut i = 0;
    while i < chars.len() {
        match chars[i] {
            '.' => {
                if !current.is_empty() {
                    result.push(JsonPath::Key(std::mem::take(&mut current)));
                }
                i += 1;
            }
            '[' => {
                if !current.is_empty() {
                    result.push(JsonPath::Key(std::mem::take(&mut current)));
                }
                i += 1;
                let mut number = String::new();
                while i < chars.len() && chars[i] != ']' {
                    number.push(chars[i]);
                    i += 1;
                }
                if i < chars.len() {
                    i += 1;
                }
                if let Ok(index) = number.trim().parse::<usize>() {
                    result.push(JsonPath::Index(index));
                }
            }
            c => {
                current.push(c);
                i += 1;
            }
        }
    }
    if !current.is_empty() {
        if let Ok(index) = current.parse::<usize>() {
            result.push(JsonPath::Index(index));
        } else {
            result.push(JsonPath::Key(current));
        }
    }
    result
}

enum JsonPath {
    Key(String),
    Index(usize),
}

fn json_get<'a>(value: &'a JsonValue, path: &[JsonPath]) -> Option<&'a JsonValue> {
    let mut current = value;
    for segment in path {
        current = match segment {
            JsonPath::Key(key) => current.get(key)?,
            JsonPath::Index(index) => current.get(*index)?,
        };
    }
    Some(current)
}

fn json_set(value: &mut JsonValue, path: &[JsonPath], new_value: JsonValue) -> Result<(), String> {
    if path.is_empty() {
        *value = new_value;
        return Ok(());
    }
    match &path[0] {
        JsonPath::Key(key) => {
            if !value.is_object() {
                *value = JsonValue::Object(JsonMap::new());
            }
            let obj = value.as_object_mut().unwrap();
            if path.len() == 1 {
                obj.insert(key.clone(), new_value);
                Ok(())
            } else {
                let child = obj.entry(key.clone()).or_insert(JsonValue::Null);
                json_set(child, &path[1..], new_value)
            }
        }
        JsonPath::Index(index) => {
            if !value.is_array() {
                *value = JsonValue::Array(Vec::new());
            }
            let array = value.as_array_mut().unwrap();
            while array.len() <= *index {
                array.push(JsonValue::Null);
            }
            if path.len() == 1 {
                array[*index] = new_value;
                Ok(())
            } else {
                json_set(&mut array[*index], &path[1..], new_value)
            }
        }
    }
}

fn json_remove(value: &mut JsonValue, path: &[JsonPath]) -> Result<(), String> {
    if path.is_empty() {
        return Err("cannot remove the root json value".to_string());
    }
    if path.len() == 1 {
        match &path[0] {
            JsonPath::Key(key) => {
                if let Some(obj) = value.as_object_mut() {
                    obj.remove(key);
                    Ok(())
                } else {
                    Err("json path parent is not an object".to_string())
                }
            }
            JsonPath::Index(index) => {
                if let Some(array) = value.as_array_mut() {
                    if *index < array.len() {
                        array.remove(*index);
                        Ok(())
                    } else {
                        Err("json array index out of bounds".to_string())
                    }
                } else {
                    Err("json path parent is not an array".to_string())
                }
            }
        }
    } else {
        let child = match &path[0] {
            JsonPath::Key(key) => value.get_mut(key),
            JsonPath::Index(index) => value.get_mut(*index),
        };
        match child {
            Some(child) => json_remove(child, &path[1..]),
            None => Ok(()),
        }
    }
}

#[cfg(not(target_arch = "wasm32"))]
fn fs_call<H: Host>(
    _vm: &mut Vm<H>,
    op: &str,
    args: &[Value],
    module: usize,
    span: Span,
) -> R<Value> {
    use std::path::Path;
    let path_arg = || -> R<String> {
        let value = args
            .first()
            .cloned()
            .ok_or_else(|| err(module, span, "missing path argument"))?;
        as_str(&value, module, span)
    };
    match op {
        "read_to_string" => {
            let path = path_arg()?;
            std::fs::read_to_string(&path)
                .map(Value::str)
                .map_err(|e| err(module, span, format!("fs.read_to_string({}): {}", path, e)))
        }
        "write_string" => {
            let path = path_arg()?;
            let text = as_str(&arg(args, 1, module, span)?, module, span)?;
            std::fs::write(&path, text)
                .map_err(|e| err(module, span, format!("fs.write_string({}): {}", path, e)))?;
            Ok(Value::Void)
        }
        "exists" => Ok(Value::Bool(Path::new(&path_arg()?).exists())),
        "remove" => {
            let path = path_arg()?;
            let p = Path::new(&path);
            let result = if p.is_dir() {
                std::fs::remove_dir_all(p)
            } else {
                std::fs::remove_file(p)
            };
            result.map_err(|e| err(module, span, format!("fs.remove({}): {}", path, e)))?;
            Ok(Value::Void)
        }
        "create_dir_all" => {
            let path = path_arg()?;
            std::fs::create_dir_all(&path)
                .map_err(|e| err(module, span, format!("fs.create_dir_all({}): {}", path, e)))?;
            Ok(Value::Void)
        }
        "list_dir" => {
            let path = path_arg()?;
            let mut entries = Vec::new();
            let read = std::fs::read_dir(&path)
                .map_err(|e| err(module, span, format!("fs.list_dir({}): {}", path, e)))?;
            for entry in read.flatten() {
                entries.push(entry.file_name().to_string_lossy().to_string());
            }
            entries.sort();
            Ok(Value::array(entries.into_iter().map(Value::str).collect()))
        }
        "cwd" => Ok(Value::str(
            std::env::current_dir()
                .map(|p| p.display().to_string())
                .unwrap_or_default(),
        )),
        "canonicalize" => {
            let path = path_arg()?;
            std::fs::canonicalize(&path)
                .map(|p| Value::str(p.display().to_string()))
                .map_err(|e| err(module, span, format!("fs.canonicalize({}): {}", path, e)))
        }
        _ => Err(err(module, span, format!("unknown fs function `{}`", op))),
    }
}

#[cfg(target_arch = "wasm32")]
fn fs_call<H: Host>(
    _vm: &mut Vm<H>,
    op: &str,
    _args: &[Value],
    module: usize,
    span: Span,
) -> R<Value> {
    Err(err(
        module,
        span,
        format!("`fs.{}` is not available in the WebAssembly runtime", op),
    ))
}

#[cfg(not(target_arch = "wasm32"))]
fn net_call<H: Host>(
    vm: &mut Vm<H>,
    name: &str,
    args: &[Value],
    module: usize,
    span: Span,
) -> R<Value> {
    let map_err = |e: String| err(module, span, e);
    match name {
        "net.tcp_listen" => {
            let addr = as_str(&arg(args, 0, module, span)?, module, span)?;
            Ok(Value::Int(vm.net.tcp_listen(&addr).map_err(map_err)?))
        }
        "net.tcp_accept" => {
            let handle = as_i64(&arg(args, 0, module, span)?, module, span)?;
            Ok(Value::Int(vm.net.tcp_accept(handle).map_err(map_err)?))
        }
        "net.tcp_connect" => {
            let addr = as_str(&arg(args, 0, module, span)?, module, span)?;
            Ok(Value::Int(vm.net.tcp_connect(&addr).map_err(map_err)?))
        }
        "net.tcp_send" => {
            let handle = as_i64(&arg(args, 0, module, span)?, module, span)?;
            let data = as_str(&arg(args, 1, module, span)?, module, span)?;
            Ok(Value::Int(vm.net.tcp_send(handle, &data).map_err(map_err)? as i64))
        }
        "net.tcp_recv" => {
            let handle = as_i64(&arg(args, 0, module, span)?, module, span)?;
            let max = as_i64(&arg(args, 1, module, span)?, module, span)?;
            Ok(Value::str(vm.net.tcp_recv(handle, max as i32).map_err(map_err)?))
        }
        "net.udp_bind" => {
            let addr = as_str(&arg(args, 0, module, span)?, module, span)?;
            Ok(Value::Int(vm.net.udp_bind(&addr).map_err(map_err)?))
        }
        "net.udp_send" => {
            let handle = as_i64(&arg(args, 0, module, span)?, module, span)?;
            let addr = as_str(&arg(args, 1, module, span)?, module, span)?;
            let data = as_str(&arg(args, 2, module, span)?, module, span)?;
            Ok(Value::Int(
                vm.net.udp_send(handle, &addr, &data).map_err(map_err)? as i64,
            ))
        }
        "net.udp_recv" => {
            let handle = as_i64(&arg(args, 0, module, span)?, module, span)?;
            let max = as_i64(&arg(args, 1, module, span)?, module, span)?;
            Ok(Value::str(vm.net.udp_recv(handle, max as i32).map_err(map_err)?))
        }
        "net.close" | "ws.close" => {
            let handle = as_i64(&arg(args, 0, module, span)?, module, span)?;
            vm.net.close(handle).map_err(map_err)?;
            Ok(Value::Void)
        }
        "net.set_timeout" => {
            let handle = as_i64(&arg(args, 0, module, span)?, module, span)?;
            let ms = as_i64(&arg(args, 1, module, span)?, module, span)?;
            vm.net.set_timeout(handle, ms as i32).map_err(map_err)?;
            Ok(Value::Void)
        }
        "net.local_addr" => {
            let handle = as_i64(&arg(args, 0, module, span)?, module, span)?;
            Ok(Value::str(vm.net.local_addr(handle).map_err(map_err)?))
        }
        "net.peer_addr" => {
            let handle = as_i64(&arg(args, 0, module, span)?, module, span)?;
            Ok(Value::str(vm.net.peer_addr(handle).map_err(map_err)?))
        }
        "ws.connect" => {
            let url = as_str(&arg(args, 0, module, span)?, module, span)?;
            Ok(Value::Int(vm.net.ws_connect(&url).map_err(map_err)?))
        }
        "ws.send" => {
            let handle = as_i64(&arg(args, 0, module, span)?, module, span)?;
            let data = as_str(&arg(args, 1, module, span)?, module, span)?;
            vm.net.ws_send(handle, &data).map_err(map_err)?;
            Ok(Value::Void)
        }
        "ws.recv" => {
            let handle = as_i64(&arg(args, 0, module, span)?, module, span)?;
            Ok(Value::str(vm.net.ws_recv(handle).map_err(map_err)?))
        }
        _ => Err(err(module, span, format!("unknown network function `{}`", name))),
    }
}

#[cfg(target_arch = "wasm32")]
fn net_call<H: Host>(
    _vm: &mut Vm<H>,
    name: &str,
    _args: &[Value],
    module: usize,
    span: Span,
) -> R<Value> {
    Err(err(
        module,
        span,
        format!("`{}` is not available in the WebAssembly runtime", name),
    ))
}
