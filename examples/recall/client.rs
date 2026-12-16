pub mod verified;
use verified::{Disclosure::*, Selection::*, disclose, join_label};

fn first_match<'a>(rows: &[(&'a str, bool)]) -> Option<&'a str> {
    rows.iter()
        .find_map(|&(id, within)| match disclose(within, Search) {
            Reveal => Some(id),
            Suppress => None,
            Redact => panic!("unexpected stub in a search"),
        })
}

fn main() {
    assert_eq!(disclose(false, Scan), Redact);
    assert_eq!(disclose(true, Scan), Reveal);
    assert_eq!(disclose(false, Search), Suppress);
    assert_eq!(disclose(true, Search), Reveal);
    let rows = [("A", false), ("B", true)];
    assert_eq!(first_match(&rows), Some("B"));
    assert_eq!(first_match(&[("B", true)]), Some("B"));
    assert_eq!(first_match(&[("A", false)]), None);
    for a in 0..4u32 {
        for b in 0..4u32 {
            assert_eq!(join_label(a.into(), b.into()), a.max(b).into());
        }
    }
    let joined = join_label(1u32.into(), 3u32.into());
    println!(
        "first match = {}, joined rank = {joined}",
        first_match(&rows).unwrap()
    );
}
