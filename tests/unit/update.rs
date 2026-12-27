use super::*;
use serde_json::json;
fn fixture() -> Value {
    let assets=["ModelTide-9.0.0-Setup-x64.exe","SHA256SUMS.txt"].map(|name|json!({"name":name,"state":"uploaded","size":262144,
 "browser_download_url":format!("https://github.com/WXH666-bit/ModelTide/releases/download/v9.0.0/{name}")}));
    json!({"draft":false,"prerelease":false,"tag_name":"v9.0.0","assets":assets})
}
#[test]
fn update_selection_and_checksum() {
    assert!(newer("1.10.0", "1.9.9").unwrap() && newer("1.3.0", "1.3.0-beta.1").unwrap());
    assert!(!newer("1.2.0", "1.3.0-dev.1").unwrap() && !newer("1.2.0", "1.2.0").unwrap());
    for bad in [
        "1.2",
        "01.2.3",
        "1.2.3\n",
        "1.2.3/../bad",
        "1.2.3-beta.1",
        "1.2.3+build",
    ] {
        assert!(newer(bad, "1.0.0").is_err())
    }
    let mut v = fixture();
    let r = release(&v, VERSION).unwrap().unwrap();
    assert_eq!(r.size, 262144);
    assert!(release(&v, "10.0.0").unwrap().is_none());
    for key in ["draft", "prerelease"] {
        v[key] = json!(true);
        assert!(release(&v, VERSION).is_err());
        v[key] = json!(false);
    }
    for (key, bad) in [
        ("browser_download_url", json!("http://example.org")),
        ("size", json!(0)),
        ("size", json!(536870913)),
        ("state", json!("open")),
    ] {
        let mut m = fixture();
        m["assets"][0][key] = bad;
        assert!(release(&m, VERSION).is_err());
    }
    v["assets"].as_array_mut().unwrap().pop();
    assert!(release(&v, VERSION).is_err());
    let digest = "AB".repeat(32);
    assert_eq!(
        checksum(&format!("{digest} *{}\r\n", r.name), &r.name).unwrap(),
        digest.to_lowercase()
    );
    assert!(checksum(&format!("{digest} wrong.exe"), &r.name).is_err());
    assert!(checksum(&format!("{digest} a\n{digest} a"), "a").is_err());
    assert_eq!(
        arguments(Path::new(r"C:\app with spaces")).unwrap(),
        r"/S /UPDATE /D=C:\app with spaces"
    );
    assert!(arguments(Path::new("relative")).is_err());
    assert!(arguments(Path::new("C:\\bad\"")).is_err());
    assert_eq!(
        product_version(&env::current_exe().unwrap()).unwrap(),
        VERSION
    );
}
#[tokio::test]
async fn update_download_verification_and_cancellation() {
    use std::io::Read;
    use std::net::TcpListener;
    let dir = PathBuf::from("tests/tmp/updater");
    fs::create_dir_all(&dir).unwrap();
    let dest = dir.join("fixture.exe");
    let partial = dir.join("fixture.exe.download");
    let client = Client::builder().no_proxy().build().unwrap();
    for mode in ["ok", "corrupt", "short", "rate", "stalled"] {
        let server = TcpListener::bind("127.0.0.1:0").unwrap();
        let url = format!("http://{}", server.local_addr().unwrap());
        let r = Release {
            version: "9".into(),
            name: "fixture.exe".into(),
            size: 7,
            url: format!("{url}/data"),
            checksums: format!("{url}/sum"),
        };
        let sender = thread::spawn(move || {
            let digest = crate::hash(if mode == "corrupt" { "bad" } else { "fixture" });
            let sum = format!("{digest} *fixture.exe\n");
            for body in [sum.as_str(), if mode == "short" { "x" } else { "fixture" }] {
                let (mut sock, _) = server.accept().unwrap();
                let mut buf = [0; 1024];
                let _ = sock.read(&mut buf).unwrap();
                if mode == "rate" {
                    write!(sock, "HTTP/1.1 403 Forbidden\r\nContent-Length: 0\r\n\r\n").unwrap();
                    break;
                }
                write!(
                    sock,
                    "HTTP/1.1 200 OK\r\nConnection: close\r\nContent-Length: {}\r\n\r\n",
                    body.len()
                )
                .unwrap();
                if mode == "stalled" && body == "fixture" {
                    thread::sleep(Duration::from_millis(350));
                    break;
                }
                write!(sock, "{body}").unwrap();
            }
        });
        let progress = AtomicU64::new(0);
        let limit = if mode == "stalled" { 200 } else { 3000 };
        let result = tokio::time::timeout(
            Duration::from_millis(limit),
            download(&client, &r, &dir, &progress),
        )
        .await;
        match mode {
            "ok" => {
                assert!(result.unwrap().is_ok());
                assert_eq!(progress.load(Ordering::Relaxed), 100);
            }
            "stalled" => assert!(result.is_err()),
            _ => assert!(result.unwrap().is_err()),
        }
        sender.join().unwrap();
        assert_eq!(fs::read(&dest).unwrap(), b"fixture");
        assert!(!partial.exists());
    }
}
