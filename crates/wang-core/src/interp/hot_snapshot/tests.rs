use std::{cell::RefCell, rc::Rc, sync::Arc};

use super::{name, read};
use crate::{driver::build_sources, value::Obj, BufferHost, CheckedProject, Value, Vm};

#[test]
fn snapshot_reader_returns_a_path_and_can_retry() {
    // Stand-alone storage: no VM or user code while the writer is held.
    let cell = RefCell::new(vec![7_u8]);
    let writer = cell.borrow_mut();
    let error = read(&cell, "room.payload[0]").unwrap_err();
    assert!(error.contains("`room.payload[0]`") && error.contains("retry"));
    drop(writer);
    let first = cell.borrow();
    let second = read(&cell, "room.payload[0]").unwrap();
    assert_eq!(first.as_slice(), &[7]);
    assert_eq!(second.as_slice(), first.as_slice());
}

#[test]
fn mismatch_label_is_independent_of_snapshot_access() {
    let value = Value::obj(Obj {
        key: "m0::Room".into(),
        name: "Room".into(),
        fields: Vec::new(),
    });
    let Value::Obj(cell) = &value else { unreachable!() };
    let writer = cell.borrow_mut();
    assert_eq!(name(&value), "class (busy)");
    drop(writer);
    assert_eq!(name(&value), "Room");
    assert_eq!(name(&Value::Int(7)), "int");
}

fn checked(source: &str) -> Arc<CheckedProject> {
    build_sources("main.wang", &[("main.wang".into(), source.into())]).unwrap()
}

#[test]
fn class_bytes_and_json_migrate_past_shared_readers() {
    let source = r##"
class Room { tick: int; buffer: bytes; document: json; }
hot var buffer: bytes = b"abc";
hot var document: json = Json.Parse(r#"{"code":7}"#);
hot var room: Room = new Room { tick: 3, buffer: buffer, document: document };
hot var alias: Room = room;
fn main() {
    alias.tick += 1;
    alias.buffer.Set(0, 120);
    alias.document.Set("code", Json.FromI64(41));
    Io.Println(room.tick);
    Io.Println(buffer.Get(0));
    Io.Println(document.Get("code").AsI64());
}
"##;
    let mut vm = Vm::new(BufferHost::new());
    vm.load(checked(source), false).unwrap();
    let old = vm.globals().clone();
    let (Value::Obj(room), Value::Bytes(buffer), Value::Json(document)) =
        (&old["m0::room"], &old["m0::buffer"], &old["m0::document"])
    else {
        panic!("expected Room, bytes and json");
    };
    let prior = room.borrow();
    let bytes = buffer.borrow();
    let json = document.borrow();
    let candidate = checked(&source.replace("tick: 3", "tick: 99"));
    vm.load(candidate.clone(), true).unwrap();
    assert_eq!(vm.reload_count, 1);
    assert!(Arc::ptr_eq(vm.project().unwrap(), &candidate));
    assert_eq!(vm.run().unwrap(), 0);
    assert_eq!(vm.host().take_out(), "4\n120\n41\n");
    let (Value::Obj(current), Value::Obj(alias)) =
        (&vm.globals()["m0::room"], &vm.globals()["m0::alias"])
    else {
        panic!("expected migrated room aliases");
    };
    assert!(!Rc::ptr_eq(room, current));
    assert!(Rc::ptr_eq(current, alias));
    assert!(matches!(prior.get("tick"), Some(Value::Int(3))));
    assert_eq!(bytes.as_slice(), b"abc");
    assert_eq!(json["code"].as_i64(), Some(7));
}

#[test]
fn collection_readers_keep_old_contents_while_new_views_see_writes() {
    let source = r#"
hot var items: [int] = [7];
hot var xs: List<int> = List.New();
hot var view: ReadOnlyList<int> = xs;
hot var flags: Set<int> = Set.New();
hot var scores: Map<string, int> = Map.New();
hot var jobs: Queue<int> = Queue.New();
fn main() {
    items[0] += 1;
    xs.Push(items[0]);
    flags.Add(items[0]);
    scores.Set("key", items[0]);
    jobs.Enqueue(items[0]);
    Io.Println(view.Len());
    Io.Println(flags.Len());
    Io.Println(scores.Get("key"));
    Io.Println(jobs.Dequeue());
}
"#;
    let mut vm = Vm::new(BufferHost::new());
    vm.load(checked(source), false).unwrap();
    let old = vm.globals().clone();
    let (
        Value::Array(items),
        Value::List(xs),
        Value::Set(flags),
        Value::Map(scores),
        Value::Queue(jobs),
    ) = (
        &old["m0::items"],
        &old["m0::xs"],
        &old["m0::flags"],
        &old["m0::scores"],
        &old["m0::jobs"],
    ) else {
        panic!("expected snapshot collections");
    };
    let items = items.borrow();
    let xs = xs.borrow();
    let flags = flags.borrow();
    let scores = scores.borrow();
    let jobs = jobs.borrow();
    let candidate = checked(&source.replace("[7];", "[9];"));
    vm.load(candidate, true).unwrap();
    assert_eq!(vm.reload_count, 1);
    assert_eq!(vm.run().unwrap(), 0);
    assert_eq!(vm.host().take_out(), "1\n1\n8\n8\n");
    assert!(matches!(items.as_slice(), [Value::Int(7)]));
    assert!(xs.is_empty() && flags.is_empty() && scores.is_empty() && jobs.is_empty());
}
