use std::sync::{Arc, Mutex};
use std::thread;

fn worker(counter: Arc<Mutex<usize>>, n: usize) {
    for _ in 0..n {
        let mut guard = counter.lock().unwrap();
        *guard += 1;
    }
}

fn main() {
    let counter = Arc::new(Mutex::new(0usize));
    let mut handles = vec![];
    for _ in 0..4 {
        let c = counter.clone();
        handles.push(thread::spawn(move || worker(c, 1000)));
    }
    for h in handles {
        h.join().unwrap();
    }
    println!("count={}", *counter.lock().unwrap());
}
