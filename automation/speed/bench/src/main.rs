//! speedbench seed <new dir> | counts <store dir> | times <store dir> | request
//! `counts` and `times` write into the store: give them a throwaway copy.
mod count;
mod ops;
mod request;
mod seed;

use serde_json::{Map, Value, json};
use std::path::Path;
use std::time::Instant;

#[global_allocator]
static ALLOC: count::Counting = count::Counting;

fn put(out: &mut Map<String, Value>, name: &str, c: [u64; 4]) {
    for (key, v) in ["allocs", "alloc_bytes", "sql_statements", "sql_steps"]
        .iter()
        .zip(c)
    {
        out.insert(format!("store.{name}.{key}"), json!(v));
    }
}

fn counts(dir: &Path) -> Value {
    count::install();
    // The first open migrates and registers; what is counted is a normal start.
    drop(ops::open(dir));
    let mut out = Map::new();
    put(
        &mut out,
        "parse_packs",
        count::of(|| drop(std::hint::black_box(ops::packs()))),
    );
    let mut store = None;
    put(&mut out, "open", count::of(|| store = Some(ops::open(dir))));
    let mut s = store.unwrap();
    for (name, f) in ops::READS.iter().chain(ops::WRITES) {
        put(&mut out, name, count::of(|| f(&mut s)));
    }
    out.into()
}

fn median(n: usize, mut f: impl FnMut()) -> f64 {
    let mut v: Vec<f64> = (0..n)
        .map(|_| {
            let t = Instant::now();
            f();
            t.elapsed().as_secs_f64() * 1e3
        })
        .collect();
    v.sort_by(f64::total_cmp);
    v[n / 2]
}

fn times(dir: &Path) -> Value {
    drop(ops::open(dir));
    let mut out = Map::new();
    let mut add = |name: &str, ms: f64| {
        out.insert(
            format!("store.{name}.ms"),
            json!((ms * 1000.0).round() / 1000.0),
        );
    };
    add(
        "parse_packs",
        median(9, || drop(std::hint::black_box(ops::packs()))),
    );
    add(
        "open",
        median(7, || drop(std::hint::black_box(ops::open(dir)))),
    );
    let mut s = ops::open(dir);
    for (name, f) in ops::READS {
        add(name, median(9, || f(&mut s)));
    }
    for (name, f) in ops::WRITES {
        add(name, median(21, || f(&mut s)));
    }
    out.into()
}

fn main() {
    let a: Vec<String> = std::env::args().collect();
    let out = match a[1].as_str() {
        "seed" => seed::year(Path::new(&a[2])),
        "counts" => counts(Path::new(&a[2])),
        "times" => times(Path::new(&a[2])),
        "request" => request::sizes(),
        _ => panic!("seed|counts|times <dir> | request"),
    };
    println!("{out}");
}
