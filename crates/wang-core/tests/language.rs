use std::fs;
use std::time::{SystemTime, UNIX_EPOCH};

use wang_core::driver::{build, build_sources};
use wang_core::host::BufferHost;
use wang_core::value::{collect_cycles, Value};
use wang_core::{wanglib, Vm};

fn run_source(source: &str) -> (i32, String) {
    let files = vec![("main.wang".to_string(), source.to_string())];
    let program = build_sources("main.wang", &files).expect("type check failed");
    let mut vm = Vm::new(BufferHost::new());
    vm.load(program, false).expect("load failed");
    let code = vm.run().expect("run failed");
    (code, vm.host().take_out())
}

#[test]
fn class_fields_accept_semicolon_terminators() {
    let source = r#"
class Player {
    name: string;
    hp: int;
    mana: float64;
}

fn main() {
    let player = new Player { name: "Neko", hp: 100, mana: 12.5 };
    io.println("{player.name} {player.hp} {player.mana}");
}
"#;
    let (code, out) = run_source(source);
    assert_eq!(code, 0);
    assert_eq!(out, "Neko 100 12.5\n");
}

#[test]
fn class_fields_reject_comma_terminators() {
    let source = r#"
class Player {
    name: string,
    hp: int;
}
fn main() { }
"#;
    let files = vec![("main.wang".to_string(), source.to_string())];
    let error = build_sources("main.wang", &files).expect_err("comma field must fail");
    assert!(
        error
            .iter()
            .any(|diagnostic| diagnostic
                .message
                .contains("field separator must be `;`")),
        "{error:?}"
    );
}

#[test]
fn short_type_names_are_rejected() {
    let source = r#"
fn main() {
    let count: i32 = 1;
}
"#;
    let files = vec![("main.wang".to_string(), source.to_string())];
    let error = build_sources("main.wang", &files).expect_err("i32 must fail");
    assert!(
        error
            .iter()
            .any(|diagnostic| diagnostic.message.contains("`i32`")),
        "{error:?}"
    );
    assert!(
        error
            .iter()
            .any(|diagnostic| diagnostic.message.contains("`int32`")),
        "{error:?}"
    );
}

#[test]
fn go_style_type_aliases_run() {
    let source = r#"
fn main() {
    let count: int = 42;
    let small: byte = 255;
    let rune_value: rune = 65;
    let ratio: float64 = 1.5;
    io.println("{count} {small} {rune_value} {ratio}");
}
"#;
    let (code, out) = run_source(source);
    assert_eq!(code, 0);
    assert_eq!(out, "42 255 65 1.5\n");
}

#[test]
fn parenthesized_conditions_are_accepted() {
    let source = r#"
fn main() {
    var count: int = 0;
    if (1 == 1) {
        count += 1;
    }
    while (count < 3) {
        count += 1;
    }
    io.println(count);
}
"#;
    let (code, out) = run_source(source);
    assert_eq!(code, 0);
    assert_eq!(out, "3\n");
}

#[test]
fn builtin_datetime_and_cron_need_no_dependency() {
    let source = r#"
import datetime;
import cron;

fn main() {
    let stamp = datetime.of_at(2024, 2, 29, 12, 34, 56, 480);
    io.println(stamp.to_iso8601());
    let schedule = cron.parse_at("*/15 9-18 * * MON-FRI", 480);
    io.println(schedule.matches_date(2026, 12, 7, 9, 30));
}
"#;
    let (code, out) = run_source(source);
    assert_eq!(code, 0);
    assert_eq!(out, "2024-02-29T12:34:56+08:00\ntrue\n");
}

#[test]
fn async_await_evaluates_in_order() {
    let source = r#"
async fn add(a: int, b: int) -> int {
    return a + b;
}

async fn main() {
    let value = await add(20, 22);
    io.println("value={value}");
}
"#;
    let (code, out) = run_source(source);
    assert_eq!(code, 0);
    assert_eq!(out, "value=42\n");
}

#[test]
fn annotation_positional_value_is_readable_as_value() {
    let source = r#"
@route("/player")
class Player {
    id: int64;
}

fn main() {
    io.println(reflect.get("Player", "route", "value"));
}
"#;
    let (code, out) = run_source(source);
    assert_eq!(code, 0);
    assert_eq!(out, "/player\n");
}

#[test]
fn user_generic_class_erases_type_params() {
    let source = r#"
class Box<T> {
    value: T;

    fn get() -> T {
        return self.value;
    }
}

fn main() {
    let b: Box<int> = new Box { value: 42 };
    io.println(b.get());
}
"#;
    let (code, out) = run_source(source);
    assert_eq!(code, 0);
    assert_eq!(out, "42\n");
}

#[test]
fn generic_functions_erase_type_params() {
    let source = r#"
fn identity<T>(value: T) -> T {
    return value;
}

fn first<T, U>(left: T, right: U) -> T {
    let _ = right;
    return left;
}

fn main() {
    let n = identity(42);
    let s = identity("neko");
    let f = first(7, "ignored");
    io.println("{n}|{s}|{f}");
}
"#;
    let (code, out) = run_source(source);
    assert_eq!(code, 0);
    assert_eq!(out, "42|neko|7\n");
}

#[test]
fn http_request_helpers_parse_routing_fields() {
    let source = r#"
fn main() {
    let request = "GET /players/7?mode=full HTTP/1.1\r\nHost: wang\r\nX-Trace: abc\r\n\r\n";
    assert_eq(http.method(request), "GET");
    assert_eq(http.path(request), "/players/7");
    assert_eq(http.query(request), "mode=full");
    assert_eq(http.header(request, "x-trace"), "abc");
    let response = http.response(404, "text/plain", "missing");
    assert(response.contains("HTTP/1.1 404 Not Found"));
    assert(response.contains("Content-Length: 7"));
}
"#;
    let (code, out) = run_source(source);
    assert_eq!(code, 0);
    assert_eq!(out, "");
}

#[test]
fn uuid_crypto_and_compression_builtins_round_trip() {
    let source = r#"
fn main() {
    let id = uuid.new();
    assert_eq(len(id), 36);
    let id7 = uuid.v7();
    assert_eq(len(id7), 36);
    assert_eq(crypto.sha256("abc"), "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad");
    assert_eq(crypto.base64_encode("wang"), "d2FuZw==");
    assert_eq(crypto.base64_decode("d2FuZw=="), "wang");
    assert_eq(crypto.hex_encode("wang"), "77616e67");
    assert_eq(crypto.hex_decode("77616e67"), "wang");
    assert_eq(crypto.pbkdf2_sha256("password", "salt", 1), "120fb6cffcf8b32c43e7225256c4f837a86548c92ccc35480805987cb70be17b");
    let packed = compress.gzip_base64("hello wang");
    assert_eq(compress.gunzip_base64(packed), "hello wang");
    let zlibbed = compress.zlib_base64("hello wang");
    assert_eq(compress.unzlib_base64(zlibbed), "hello wang");
    io.println("stdlib ext ok");
}
"#;
    let (code, out) = run_source(source);
    assert_eq!(code, 0);
    assert_eq!(out, "stdlib ext ok\n");
}

#[test]
fn untyped_array_literals_unify_integer_and_float_elements() {
    let source = r#"
fn main() {
    let ints = [1, 2, 3];
    let floats = [1.5, 2.5, 3];
    io.println("{ints[1]} {floats[0] + floats[1]}");
}
"#;
    let (code, out) = run_source(source);
    assert_eq!(code, 0);
    assert_eq!(out, "2 4.0\n");
}

#[test]
fn array_literals_reject_incompatible_elements() {
    let files = vec![(
        "main.wang".to_string(),
        "fn main() { let xs = [1, true]; }\n".to_string(),
    )];
    assert!(build_sources("main.wang", &files).is_err());
}

#[test]
fn list_index_reads_and_writes() {
    let source = r#"
fn main() {
    let xs: List<int> = list.new();
    xs.push(7);
    xs.push(8);
    xs[1] = 9;
    io.println("x={xs[0]} y={xs[1]}");
}
"#;
    let (code, out) = run_source(source);
    assert_eq!(code, 0);
    assert_eq!(out, "x=7 y=9\n");
}

#[test]
fn cross_module_interface_uses_dot_paths() {
    let files = vec![
        (
            "shape.wang".to_string(),
            "pub interface Shape {\n    fn area() -> float64;\n}\n".to_string(),
        ),
        (
            "main.wang".to_string(),
            r#"import "shape.wang" as shape;

class Circle implements shape.Shape {
    r: float64;
    fn area() -> float64 { return 3.0 * self.r * self.r; }
}

fn main() {
    let s: shape.Shape = new Circle { r: 2.0 };
    io.println("area={s.area()}");
}
"#
            .to_string(),
        ),
    ];
    let program = build_sources("main.wang", &files).expect("type check failed");
    let mut vm = Vm::new(BufferHost::new());
    vm.load(program, false).expect("load failed");
    assert_eq!(vm.run().expect("run failed"), 0);
    assert_eq!(vm.host().take_out(), "area=12.0\n");
}

#[test]
fn analysis_sink_captures_profile_and_errors() {
    let source = r#"
fn tick(x: int) -> int {
    return x + 1;
}
fn main() {
    let a = tick(1);
    let b = tick(a);
    io.println("b={b}");
}
"#;
    let files = vec![("main.wang".to_string(), source.to_string())];
    let program = build_sources("main.wang", &files).expect("type check failed");
    let sink = wang_core::AnalysisSink::new();
    let mut vm = Vm::new(BufferHost::new());
    vm.attach_analysis(sink.clone());
    vm.load(program, false).expect("load failed");
    assert_eq!(vm.run().expect("run failed"), 0);
    let state = sink.snapshot();
    assert_eq!(state.status, "exited");
    assert_eq!(state.exit_code, Some(0));
    assert!(state.calls >= 3);
    assert!(state
        .profile
        .iter()
        .any(|entry| entry.name.ends_with("::tick") && entry.calls == 2));

    let bad = r#"
fn main() {
    let xs: List<int> = list.new();
    io.println("v={xs[0]}");
}
"#;
    let files = vec![("main.wang".to_string(), bad.to_string())];
    let program = build_sources("main.wang", &files).expect("type check failed");
    let sink = wang_core::AnalysisSink::new();
    let mut vm = Vm::new(BufferHost::new());
    vm.attach_analysis(sink.clone());
    vm.load(program, false).expect("load failed");
    assert!(vm.run().is_err());
    let state = sink.snapshot();
    assert_eq!(state.status, "error");
    assert!(state
        .error
        .as_deref()
        .unwrap_or("")
        .contains("out of bounds"));
    assert!(state.error_detail.as_deref().unwrap_or("").contains("-->"));
}

#[test]
fn profiler_records_function_calls() {
    let source = r#"
fn add(a: int, b: int) -> int {
    return a + b;
}
fn main() {
    let x = add(1, 2);
    let y = add(x, 4);
    io.println("y={y}");
}
"#;
    let files = vec![("main.wang".to_string(), source.to_string())];
    let program = build_sources("main.wang", &files).expect("type check failed");
    let mut vm = Vm::new(BufferHost::new());
    vm.enable_profiler();
    vm.load(program, false).expect("load failed");
    assert_eq!(vm.run().expect("run failed"), 0);
    let profiler = vm.profiler().expect("profiler enabled");
    let entries = profiler.report();
    let add = entries
        .iter()
        .find(|entry| entry.name.ends_with("::add"))
        .expect("add was profiled");
    assert_eq!(add.calls, 2);
    let main = entries
        .iter()
        .find(|entry| entry.name.ends_with("::main"))
        .expect("main was profiled");
    assert_eq!(main.calls, 1);
}

#[test]
fn interface_values_work_inside_list() {
    let source = r#"
interface Shape {
    fn area() -> float64;
}
class Circle implements Shape {
    r: float64;
    fn area() -> float64 {
        return 3.14159 * self.r * self.r;
    }
}
fn main() {
    let xs: List<Shape> = list.new();
    xs.push(new Circle { r: 2.0 });
    let s = xs.get(0);
    io.println("area={s.area()}");
}
"#;
    let (code, out) = run_source(source);
    assert_eq!(code, 0);
    assert_eq!(out, "area=12.56636\n");
}

#[test]
fn class_methods_dispatch_with_field_mutation() {
    let source = r#"
class Player {
    hp: int;
    fn heal(amount: int) -> int {
        self.hp += amount;
        return self.hp;
    }
    fn buff(mult: int) -> int {
        return self.hp * mult;
    }
}
fn main() {
    let p = new Player { hp: 100 };
    io.println("heal -> {p.heal(20)}");
    io.println("buff -> {p.buff(2)}");
}
"#;
    let (code, out) = run_source(source);
    assert_eq!(code, 0);
    assert_eq!(out, "heal -> 120\nbuff -> 240\n");
}

#[test]
fn class_field_pub_is_rejected() {
    let files = vec![(
        "main.wang".to_string(),
        "class Player {\n    pub hp: int;\n}\n\nfn main() { }\n".to_string(),
    )];
    let error = build_sources("main.wang", &files).expect_err("pub field should be rejected");
    assert!(error
        .iter()
        .any(|diagnostic| diagnostic.message.contains("fields are public")));
}

#[test]
fn await_outside_async_is_rejected() {
    let files = vec![(
        "main.wang".to_string(),
        "fn main() { let x = await 1; }\n".to_string(),
    )];
    let error = build_sources("main.wang", &files).expect_err("await should be rejected");
    assert!(error
        .iter()
        .any(|diagnostic| diagnostic.message.contains("inside an `async fn`")));
}

#[test]
fn wanglib_roundtrip_runs_the_archive() {
    let stamp = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let dir = std::env::temp_dir().join(format!("wang-lib-test-{stamp}"));
    fs::create_dir_all(&dir).unwrap();
    let source = dir.join("main.wang");
    fs::write(
        &source,
        "hot var generation: int = 7;\nfn main() { io.println(\"gen={generation}\"); }\n",
    )
    .unwrap();

    let build = build(&source).expect("build failed");
    let archive = dir.join("app.wanglib");
    let written = wanglib::pack(&build, Some(&archive)).expect("pack failed");
    assert_eq!(written, archive);

    let package = wanglib::open(&archive).expect("open failed");
    let mut vm = Vm::new(BufferHost::new());
    vm.load(package.program, false).expect("load failed");
    assert_eq!(vm.run().expect("run failed"), 0);
    assert_eq!(vm.host().take_out(), "gen=7\n");

    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn wanglib_survives_a_multi_file_project() {
    let stamp = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let dir = std::env::temp_dir().join(format!("wang-lib-multi-{stamp}"));
    fs::create_dir_all(dir.join("src")).unwrap();
    fs::write(
        dir.join("wang.toml"),
        "[package]\nname = \"multi\"\nversion = \"0.1.0\"\nentry = \"src/main.wang\"\n",
    )
    .unwrap();
    fs::write(
        dir.join("src/main.wang"),
        "import \"room.wang\" as room;\nfn main() { io.println(room.label()); }\n",
    )
    .unwrap();
    fs::write(
        dir.join("src/room.wang"),
        "pub fn label() -> string { return \"room-42\"; }\n",
    )
    .unwrap();

    let build = build(&dir).expect("build failed");
    let archive = dir.join("multi.wanglib");
    wanglib::pack(&build, Some(&archive)).expect("pack failed");
    let package = wanglib::open(&archive).expect("open failed");
    assert_eq!(package.program.modules.len(), 2);
    let mut vm = Vm::new(BufferHost::new());
    vm.load(package.program, false).expect("load failed");
    assert_eq!(vm.run().expect("run failed"), 0);
    assert_eq!(vm.host().take_out(), "room-42\n");
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn gc_collects_unreachable_cycles() {
    {
        let a = Value::list(Vec::new());
        let b = Value::list(Vec::new());
        if let (Value::List(left), Value::List(right)) = (&a, &b) {
            left.borrow_mut().push(b.clone());
            right.borrow_mut().push(a.clone());
        }
    }
    let stats = collect_cycles();
    assert!(
        stats.collected >= 2,
        "expected the two-object cycle to be collected, got {stats:?}"
    );
}

#[test]
fn gc_keeps_reachable_objects() {
    let keep = Value::list(vec![Value::Int(7)]);
    let stats = collect_cycles();
    assert_eq!(stats.collected, 0, "reachable list must survive: {stats:?}");
    if let Value::List(items) = &keep {
        assert_eq!(items.borrow().len(), 1);
    }
}

#[test]
fn gc_runs_automatically_at_allocation_threshold() {
    // Two tracked allocations per cycle; the threshold is 4096.
    for _ in 0..4096 {
        let a = Value::list(Vec::new());
        let b = Value::list(Vec::new());
        if let (Value::List(left), Value::List(right)) = (&a, &b) {
            left.borrow_mut().push(b.clone());
            right.borrow_mut().push(a.clone());
        }
    }
    // Automatic sweeps reclaimed all but the final, still-unlinked cycle.
    let stats = collect_cycles();
    assert!(
        stats.collected <= 2,
        "automatic threshold collection should have swept prior cycles: {stats:?}"
    );
}

#[test]
fn wanglib_reload_unloads_old_module_code() {
    let stamp = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let dir = std::env::temp_dir().join(format!("wang-lib-reload-{stamp}"));
    fs::create_dir_all(&dir).unwrap();
    let source = dir.join("main.wang");

    fs::write(
        &source,
        "hot var generation: int = 1;\nfn old_only() -> int { return 1; }\nfn old_second() -> int { return 11; }\nfn main() { io.println(\"a:{generation}:{old_only()}\"); }\n",
    )
    .unwrap();
    let first = build(&source).expect("first build failed");
    let first_lib = dir.join("first.wanglib");
    wanglib::pack(&first, Some(&first_lib)).expect("first pack failed");
    let first = wanglib::open(&first_lib).expect("first open failed");
    let mut vm = Vm::new(BufferHost::new());
    vm.load(first.program, false).expect("first load failed");
    assert_eq!(vm.run().expect("first run failed"), 0);
    assert_eq!(vm.host().take_out(), "a:1:1\n");
    assert!(vm
        .project()
        .unwrap()
        .functions
        .keys()
        .any(|key| key.ends_with("old_only")));

    fs::write(
        &source,
        "hot var generation: int = 2;\nfn new_only() -> int { return 2; }\nfn main() { io.println(\"b:{generation}:{new_only()}\"); }\n",
    )
    .unwrap();
    let second = build(&source).expect("second build failed");
    let second_lib = dir.join("second.wanglib");
    wanglib::pack(&second, Some(&second_lib)).expect("second pack failed");
    let second = wanglib::open(&second_lib).expect("second open failed");
    vm.load(second.program, true).expect("second load failed");
    assert_eq!(vm.run().expect("second run failed"), 0);
    // `generation` is a hot global: new code runs, old value survives.
    assert_eq!(vm.host().take_out(), "b:1:2\n");
    assert!(
        !vm.project()
            .unwrap()
            .functions
            .keys()
            .any(|key| key.ends_with("old_only")),
        "old module function must be unloaded"
    );
    assert!(
        !vm.project()
            .unwrap()
            .functions
            .keys()
            .any(|key| key.ends_with("old_second")),
        "every old module function must be unloaded"
    );
    assert!(
        vm.project()
            .unwrap()
            .functions
            .keys()
            .any(|key| key.ends_with("new_only")),
        "new module function must be installed"
    );
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn interface_methods_dispatch_on_runtime_class() {
    let source = r#"
interface Shape {
    fn area() -> float64;
}

class Circle implements Shape {
    radius: float64;
    fn area() -> float64 { return 3.0 * self.radius * self.radius; }
}

class Rect implements Shape {
    width: float64;
    height: float64;
    fn area() -> float64 { return self.width * self.height; }
}

fn measure(shape: Shape) -> float64 {
    return shape.area();
}

fn main() {
    let circle: Shape = new Circle { radius: 2.0 };
    let rect: Shape = new Rect { width: 3.0, height: 4.0 };
    io.println("circle={measure(circle)}");
    io.println("rect={measure(rect)}");
}
"#;
    let (code, out) = run_source(source);
    assert_eq!(code, 0);
    assert_eq!(out, "circle=12.0\nrect=12.0\n");
}

#[test]
fn class_missing_interface_method_is_rejected() {
    let source = r#"
interface Shape {
    fn area() -> float64;
}

class Broken implements Shape {
    radius: float64;
}

fn main() {}
"#;
    let files = vec![("main.wang".to_string(), source.to_string())];
    let error = build_sources("main.wang", &files).expect_err("missing method must fail");
    assert!(error.iter().any(|diagnostic| diagnostic
        .message
        .contains("does not implement interface method")));
}

#[test]
fn mock_registry_replaces_values() {
    let source = r#"
fn main() {
    mock.set("player", "Neko");
    io.println(mock.get("player"));
    io.println(mock.has("player"));
    mock.clear();
    io.println(mock.has("player"));
}
"#;
    let (code, out) = run_source(source);
    assert_eq!(code, 0);
    assert_eq!(out, "Neko\ntrue\nfalse\n");
}

#[test]
fn thread_builtins_report_a_valid_runtime() {
    let source = r#"
fn main() {
    let id = thread.id();
    let parallel = thread.available_parallelism();
    thread.yield_now();
    io.println(id >= 0);
    io.println(parallel >= 1);
}
"#;
    let (code, out) = run_source(source);
    assert_eq!(code, 0);
    assert_eq!(out, "true\ntrue\n");
}

#[test]
fn wang_func_accepts_scalar_arguments_and_joins_before_exit() {
    let source = r#"
fn worker(id: int) {
    time.sleep_ms(10);
}

fn main() {
    wang func worker(1);
    io.println("main done");
}
"#;
    let (code, out) = run_source(source);
    assert_eq!(code, 0);
    assert_eq!(out, "main done\n");
}

#[test]
fn linq_methods_filter_map_and_aggregate() {
    let source = r#"
fn is_even(n: int) -> bool {
    return n % 2 == 0;
}

fn square(n: int) -> int {
    return n * n;
}

fn main() {
    let xs: List<int> = list.new();
    xs.push(1);
    xs.push(2);
    xs.push(3);
    xs.push(4);
    let evens = xs.where(is_even);
    io.println(evens);
    io.println(evens.map(square));
    io.println(xs.any(is_even));
    io.println(xs.all(is_even));
    io.println(xs.count(is_even));
    io.println(xs.first(is_even));
}
"#;
    let (code, out) = run_source(source);
    assert_eq!(code, 0);
    assert_eq!(out, "[2, 4]\n[4, 16]\ntrue\nfalse\n2\n2\n");
}

#[test]
fn extension_functions_use_uniform_call_syntax() {
    let source = r#"
class Player {
    name: string;
}

fn greet(player: Player) -> string {
    return "hi " + player.name;
}

fn shout(text: string) -> string {
    return text.to_upper() + "!";
}

fn main() {
    let p = new Player { name: "Neko" };
    io.println(p.greet());
    io.println("wang".shout());
}
"#;
    let (code, out) = run_source(source);
    assert_eq!(code, 0);
    assert_eq!(out, "hi Neko\nWANG!\n");
}

#[test]
fn linq_requires_a_function_reference() {
    let source = r#"
fn main() {
    let xs: List<int> = list.new();
    xs.push(1);
    io.println(xs.where(1));
}
"#;
    let files = vec![("main.wang".to_string(), source.to_string())];
    let error = build_sources("main.wang", &files).expect_err("non-function predicate must fail");
    assert!(
        error
            .iter()
            .any(|diagnostic| diagnostic.message.contains("expects a predicate")),
        "{error:?}"
    );
}

#[test]
fn any_requires_an_explicit_downcast() {
    let source = r#"
class Player {
    name: string;
}

fn main() {
    let player: any = new Player { name: "Neko" };
    io.println(reflect.is_type(player, "Player"));
    let typed = player as Player;
    io.println(typed.name);

    let number: any = 41;
    io.println((number as int) + 1);
}
"#;
    let (code, out) = run_source(source);
    assert_eq!(code, 0);
    assert_eq!(out, "true\nNeko\n42\n");
}

#[test]
fn any_does_not_flow_back_implicitly() {
    let source = r#"
fn main() {
    let boxed: any = 42;
    let value: int = boxed;
}
"#;
    let files = vec![("main.wang".to_string(), source.to_string())];
    let error = build_sources("main.wang", &files).expect_err("any must not narrow implicitly");
    assert!(
        error
            .iter()
            .any(|diagnostic| diagnostic.message.contains("expected `int64`, found `any`")),
        "{error:?}"
    );
}

#[test]
#[should_panic(expected = "cannot cast")]
fn any_downcast_is_checked_at_runtime() {
    let source = r#"
fn main() {
    let boxed: any = 42;
    let text = boxed as string;
}
"#;
    let _ = run_source(source);
}

#[test]
fn readonly_fields_are_immutable_after_construction() {
    let ok = r#"
class Player {
    readonly id: int;
    name: string;
}

fn main() {
    let p = new Player { id: 7, name: "Neko" };
    io.println("{p.id} {p.name}");
}
"#;
    let (code, out) = run_source(ok);
    assert_eq!(code, 0);
    assert_eq!(out, "7 Neko\n");

    let bad = r#"
class Player {
    readonly id: int;
}

fn main() {
    let p = new Player { id: 7 };
    p.id = 9;
}
"#;
    let files = vec![("main.wang".to_string(), bad.to_string())];
    let error = build_sources("main.wang", &files).expect_err("readonly assignment must fail");
    assert!(
        error
            .iter()
            .any(|diagnostic| diagnostic.message.contains("is readonly")),
        "{error:?}"
    );
}

#[test]
#[should_panic(expected = "is readonly")]
fn readonly_fields_cannot_be_mutated_through_reflect() {
    let source = r#"
class Player {
    readonly id: int;
}

fn main() {
    let p = new Player { id: 7 };
    reflect.field_set(p, "id", 9);
}
"#;
    let (code, _out) = run_source(source);
    assert_eq!(code, 0);
}

#[test]
fn read_only_collections_expose_queries_but_reject_mutation() {
    let ok = r#"
fn is_even(n: int) -> bool {
    return n % 2 == 0;
}

fn main() {
    let xs: List<int> = list.new();
    xs.push(1);
    xs.push(2);
    xs.push(3);
    let ro: ReadOnlyList<int> = xs;
    io.println(ro.len());
    io.println(ro.where(is_even));
}
"#;
    let (code, out) = run_source(ok);
    assert_eq!(code, 0);
    assert_eq!(out, "3\n[2]\n");

    let bad = r#"
fn main() {
    let xs: List<int> = list.new();
    let ro: ReadOnlyList<int> = xs;
    ro.push(4);
}
"#;
    let files = vec![("main.wang".to_string(), bad.to_string())];
    let error = build_sources("main.wang", &files).expect_err("ReadOnlyList must reject push");
    assert!(
        error
            .iter()
            .any(|diagnostic| diagnostic.message.contains("ReadOnlyList")),
        "{error:?}"
    );
}

#[test]
fn uppercase_names_are_public_and_lowercase_names_are_private() {
    let files = vec![
        (
            "main.wang".to_string(),
            r#"
import "lib.wang" as lib;

fn main() {
    io.println(lib.PublicApi());
    io.println(lib.hiddenApi());
}
"#
            .to_string(),
        ),
        (
            "lib.wang".to_string(),
            r#"
fn PublicApi() -> int {
    return 1;
}

fn hiddenApi() -> int {
    return 2;
}
"#
            .to_string(),
        ),
    ];
    let error = build_sources("main.wang", &files).expect_err("lowercase function must be private");
    assert!(
        error
            .iter()
            .any(|diagnostic| diagnostic.message.contains("is private")),
        "{error:?}"
    );
}

#[test]
fn lowercase_methods_are_private_across_modules() {
    let files = vec![
        (
            "main.wang".to_string(),
            r#"
import "lib.wang" as lib;

fn main() {
    let box = new lib.Box { value: 1 };
    io.println(box.ReadValue());
    io.println(box.hidden());
}
"#
            .to_string(),
        ),
        (
            "lib.wang".to_string(),
            r#"
class Box {
    value: int;

    fn ReadValue() -> int {
        return self.value;
    }

    fn hidden() -> int {
        return 0;
    }
}
"#
            .to_string(),
        ),
    ];
    let error = build_sources("main.wang", &files).expect_err("lowercase method must be private");
    assert!(
        error
            .iter()
            .any(|diagnostic| diagnostic.message.contains("is private")),
        "{error:?}"
    );
}

#[test]
fn channels_pass_values_between_coroutines() {
    let source = r#"
fn worker(ch: Channel<int>) {
    ch.send(41);
}

fn main() {
    let ch: Channel<int> = channel.create(1);
    wang func worker(ch);
    let value = ch.receive();
    io.println("{value}");
    ch.close();
}
"#;
    let (code, out) = run_source(source);
    assert_eq!(code, 0);
    assert_eq!(out, "41\n");
}

#[test]
fn channel_select_reports_the_ready_index() {
    let source = r#"
fn main() {
    let a: Channel<int> = channel.create(1);
    let b: Channel<int> = channel.create(1);
    b.send(9);
    let ready: [Channel<int>] = [a, b];
    let index = channel.select(ready);
    io.println("{index}");
    let value = b.receive();
    io.println("{value}");
}
"#;
    let (code, out) = run_source(source);
    assert_eq!(code, 0);
    assert_eq!(out, "1\n9\n");
}

#[test]
fn tasks_join_and_report_completion() {
    let source = r#"
fn worker(ch: Channel<int>) {
    ch.send(7);
}

fn main() {
    let ch: Channel<int> = channel.create(1);
    let task: Task = task.launch(worker, ch);
    let value = ch.receive();
    let joined = task.join();
    io.println("{value} {joined} {task.isDone()} {task.isCompleted()}");
}
"#;
    let (code, out) = run_source(source);
    assert_eq!(code, 0);
    assert_eq!(out, "7 true true true\n");
}

#[test]
fn task_cancel_interrupts_a_cooperative_loop() {
    let source = r#"
fn spin() {
    while (true) {
        time.sleep_ms(1);
    }
}

fn main() {
    let task: Task = task.launch(spin);
    time.sleep_ms(5);
    let requested = task.cancel();
    let joined = task.join();
    io.println("{requested} {joined} {task.isCancelled()}");
}
"#;
    let (code, out) = run_source(source);
    assert_eq!(code, 0);
    assert_eq!(out, "true false true\n");
}

#[test]
fn nested_task_join_grows_the_worker_pool() {
    let source = r#"
fn child(ch: Channel<int>) {
    ch.send(1);
}

fn parent(ch: Channel<int>) {
    let task: Task = task.launch(child, ch);
    if (task.join()) {
        ch.send(2);
    }
}

fn main() {
    let n = 64;
    let ch: Channel<int> = channel.unlimited();
    for i in 0..n {
        wang func parent(ch);
    }
    var sum: int = 0;
    for i in 0..n * 2 {
        sum = sum + ch.receive();
    }
    io.println("{sum}");
}
"#;
    let (code, out) = run_source(source);
    assert_eq!(code, 0);
    assert_eq!(out, "192\n");
}

#[test]
fn cancellation_tokens_cancel_every_task_that_shares_them() {
    let source = r#"
fn spin(token: CancellationToken) {
    while (true) {
        time.sleep_ms(1);
    }
}

fn main() {
    let token = cancel.token();
    let task: Task = task.launch_with(token, spin, token);
    time.sleep_ms(5);
    token.cancel();
    let joined = task.join();
    io.println("{token.isCancelled()} {joined}");
}
"#;
    let (code, out) = run_source(source);
    assert_eq!(code, 0);
    assert_eq!(out, "true false\n");
}

#[test]
fn val_is_an_immutable_binding_like_let() {
    let source = r#"
fn main() {
    val hp = 100;
    val name = "Neko";
    io.println("{name} {hp}");
}
"#;
    let (code, out) = run_source(source);
    assert_eq!(code, 0);
    assert_eq!(out, "Neko 100\n");
}

#[test]
fn val_rejects_reassignment() {
    let source = r#"
fn main() {
    val x = 1;
    x = 2;
}
"#;
    let files = vec![("main.wang".to_string(), source.to_string())];
    let err = build_sources("main.wang", &files).expect_err("val must be assignable only once");
    let text = err.iter().map(|d| d.message.clone()).collect::<Vec<_>>().join("\n");
    assert!(text.contains("immutable"), "unexpected diagnostics: {text}");
}
