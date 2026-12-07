//! Prints the built-in model's day chart for a path, for checking and tuning the model:
//!
//! ```text
//! cargo run --release -p shackcore --example propagation -- FROM_LAT FROM_LON TO_LAT TO_LON [ssb|cw|ft8] [R12] [YYYY-MM-DD]
//! cargo run --release -p shackcore --example propagation -- -41.27 173.28 51.5 -0.13 ft8 81 2026-12-07
//! ```
//!
//! Each row is a UTC hour: the MUF and LUF, the hops, and the chance (%) of a usable signal on
//! each band from 160 m to 6 m. No ionosonde corrections are applied: this is the median model.

use shackcore::ionosphere::predict::{self, Mode};
use shackcore::ionosphere::{Model, distance_km};

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let num = |i: usize| args.get(i).and_then(|a| a.parse::<f64>().ok());
    let (Some(a0), Some(a1), Some(b0), Some(b1)) = (num(0), num(1), num(2), num(3)) else {
        eprintln!(
            "usage: propagation FROM_LAT FROM_LON TO_LAT TO_LON [ssb|cw|ft8] [R12] [YYYY-MM-DD]"
        );
        std::process::exit(2);
    };
    let mode = args.get(4).and_then(|m| Mode::parse(m)).unwrap_or_default();
    let r12 = num(5).unwrap_or(80.0);
    let day = args
        .get(6)
        .and_then(|d| shackcore::ionosonde::unix_from_iso(&format!("{d}T00:00:00")))
        .unwrap_or_else(|| {
            let now = std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map_or(0, |d| d.as_secs() as i64);
            now - now.rem_euclid(86_400)
        });
    let (from, to) = ((a0, a1), (b0, b1));
    println!("{:.0} km, {mode:?}, R12 {r12}", distance_km(from, to));
    let bands: Vec<String> = predict::BANDS
        .iter()
        .map(|(b, _)| format!("{:>4}", b.trim_end_matches('m')))
        .collect();
    println!("UTC   MUF   LUF hops {}", bands.join(""));
    for h in 0..24 {
        let o = predict::outlook(&Model::new(day + h * 3600, r12), from, to, mode);
        let cells: Vec<String> = o
            .bands
            .iter()
            .map(|b| format!("{:>4}", b.reliability))
            .collect();
        println!(
            "{h:02}  {:>5.1} {:>5} {:>4} {}",
            o.muf,
            o.luf.map_or("-".into(), |l| format!("{l:.1}")),
            o.hops,
            cells.join("")
        );
    }
}
