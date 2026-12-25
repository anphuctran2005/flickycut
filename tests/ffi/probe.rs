use std::thread;
use std::time::Instant;

#[repr(C)]
#[derive(Clone, Copy)]
struct Vtx { x: f32, y: f32, c: u32, t: i64 }

#[link(name = "fc_probe")]
unsafe extern "C" {
    fn fc_abi_version() -> u32;
    fn fc_add(a: i64, b: i32) -> i64;
    fn fc_mulf(a: f32, b: f32) -> f32;
    fn fc_many(a: i32, b: f32, c: i64, d: f64, e: u32, f: f32) -> f64;
    fn fc_sum(v: *const Vtx, n: usize) -> f32;
    fn fc_fill(out: *mut Vtx) -> i32;
    fn fc_tid() -> u32;
}

fn hammer(n: i64) -> i64 {
    let mut s: i64 = 0;
    let mut i: i64 = 0;
    while i < n { s = unsafe { fc_add(s, 1) }; i += 1; }
    s
}

fn main() {
    unsafe {
        assert!(fc_abi_version() == 1);
        assert!(fc_add(-5_000_000_000, -3) == -5_000_000_003);
        assert!(fc_mulf(1.5, -4.0) == -6.0);
        assert!(fc_many(-1, 0.5, 10, 0.25, 4, 2.0) == 15.75);
        let v = vec![Vtx { x: 2.0, y: 3.0, c: 1, t: -2 }, Vtx { x: 0.5, y: 4.0, c: 0, t: 5 }];
        assert!(fc_sum(v.as_ptr(), v.len()) == 12.0);
        let mut o = Vtx { x: 0.0, y: 0.0, c: 0, t: 0 };
        assert!(fc_fill(&mut o) == 0);
        assert!(o.x == 1.5 && o.y == 2.5 && o.c == 7 && o.t == -9_000_000_000);
    }
    let start = Instant::now();
    let main_id = unsafe { fc_tid() };
    let mut all = Vec::new();
    for _ in 0..4 {
        all.push(thread::spawn(move || { assert!(unsafe { fc_tid() } != main_id); hammer(2_000_000) }));
    }
    let mut total = hammer(2_000_000);
    for h in all { total += h.join().unwrap(); }
    assert!(total == 10_000_000);
    println!("probe ok: {} calls on 5 threads in {} ms", total, start.elapsed().as_millis());
}
