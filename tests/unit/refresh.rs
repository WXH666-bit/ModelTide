use super::*;

#[test]
fn clock_and_publication() {
    let mut cfg = preferences(
        &json!({"theme":"bad","language":"fr","timezone":"UTC","refreshIntervalMinutes":-3}),
    );
    assert_eq!(cfg["language"], "zh-CN");
    assert_eq!(cfg["theme"], "violet");
    assert_eq!(cfg["refreshIntervalMinutes"], 30);
    for n in [0., 1.5, 1441.] {
        assert!(validate("refreshIntervalMinutes", &json!(n)).is_err())
    }
    for n in [1, 5, 15, 60, 1440] {
        assert!(validate("refreshIntervalMinutes", &json!(n)).is_ok())
    }
    cfg["timezone"] = json!("America/Los_Angeles");
    let now = "2026-11-01T06:50:00Z".parse::<DateTime<Utc>>().unwrap();
    let (tx, rx) = mpsc::channel();
    let svc = Service {
        tx,
        stop: Arc::new(AtomicBool::new(false)),
        owner: None,
        state: Arc::new(Mutex::new(State {
            cfg,
            day: "2026-10-31".parse().unwrap(),
            instance: 0,
            version: 1,
            epoch: 0,
            refreshing: false,
            last: Some(now),
            attempt: None,
            failure: None,
            common: HashMap::new(),
            extra: VecDeque::new(),
            command: String::new(),
            sequence: 0,
        })),
    };
    let mut s = svc.state.lock().unwrap();
    let q = Query::new(&Value::Null, now, s.timezone()).unwrap();
    s.common.insert(q.clone(), json!({"valid":true}));
    svc.schedule_at(&mut s, false, now + Duration::minutes(9));
    assert!(rx.try_recv().is_err());
    s.cfg["refreshIntervalMinutes"] = json!(5);
    svc.schedule_at(&mut s, false, now + Duration::minutes(9));
    svc.schedule_at(&mut s, true, now + Duration::minutes(9));
    assert!(matches!(rx.try_recv(), Ok(Work::Refresh)));
    assert!(rx.try_recv().is_err());
    assert!(s.cached(&q).is_some());
    svc.schedule_at(&mut s, false, now + Duration::minutes(10));
    assert!(s.cached(&q).is_none());
    assert_eq!(s.epoch, 1);
    assert!(rx.try_recv().is_err());
    s.refreshing = false;
    s.failure = Some("error".into());
    svc.schedule_at(&mut s, false, now + Duration::minutes(11));
    assert!(rx.try_recv().is_err());
    svc.schedule_at(&mut s, false, now + Duration::hours(8));
    assert!(matches!(rx.try_recv(), Ok(Work::Refresh)));
    svc.stop();
    s.refreshing = false;
    svc.schedule_at(&mut s, true, now);
    assert!(matches!(rx.try_recv(), Ok(Work::Stop)));
    assert!(rx.try_recv().is_err());
}
