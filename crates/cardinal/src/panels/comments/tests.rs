use super::*;

#[test]
fn timestamps_round_trip() {
    for secs in [0, 951_782_400, 1_794_168_180, 4_102_444_799] {
        assert_eq!(parse_secs(&rfc3339(secs)), Some(secs));
    }
    assert_eq!(rfc3339(951_782_400), "2000-02-29T00:00:00Z");
}
