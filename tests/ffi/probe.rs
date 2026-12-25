use std::thread;
use std::time::Instant;

#[repr(C)]
#[derive(Clone, Copy)]
struct Vtx { x: f32, y: f32, c: u32, t: i64 }

#[link(name = "re_probe")]
unsafe extern "C" {
    fn re_abi_version() -> u32;
    fn re_add(a: i64, b: i32) -> i64;
    fn re_mulf(a: f32, b: f32) -> f32;
    fn re_many(a: i32, b: f32, c: i64, d: f64, e: u32, f: f32) -> f64;
    fn re_sum(v: *const Vtx, n: usize) -> f32;
    fn re_fill(out: *mut Vtx) -> i32;
    fn re_tid() -> u32;
}

fn hammer(n: i64) -> i64 {
    let mut s: i64 = 0;
    let mut i: i64 = 0;
    while i < n { s = unsafe { re_add(s, 1) }; i += 1; }
    s
}

fn main() {
    unsafe {
        assert!(re_abi_version() == 1);
        assert!(re_add(-5_000_000_000, -3) == -5_000_000_003);
        assert!(re_mulf(1.5, -4.0) == -6.0);
        assert!(re_many(-1, 0.5, 10, 0.25, 4, 2.0) == 15.75);
        let v = vec![Vtx { x: 2.0, y: 3.0, c: 1, t: -2 }, Vtx { x: 0.5, y: 4.0, c: 0, t: 5 }];
        assert!(re_sum(v.as_ptr(), v.len()) == 12.0);
        let mut o = Vtx { x: 0.0, y: 0.0, c: 0, t: 0 };
        assert!(re_fill(&mut o) == 0);
        assert!(o.x == 1.5 && o.y == 2.5 && o.c == 7 && o.t == -9_000_000_000);
    }
    let start = Instant::now();
    let main_id = unsafe { re_tid() };
    let mut all = Vec::new();
    for _ in 0..4 {
        all.push(thread::spawn(move || { assert!(unsafe { re_tid() } != main_id); hammer(2_000_000) }));
    }
    let mut total = hammer(2_000_000);
    for h in all { total += h.join().unwrap(); }
    assert!(total == 10_000_000);
    println!("probe ok: {} calls on 5 threads in {} ms", total, start.elapsed().as_millis());
}
