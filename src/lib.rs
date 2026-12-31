pub fn percentile(values: &[f64], pct: usize) -> Option<f64> {
    let mut sorted = values.to_vec();
    sorted.sort_by(f64::total_cmp);
    sorted
        .get((sorted.len() * pct).div_ceil(100).checked_sub(1)?)
        .copied()
}

#[test]
fn nearest_rank() {
    assert_eq!(percentile(&[], 95), None);
    assert_eq!(percentile(&[3., 1., 2.], 50), Some(2.));
    assert_eq!(
        percentile(&(1..=100).map(f64::from).collect::<Vec<_>>(), 95),
        Some(95.)
    );
}

pub mod analysis;
pub mod bible;
pub mod catalog;
pub mod clips;
pub mod cloud;
pub mod ebible;
pub mod lrclib;
pub mod media;
pub mod songs;
pub mod songselect;
pub mod theme;
pub mod versions;
