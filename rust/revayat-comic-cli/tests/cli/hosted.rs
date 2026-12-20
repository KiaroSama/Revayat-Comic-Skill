use super::Fixture;

use serde_json::{Value, json};
use std::{
    fs,
    io::{BufRead, BufReader, Read, Write},
    net::TcpListener,
    process::Command,
    time::Duration,
};

#[test]
fn hosted_drafts_follow_context_and_preserve_manual_edits() {
    let fixture = Fixture::staged();
    let path = fixture.cwd.as_path().join("comic.json");
    let mut doc = json!({"version":1,"pages":[{"id":"p0001","width":64,"height":64,
        "regions":[{"id":"r1","kind":"speech","source_text":"Hello","bbox":[2,2,50,40]}]}]});
    fs::write(&path, doc.to_string()).unwrap();
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let address = listener.local_addr().unwrap();
    let run = |model: &str| {
        let output = Command::new(&fixture.executable)
            .current_dir(fixture.cwd.as_path())
            .env_remove("REVAYAT_API_KEY")
            .env("REVAYAT_API_BASE", format!("http://{address}/v1"))
            .args([
                "translate",
                "--doc",
                "comic.json",
                "--page",
                "p0001",
                "--model",
                model,
            ])
            .output()
            .unwrap();
        assert!(
            output.status.success(),
            "{}",
            String::from_utf8_lossy(&output.stderr)
        );
        serde_json::from_slice::<Value>(&output.stdout).unwrap()["translated"].clone()
    };
    let respond = || {
        let server = listener.try_clone().unwrap();
        std::thread::spawn(move || {
            let (mut stream, _) = server.accept().unwrap();
            stream
                .set_read_timeout(Some(Duration::from_secs(5)))
                .unwrap();
            let mut reader = BufReader::new(&stream);
            let mut size = 0;
            for line in reader.by_ref().lines() {
                let line = line.unwrap().to_ascii_lowercase();
                if line.is_empty() {
                    break;
                }
                if let Some(value) = line.strip_prefix("content-length: ") {
                    size = value.parse().unwrap();
                }
            }
            reader.read_exact(&mut vec![0; size]).unwrap();
            let body = json!({"choices":[{"message":{"content":"سلام"}}]}).to_string();
            write!(stream,"HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",body.len()).unwrap();
        })
    };
    for (model, scene) in [("a", "day"), ("a", "night"), ("b", "night")] {
        doc["meta"]["scene"] = json!(scene);
        fs::write(&path, doc.to_string()).unwrap();
        let reply = respond();
        assert_eq!(run(model), 1);
        reply.join().unwrap();
        assert_eq!(run(model), 0);
        doc = serde_json::from_slice(&fs::read(&path).unwrap()).unwrap();
    }
    doc["pages"][0]["regions"][0]["target_text"] = json!("درود");
    fs::write(&path, doc.to_string()).unwrap();
    assert_eq!(run("c"), 0);
    assert!(fs::read_to_string(&path).unwrap().contains("درود"));

    let png = fixture.cwd.join("sample.png");
    image::RgbImage::new(64, 64).save(&png).unwrap();
    doc["pages"][0]["image"] = json!("sample.png");
    doc["pages"][0]["sha256"] = json!(revayat_ir::ir::sha256_file(&png).unwrap());
    doc["pages"][0]["regions"][0]["locked"] = json!(true);
    let before = doc.to_string();
    fs::write(&path, &before).unwrap();
    let reply = respond();
    let output = Command::new(&fixture.executable)
        .current_dir(&fixture.cwd)
        .env_remove("REVAYAT_API_KEY")
        .env("REVAYAT_API_BASE", format!("http://{address}/v1"))
        .args([
            "ocr",
            "--verify",
            "--doc",
            "comic.json",
            "--model",
            "reader",
        ])
        .output()
        .unwrap();
    super::success(&output);
    reply.join().unwrap();
    let result = super::json_stdout(&output);
    assert_eq!(result["comparisons"][0]["agrees"], false);
    assert_eq!(fs::read_to_string(path).unwrap(), before);
}
