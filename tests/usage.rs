use chrono::{DateTime, Utc};
use modeltide::{
    parser::State,
    query::{zone, Query},
    store::Store,
    LOCALE,
};
use serde_json::{json, Value};
use std::{fs, path::Path, sync::atomic::AtomicBool, time::Instant};

fn fixed(s: &str) -> DateTime<Utc> {
    s.parse().unwrap()
}
fn usage(i: i64, o: i64) -> Value {
    json!({"input_tokens":i,"output_tokens":o,"cached_input_tokens":i/2,"reasoning_output_tokens":o/2})
}
fn event(ts: &str, i: i64, o: i64) -> Value {
    json!({"type":"event_msg","timestamp":ts,"payload":{"type":"token_count","info":{"total_token_usage":usage(i,o)}}})
}
#[test]
fn accounting() {
    let mut s = State::default();
    let stamp = "2026-11-01T08:30:00Z";
    let mut start = event(stamp, 1000, 200);
    start["payload"]["info"]["last_token_usage"] = usage(100, 20);
    assert!(s.parse(&start).is_err());
    s.parse(&json!({"type":"session_meta","payload":{"id":"s"}}))
        .unwrap();
    let e = s.parse(&start).unwrap().unwrap();
    assert_eq!(e.delta.total(), 120);
    assert!(e.uncertain);
    assert!(s.parse(&start).unwrap().is_none());
    s.parse(&json!({"type":"turn_context","payload":{"model":"new"}}))
        .unwrap();
    let next = event(stamp, 1100, 240);
    let delta = s.parse(&next).unwrap().unwrap();
    assert_eq!(delta.model, "new");
    assert_eq!(delta.delta.cached, 50);
    assert_eq!(delta.delta.reasoning, 20);
    assert!(!delta.uncertain);
    let mut reset = event(stamp, 50, 10);
    reset["payload"]["info"]["total_token_usage"]["cached_input_tokens"] = json!(100);
    let delta = s.parse(&reset).unwrap().unwrap();
    assert_eq!(delta.delta.cached, 50);
    assert!(delta.uncertain);
    assert!(s
        .parse(&json!({"type":"event_msg","payload":{"type":"token_count","info":null}}))
        .unwrap()
        .is_none());
}
#[test]
fn calendar_coverage_and_model_groups() {
    let store = Store::open(Path::new(":memory:")).unwrap();
    let run = |zone: &str, ts: &str, params: Value| {
        store
            .query(&Query::new(&params, fixed(ts), zone).unwrap())
            .unwrap()
    };
    for region in LOCALE["timezones"].as_array().unwrap() {
        zone(region["id"].as_str().unwrap()).unwrap();
    }
    let la = "America/Los_Angeles";
    let fall = "2026-11-01T20:00:00Z";
    let spring = run(la, "2026-03-08T20:00:00Z", Value::Null);
    assert_eq!(spring["buckets"].as_array().unwrap().len(), 23);
    assert_eq!(spring["coverage"]["state"], "empty");
    assert!(spring["summary"].is_null());
    for (i, ts) in [
        "2026-11-01T08:30:00.000Z",
        "2026-11-01T09:30:00.000Z",
        "2026-11-04T18:20:00.000Z",
        "2026-11-04T18:40:00.000Z",
    ]
    .iter()
    .enumerate()
    {
        store
            .db
            .execute(
                "INSERT INTO events VALUES(?1,'session',?2,?3,100,20,50,5,0)",
                rusqlite::params![i, ts, if i == 0 { "alpha" } else { "beta" }],
            )
            .unwrap();
    }
    let daily = run(la, fall, json!({}));
    assert_eq!(daily["buckets"].as_array().unwrap().len(), 25);
    assert_eq!(daily["buckets"][1]["label"], "01:00 GMT-7");
    assert_eq!(daily["buckets"][2]["label"], "01:00 GMT-8");
    assert_eq!(daily["buckets"][2]["total"], 120);
    assert_eq!(daily["summary"]["sessions"], 1);
    assert_eq!(daily["summary"]["total"], 240);
    let filtered = run(la, fall, json!({"model":"beta"}));
    assert_eq!(filtered["summary"]["total"], 120);
    assert_eq!(filtered["availableModels"], json!(["alpha", "beta"]));
    assert_eq!(filtered["models"][0]["share"], 1.);
    let now = "2026-11-05T12:00:00Z";
    for (tz, name, total) in [
        ("Asia/Kolkata", "00:00 GMT+5:30", 120),
        ("Asia/Kathmandu", "00:00 GMT+5:45", 240),
    ] {
        let r = run(tz, now, Value::Null);
        assert_eq!(r["buckets"][0]["label"], name);
        assert_eq!(r["buckets"][0]["total"], total);
    }
    for invalid in [
        json!({"timezone":"Invalid"}),
        json!({"range":"unknown"}),
        json!({"range":"custom","start":"2026-02-30","end":"2026-03-01"}),
    ] {
        assert!(Query::new(&invalid, fixed(now), la).is_err());
    }
}
fn add_event(store: &Store, id: usize, stamp: &str, model: &str, input: i64) {
    store
        .db
        .execute(
            "INSERT INTO events VALUES(?1,'s',?2,?3,?4,0,0,0,0)",
            rusqlite::params![id, stamp, model, input],
        )
        .unwrap();
}

#[test]
fn daily_buckets_use_half_open_intervals_in_timestamp_order() {
    let store = Store::open(Path::new(":memory:")).unwrap();
    // Insert out of order, including a gap, a tie, and both limits of the query.
    for (i, (ts, model, input)) in [
        ("2026-07-03T16:00:00.000Z", "outside", 1000),
        ("2026-07-02T16:00:00.000Z", "a", 30),
        ("2026-06-30T15:59:59.999Z", "outside", 1000),
        ("2026-07-01T15:59:59.999Z", "a", 20),
        ("2026-06-30T16:00:00.000Z", "a", 10),
        ("2026-07-02T16:00:00.000Z", "b", 40),
    ]
    .into_iter()
    .enumerate()
    {
        add_event(&store, i, ts, model, input);
    }
    let mut q = Query::new(
        &json!({"range":"month"}),
        fixed("2026-07-03T12:00:00Z"),
        "Asia/Shanghai",
    )
    .unwrap();
    for (model, expected, total) in [
        (None, json!([30, null, 70]), 100),
        (Some("b"), json!([null, null, 40]), 40),
    ] {
        q.model = model.map(str::to_owned);
        let value = store.query(&q).unwrap();
        let buckets = value["buckets"].as_array().unwrap();
        let actual: Value = buckets.iter().map(|b| b["total"].clone()).collect();
        assert_eq!(actual, expected);
        assert_eq!(value["summary"]["total"], total);
        assert_eq!(value["availableModels"], json!(["a", "b"]));
    }
}

#[test]
fn daily_totals_match_local_dates_through_calendar_transitions() {
    for (zone, transition) in [
        ("America/Los_Angeles", "2026-03-08T10:00:00Z"),
        ("America/Los_Angeles", "2026-11-01T09:00:00Z"),
        ("Asia/Kathmandu", "2026-11-04T18:15:00Z"),
        ("Pacific/Apia", "2011-12-30T10:00:00Z"),
        ("America/Goose_Bay", "2009-11-01T03:01:00Z"),
        ("America/Havana", "2026-11-01T05:00:00Z"),
        ("America/Sao_Paulo", "2018-11-04T03:00:00Z"),
    ] {
        let store = Store::open(Path::new(":memory:")).unwrap();
        let now = fixed(transition);
        let start = now.date_naive().pred_opt().unwrap();
        let end = now.date_naive().succ_opt().unwrap();
        let q = Query::new(
            &json!({"range":"custom","start":start.to_string(),"end":end.to_string()}),
            now,
            zone,
        )
        .unwrap();
        let mut expected = std::collections::BTreeMap::new();
        // Include the millisecond before rollback, even for the one-minute day fragment.
        let offsets = (-192..=192)
            .map(|i| chrono::Duration::minutes(15 * i))
            .chain([chrono::Duration::milliseconds(-1)]);
        for (i, offset) in offsets.enumerate() {
            let stamp = now + offset;
            let day = stamp.with_timezone(&q.zone).date_naive();
            let input = i as i64 + 1;
            if (start..=end).contains(&day) {
                *expected.entry(day.to_string()).or_insert(0) += input;
            }
            add_event(&store, i, &modeltide::parser::iso(stamp), "a", input);
        }
        let result = store.query(&q).unwrap();
        let buckets = result["buckets"].as_array().unwrap();
        assert_eq!(buckets.len(), 3);
        for bucket in buckets {
            let day = bucket["key"].as_str().unwrap();
            assert_eq!(bucket["total"], json!(expected.get(day)), "{zone} {day}");
        }
        assert_eq!(
            result["summary"]["total"],
            expected.values().sum::<i64>(),
            "{zone}"
        );
    }
}

#[test]
fn incremental_scan_and_private_text() {
    let root = Path::new("tests/tmp/rust-index");
    fs::create_dir_all(root.join("sessions")).unwrap();
    let file = root.join("sessions/test.jsonl");
    let mut store = Store::open(Path::new(":memory:")).unwrap();
    let lines = format!(
        "{}\n{}\n{}\n{}\n{}",
        json!({"type":"session_meta","payload":{"id":"first"}}),
        json!({"type":"turn_context","payload":{"model":"one"}}),
        json!({"type":"response_item","payload":{"content":"private text".repeat(380000)}}),
        r#"{"type":"token_count",bad}"#,
        event("2026-11-01T09:00:00Z", 100, 20)
    );
    fs::write(&file, &lines).unwrap();
    let stop = AtomicBool::new(false);
    store.scan(root, &stop).unwrap();
    assert_eq!(store.coverage.issues, 2);
    assert!(store.coverage.first.is_none());
    fs::write(&file, format!("{lines}\n")).unwrap();
    store.scan(root, &stop).unwrap();
    store.scan(root, &stop).unwrap();
    assert_eq!(
        store
            .db
            .query_row("SELECT count(*) FROM events", [], |r| r.get::<_, i32>(0))
            .unwrap(),
        1
    );
    let state: String = store
        .db
        .query_row("SELECT state FROM files", [], |r| r.get(0))
        .unwrap();
    assert!(!state.contains("private text"));
    assert_eq!(fs::read_to_string(&file).unwrap(), format!("{lines}\n"));
    fs::remove_file(file).unwrap();
}
#[test]
#[ignore = "Run explicitly with cargo test --release --test usage benchmark -- --ignored --nocapture"]
fn benchmark() {
    let root = Path::new("tests/tmp/rust-benchmark");
    fs::create_dir_all(root.join("sessions")).unwrap();
    let start = fixed("2026-09-01T07:00:00Z");
    let now = start + chrono::Duration::days(30) - chrono::Duration::milliseconds(1);
    for day in 0..30 {
        let beginning = start + chrono::Duration::days(day);
        let mut lines = format!(
            "{}\n{}\n",
            json!({"type":"session_meta","timestamp":modeltide::parser::iso(beginning),"payload":{"id":format!("session-{day}")}}),
            json!({"type":"turn_context","payload":{"model":format!("model-{}",day%4)}})
        );
        for i in 1..=1000 {
            let time = beginning + chrono::Duration::milliseconds((i - 1) * 86400);
            let mut row = event(&modeltide::parser::iso(time), 100 * i, 20 * i);
            row["payload"]["info"]["total_token_usage"]["reasoning_output_tokens"] = json!(5 * i);
            lines.push_str(&row.to_string());
            lines.push('\n');
        }
        fs::write(root.join(format!("sessions/{day}.jsonl")), lines).unwrap();
    }
    let database = root.join(format!("index-{}.sqlite", std::process::id()));
    let mut store = Store::open(&database).unwrap();
    let stop = AtomicBool::new(false);
    for phase in ["first", "unchanged"] {
        let time = Instant::now();
        store.scan(root, &stop).unwrap();
        println!("{phase} scan {:?}", time.elapsed());
        for range in ["today", "7d", "30d"] {
            let query = Query::new(&json!({"range":range}), now, "America/Los_Angeles").unwrap();
            let t = Instant::now();
            let value = store.query(&query).unwrap();
            println!("{phase} {range} {:?}", t.elapsed());
            if range == "30d" {
                let days = value["buckets"].as_array().unwrap();
                assert_eq!(days.len(), 30);
                assert!(days.iter().all(|day| day["total"] == 120_000));
                assert_eq!(
                    value["summary"],
                    json!({"input":3000000,"output":600000,"cached":1500000,"reasoning":150000,"sessions":30,"total":3600000})
                )
            }
        }
    }
    drop(store);
    fs::remove_file(database).unwrap();
}
