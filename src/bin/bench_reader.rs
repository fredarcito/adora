//! Headless latency check. Run with cargo run --release --bin bench_reader.
use lumina::{bible::Bible, percentile};
use std::{hint::black_box, time::Instant};

fn main() {
    let start = Instant::now();
    let bible = Bible::load();
    println!(
        "{} referencias · carga {:.1} ms",
        bible.verses.len(),
        start.elapsed().as_secs_f64() * 1000.
    );
    for (label, queries) in [
        ("Referencia", ["jn 4 1", "sal 23", "1 co 13:4", "apoc 21:4"]),
        (
            "Frase",
            [
                "jehova es mi pastor",
                "en el principio",
                "dios es amor",
                "frase sin coincidencias",
            ],
        ),
    ] {
        let mut times = vec![];
        for i in 0..400 {
            let start = Instant::now();
            black_box(bible.search(black_box(queries[i % queries.len()])));
            times.push(start.elapsed().as_secs_f64() * 1000.);
        }
        println!(
            "{label} · p50 {:.3} ms · p95 {:.3} ms",
            percentile(&times, 50).unwrap(),
            percentile(&times, 95).unwrap()
        );
    }
}
