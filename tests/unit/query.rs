use super::*;

#[test]
fn utc_boundaries_follow_the_local_calendar() {
    let now = "2026-07-30T12:00:00Z".parse().unwrap();
    for (range, count) in [("7d", 8), ("30d", 31), ("month", 31)] {
        let q = Query::new(&json!({"range":range}), now, "Asia/Shanghai").unwrap();
        let cuts = q.day_boundaries().unwrap();
        assert_eq!(cuts.len(), count);
        assert_eq!(cuts.last().unwrap(), "2026-07-30T16:00:00.000Z");
    }

    for (zone, day, hours) in [
        ("America/Los_Angeles", "2026-03-08", 23),
        ("America/Los_Angeles", "2026-11-01", 25),
        ("America/Sao_Paulo", "2018-11-04", 23), // missing midnight
        ("America/Havana", "2026-11-01", 25),    // repeated midnight
        ("Pacific/Apia", "2011-12-30", 0),       // skipped day
    ] {
        let params = json!({"range":"custom","start":day,"end":day});
        let q = Query::new(&params, now, zone).unwrap();
        let cuts = q.day_boundaries().unwrap();
        let start = cuts[0].parse::<DateTime<Utc>>().unwrap();
        let end = cuts[1].parse::<DateTime<Utc>>().unwrap();
        assert_eq!(end - start, Duration::hours(hours), "{zone} {day}");
    }
}
