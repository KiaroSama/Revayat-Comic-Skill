use super::Fixture;

use serde_json::{Value, json};
use std::{
    fs,
    io::{BufRead, BufReader, Read, Write},
    net::{SocketAddr, TcpListener, TcpStream},
    path::Path,
    process::{Child, Command, Output, Stdio},
    sync::mpsc,
    time::{Duration, Instant},
};

const WAIT: Duration = Duration::from_secs(10);
const BLANK_REPAIR: &str = "iVBORw0KGgoAAAANSUhEUgAAAKAAAACMCAIAAAB0wzU3AAABWElEQVR4nO3RQQkAMAzAwPr3239VjEG4UxDILGnzO4C3DI4zOM7gOIPjDI4zOM7gOIPjDI4zOM7gOIPjDI4zOM7gOIPjDI4zOM7gOIPjDI4zOM7gOIPjDI4zOM7gOIPjDI4zOM7gOIPjDI4zOM7gOIPjDI4zOM7gOIPjDI4zOM7gOIPjDI4zOM7gOIPjDI4zOM7gOIPjDI4zOM7gOIPjDI4zOM7gOIPjDI4zOM7gOIPjDI4zOM7gOIPjDI4zOM7gOIPjDI4zOM7gOIPjDI4zOM7gOIPjDI4zOM7gOIPjDI4zOM7gOIPjDI4zOM7gOIPjDI4zOM7gOIPjDI4zOM7gOIPjDI4zOM7gOIPjDI4zOM7gOIPjDI4zOM7gOIPjDI4zOM7gOIPjDI4zOM7gOIPjDI4zOM7gOIPjDI4zOM7gOIPjDI4zOM7gOIPjDI4zOM7gOIPjDI4zOO4AkLJHNku5kAgAAAAASUVORK5CYII=";

struct Running(Option<Child>);

impl Running {
    fn spawn(command: &mut Command) -> Self {
        let _spawn = super::STAGE_EXEC_LOCK
            .read()
            .unwrap_or_else(|e| e.into_inner());
        Self(Some(
            command
                .stdout(Stdio::piped())
                .stderr(Stdio::piped())
                .spawn()
                .unwrap(),
        ))
    }

    fn finish(mut self) -> Output {
        let deadline = Instant::now() + WAIT;
        loop {
            if self.0.as_mut().unwrap().try_wait().unwrap().is_some() {
                return self.0.take().unwrap().wait_with_output().unwrap();
            }
            assert!(Instant::now() < deadline, "hosted test command timed out");
            std::thread::sleep(Duration::from_millis(5));
        }
    }
}

impl Drop for Running {
    fn drop(&mut self) {
        if let Some(child) = &mut self.0 {
            let _ = child.kill();
            let _ = child.wait();
        }
    }
}

fn ocr_fixture(root: &Path, multiple: bool) -> Vec<u8> {
    fs::create_dir_all(root).unwrap();
    let page = root.join("page.png");
    image::RgbImage::from_pixel(96, 64, image::Rgb([255; 3]))
        .save(&page)
        .unwrap();
    let mut regions = vec![json!({"id":"r1","kind":"speech","bbox":[3,3,25,25]})];
    if multiple {
        regions.extend([
            json!({"id":"r2","kind":"speech","bbox":[28,3,52,25]}),
            json!({"id":"r3","kind":"speech","bbox":[54,3,78,25],"locked":true}),
            json!({"id":"r4","kind":"speech","bbox":[3,27,25,51],"source_text":"recorded"}),
        ]);
    }
    let before = json!({"version":1,"stages":{"proof":{"pages":{}}},"pages":[{
        "id":"p0001","width":96,"height":64,"image":"page.png",
        "sha256":revayat_ir::ir::sha256_file(&page).unwrap(),"regions":regions
    }]})
    .to_string()
    .into_bytes();
    fs::write(root.join("comic.json"), &before).unwrap();
    before
}

fn synthetic_provider() -> TcpListener {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    listener.set_nonblocking(true).unwrap();
    listener
}

fn await_request(listener: &TcpListener, timeout: Duration) -> std::io::Result<TcpStream> {
    await_request_at(listener, timeout, "POST /v1/chat/completions HTTP/1.1")
        .map(|(stream, _)| stream)
}

fn await_request_at(
    listener: &TcpListener,
    timeout: Duration,
    expected: &str,
) -> std::io::Result<(TcpStream, Vec<u8>)> {
    let deadline = Instant::now() + timeout;
    let (stream, _) = loop {
        match listener.accept() {
            Ok(peer) => break peer,
            Err(err) if err.kind() == std::io::ErrorKind::WouldBlock => {
                if Instant::now() >= deadline {
                    return Err(std::io::Error::new(
                        std::io::ErrorKind::TimedOut,
                        "missing loopback provider peer",
                    ));
                }
                std::thread::sleep(Duration::from_millis(5));
            }
            Err(err) => return Err(err),
        }
    };
    stream.set_nonblocking(false)?;
    stream.set_read_timeout(Some(WAIT))?;
    stream.set_write_timeout(Some(WAIT))?;
    let mut reader = BufReader::new(&stream);
    let mut lines = reader.by_ref().lines().take(32);
    assert_eq!(
        lines.next().transpose()?.as_deref(),
        Some(expected)
    );
    let mut size = 0;
    for line in lines {
        let line = line?.to_ascii_lowercase();
        if line.is_empty() {
            break;
        }
        if let Some(value) = line.strip_prefix("content-length: ") {
            size = value.parse().unwrap();
        }
    }
    assert!(size > 0 && size < 256 * 1024);
    let mut body = vec![0; size];
    reader.read_exact(&mut body)?;
    Ok((stream, body))
}

fn reply(mut stream: TcpStream, body: &str) {
    write!(stream, "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}", body.len()).unwrap();
}

fn answer(text: &str) -> String {
    json!({"choices":[{"message":{"content":text}}]}).to_string()
}

fn provider_command(fixture: &Fixture, address: SocketAddr) -> Command {
    let mut command = Command::new(&fixture.executable);
    command
        .current_dir(&fixture.cwd)
        .env_remove("REVAYAT_API_KEY")
        .env("REVAYAT_API_BASE", format!("http://{address}/v1"));
    command
}

#[test]
fn selected_model_receives_ordinary_balloon_and_decline_never_falls_back() {
    let fixture = Fixture::staged();
    let source = image::RgbImage::from_fn(160, 140, |x, y| {
        let paper = (20..100).contains(&x) && (20..120).contains(&y);
        let ink = (42..48).contains(&x) && (52..58).contains(&y);
        image::Rgb([if paper && !ink { 245 } else { 20 }; 3])
    });
    source.save(fixture.cwd.join("page.png")).unwrap();
    super::success(&fixture.run(&["import", "page.png", "--out", "work"], b""));
    let path = fixture.cwd.join("work/comic.json");
    let mut doc: Value = serde_json::from_slice(&fs::read(&path).unwrap()).unwrap();
    doc["pages"][0]["regions"] = json!([
        {"id":"r1","kind":"speech","bbox":[36,46,20,20],"source_text":"A",
            "target_text":"آ","locked":true,"polarity":"light"}
    ]);
    fs::write(&path, doc.to_string()).unwrap();
    super::success(&fixture.run(&["mask", "--doc", "work/comic.json"], b""));
    let before = fs::read(&path).unwrap();
    let listener = synthetic_provider();
    let address = listener.local_addr().unwrap();
    let start = || {
        Running::spawn(
            provider_command(&fixture, address)
                .env("REVAYAT_IMAGE_MODEL", "gpt-image-synthetic")
                .args(["clean", "--doc", "work/comic.json", "--provider", "openai"]),
        )
    };
    let run = start();
    let (stream, bytes) = await_request_at(&listener, WAIT, "POST /v1/images/edits HTTP/1.1")
        .expect("ordinary balloon must reach the explicitly selected edit model");
    for marker in [
        b"name=\"image\"".as_slice(),
        b"name=\"mask\"",
        b"gpt-image-synthetic",
    ] {
        assert!(bytes.windows(marker.len()).any(|window| window == marker));
    }
    reply(stream, r#"{"data":[]}"#);
    let output = run.finish();
    assert!(!output.status.success());
    assert_eq!(fs::read(&path).unwrap(), before);
    assert!(await_request_at(&listener, Duration::ZERO, "POST /v1/images/edits HTTP/1.1").is_err());

    // A synthetic clean-only candidate deliberately changes the entire page;
    // only pixels under the authorized glyph mask may enter the actual output.
    let run = start();
    let (stream, _) = await_request_at(&listener, WAIT, "POST /v1/images/edits HTTP/1.1").unwrap();
    reply(stream, &json!({"data":[{"b64_json":BLANK_REPAIR}]}).to_string());
    super::success(&run.finish());
    let updated: Value = serde_json::from_slice(&fs::read(path).unwrap()).unwrap();
    let page = &updated["pages"][0];
    assert_eq!(page["hosted_repair"]["model"], "gpt-image-synthetic");
    assert_eq!(page["regions"][0]["fill"], "external");
    let cleaned = image::open(
        fixture.cwd.join("work").join(page["clean"].as_str().unwrap()),
    )
    .unwrap()
    .into_rgb8();
    assert_eq!(cleaned.get_pixel(44, 54), &image::Rgb([245; 3]));
    assert_eq!(cleaned.get_pixel(0, 0), source.get_pixel(0, 0));
    let mask = image::open(
        fixture.cwd.join("work").join(page["clean_mask"].as_str().unwrap()),
    )
    .unwrap()
    .into_luma8();
    for (x, y, pixel) in source.enumerate_pixels() {
        if mask.get_pixel(x, y)[0] == 0 {
            assert_eq!(cleaned.get_pixel(x, y), pixel);
        }
    }
    assert!(await_request_at(&listener, Duration::ZERO, "POST /v1/images/edits HTTP/1.1").is_err());
}

#[test]
fn hosted_on_art_cleanup_preserves_badge_and_rejects_incomplete_mask() {
    let fixture = Fixture::staged();
    let source = image::RgbImage::from_fn(160, 140, |x, y| {
        let glyph = ((40..50).contains(&x) || (110..120).contains(&x))
            && (50..65).contains(&y);
        let badge = (75..85).contains(&x) && (55..65).contains(&y);
        image::Rgb([if glyph || badge { 20 } else { 245 }; 3])
    });
    source.save(fixture.cwd.join("page.png")).unwrap();
    super::success(&fixture.run(&["import", "page.png", "--out", "work"], b""));
    let root = fixture.cwd.join("work");
    let path = root.join("comic.json");
    let mut doc: Value = serde_json::from_slice(&fs::read(&path).unwrap()).unwrap();
    doc["meta"]["sfx_policy"] = json!("translate");
    doc["pages"][0]["regions"] = json!([
        {"id":"erase","kind":"sfx","bbox":[25,25,110,80],"source_text":"ERASE",
            "erase":true,"locked":true,"polarity":"light"},
        {"id":"badge","kind":"title","bbox":[70,50,20,25],"source_text":"15","keep":true}
    ]);
    fs::write(&path, doc.to_string()).unwrap();
    super::success(&fixture.run(&["mask", "--doc", "work/comic.json"], b""));
    let complete = fs::read(&path).unwrap();
    let mut partial: Value = serde_json::from_slice(&complete).unwrap();
    let region = &mut partial["pages"][0]["regions"][0];
    let bounds: [u32; 4] = serde_json::from_value(region["mask_bounds"].clone()).unwrap();
    let mut mask = image::open(root.join(region["mask"].as_str().unwrap()))
        .unwrap()
        .into_luma8();
    assert_ne!(mask.get_pixel(45 - bounds[0], 58 - bounds[1])[0], 0);
    assert_ne!(mask.get_pixel(115 - bounds[0], 58 - bounds[1])[0], 0);
    assert_eq!(mask.get_pixel(80 - bounds[0], 60 - bounds[1])[0], 0);
    for (x, _, pixel) in mask.enumerate_pixels_mut() {
        if bounds[0] + x >= 100 {
            pixel[0] = 0;
        }
    }
    let mut bytes = std::io::Cursor::new(Vec::new());
    image::DynamicImage::ImageLuma8(mask)
        .write_to(&mut bytes, image::ImageFormat::Png)
        .unwrap();
    let bytes = bytes.into_inner();
    let relative = format!("masks/partial-{}.png", revayat_ir::ir::sha256_bytes(&bytes));
    fs::write(root.join(&relative), bytes).unwrap();
    region["mask"] = json!(relative);
    fs::write(&path, partial.to_string()).unwrap();
    let before = fs::read(&path).unwrap();

    let listener = synthetic_provider();
    let start = || {
        Running::spawn(
            provider_command(&fixture, listener.local_addr().unwrap())
                .env("REVAYAT_IMAGE_MODEL", "gpt-image-synthetic")
                .args(["clean", "--doc", "work/comic.json", "--provider", "openai"]),
        )
    };
    let run = start();
    let (stream, _) = await_request_at(&listener, WAIT, "POST /v1/images/edits HTTP/1.1").unwrap();
    reply(stream, &json!({"data":[{"b64_json":BLANK_REPAIR}]}).to_string());
    let failed = run.finish();
    assert!(!failed.status.success());
    assert!(String::from_utf8_lossy(&failed.stderr).contains("model repair did not clear source ink"));
    assert_eq!(fs::read(&path).unwrap(), before);

    fs::write(&path, complete).unwrap();
    let run = start();
    let (stream, _) = await_request_at(&listener, WAIT, "POST /v1/images/edits HTTP/1.1").unwrap();
    reply(stream, &json!({"data":[{"b64_json":BLANK_REPAIR}]}).to_string());
    super::success(&run.finish());
    let updated: Value = serde_json::from_slice(&fs::read(&path).unwrap()).unwrap();
    let page = &updated["pages"][0];
    let cleaned = image::open(root.join(page["clean"].as_str().unwrap()))
        .unwrap()
        .into_rgb8();
    let mask = image::open(root.join(page["clean_mask"].as_str().unwrap()))
        .unwrap()
        .into_luma8();
    assert_eq!(cleaned.get_pixel(45, 58), &image::Rgb([245; 3]));
    assert_eq!(cleaned.get_pixel(115, 58), &image::Rgb([245; 3]));
    for y in 50..75 {
        for x in 70..90 {
            assert_eq!(mask.get_pixel(x, y)[0], 0);
            assert_eq!(cleaned.get_pixel(x, y), source.get_pixel(x, y));
        }
    }
    for (x, y, pixel) in source.enumerate_pixels() {
        if mask.get_pixel(x, y)[0] == 0 {
            assert_eq!(cleaned.get_pixel(x, y), pixel);
        }
    }
    assert!(await_request_at(&listener, Duration::ZERO, "POST /v1/images/edits HTTP/1.1").is_err());
}

#[test]
fn provider_errors_contract_is_atomic_for_hosted_ocr() {
    let fixture = Fixture::staged();
    let before = ocr_fixture(&fixture.cwd, true);
    let path = fixture.cwd.join("comic.json");
    let listener = synthetic_provider();
    let address = listener.local_addr().unwrap();
    let start = || {
        Running::spawn(provider_command(&fixture, address).args([
            "ocr",
            "--doc",
            "comic.json",
            "--model",
            "synthetic",
        ]))
    };
    for bad_reply in [
        r#"{"error":{"message":"private reply marker"}}"#,
        "invalid JSON",
    ] {
        let running = start();
        reply(await_request(&listener, WAIT).unwrap(), &answer("first"));
        reply(await_request(&listener, WAIT).unwrap(), bad_reply);
        let failed = running.finish();
        assert!(!failed.status.success());
        let stderr = String::from_utf8(failed.stderr).unwrap();
        assert!(stderr.contains("provider returned invalid"));
        assert!(!stderr.contains("private reply marker"));
        assert_eq!(fs::read(&path).unwrap(), before);
        assert!(!fixture.cwd.join(".revayat-lock").exists());
    }
    let running = start();
    reply(await_request(&listener, WAIT).unwrap(), &answer("first"));
    reply(await_request(&listener, WAIT).unwrap(), &answer("second"));
    let output = running.finish();
    super::success(&output);
    assert_eq!(super::json_stdout(&output)["transcribed"], 2);
    let saved: Value = serde_json::from_slice(&fs::read(path).unwrap()).unwrap();
    let regions = &saved["pages"][0]["regions"];
    assert_eq!(regions[0]["source_text"], "first");
    assert_eq!(regions[1]["source_text"], "second");
    assert_eq!(regions[2]["locked"], true);
    assert!(regions[2]["hosted_ocr"].is_null());
    assert_eq!(regions[3]["source_text"], "recorded");
    assert_eq!(
        saved["stages"]["ocr"]["pages"]["p0001"]
            .as_str()
            .map(str::len),
        Some(64),
    );
}

fn call_ocr(address: SocketAddr, document: &str) -> (String, Value) {
    let body = json!({"args":["--doc",document,"--model","synthetic"]}).to_string();
    let mut stream = TcpStream::connect_timeout(&address, WAIT).unwrap();
    stream.set_read_timeout(Some(WAIT)).unwrap();
    stream.set_write_timeout(Some(WAIT)).unwrap();
    write!(stream, "POST /tools/ocr HTTP/1.1\r\nHost: {address}\r\nConnection: close\r\nContent-Type: application/json\r\nX-Revayat-Token: test-only\r\nContent-Length: {}\r\n\r\n{body}", body.len()).unwrap();
    let mut response = String::new();
    stream.read_to_string(&mut response).unwrap();
    let (headers, body) = response.split_once("\r\n\r\n").unwrap();
    (
        headers.lines().next().unwrap().into(),
        serde_json::from_str(body).unwrap(),
    )
}

#[test]
fn server_contention_contract() {
    let fixture = Fixture::staged();
    let a = ocr_fixture(&fixture.cwd, false);
    let b = ocr_fixture(&fixture.cwd.join("other"), false);
    let listener = synthetic_provider();
    assert_eq!(
        await_request(&listener, Duration::ZERO).unwrap_err().kind(),
        std::io::ErrorKind::TimedOut
    );
    let mut server = Running::spawn(
        provider_command(&fixture, listener.local_addr().unwrap())
            .env("REVAYAT_HTTP_TOKEN", "test-only")
            .args(["serve", "--http", "127.0.0.1:0"]),
    );
    let stderr = server.0.as_mut().unwrap().stderr.take().unwrap();
    let (ready, address) = mpsc::channel();
    let announce = std::thread::spawn(move || {
        for line in BufReader::new(stderr).lines().map_while(Result::ok) {
            if let Some((_, tail)) = line.split_once("HTTP listening on ")
                && let Some((address, _)) = tail.split_once(';')
            {
                let _ = ready.send(address.parse::<SocketAddr>().unwrap());
            }
        }
    });
    let address = address
        .recv_timeout(WAIT)
        .expect("HTTP listener did not announce its address");
    let a_path = fixture.cwd.join("comic.json");
    let b_path = fixture.cwd.join("other/comic.json");
    std::thread::scope(|scope| {
        let first = scope.spawn(|| call_ocr(address, "comic.json"));
        let hold = await_request(&listener, WAIT).unwrap();
        assert!(fixture.cwd.join(".revayat-lock").exists());
        let (status, same) = call_ocr(address, "comic.json");
        assert!(status.contains(" 400 "));
        assert!(
            same["error"]
                .as_str()
                .unwrap()
                .contains("another run is writing")
        );
        let second = scope.spawn(|| call_ocr(address, "other/comic.json"));
        reply(
            await_request(&listener, WAIT).unwrap(),
            &answer("second chapter"),
        );
        let (status, result) = second.join().unwrap();
        assert!(status.contains(" 200 "));
        assert_eq!(result["report"]["transcribed"], 1);
        assert_eq!(fs::read(&a_path).unwrap(), a);
        assert_ne!(fs::read(&b_path).unwrap(), b);
        reply(hold, &answer("first chapter"));
        let (status, result) = first.join().unwrap();
        assert!(status.contains(" 200 "));
        assert_eq!(result["report"]["transcribed"], 1);
    });
    drop(server);
    announce.join().unwrap();
    for (path, source) in [(a_path, "first chapter"), (b_path, "second chapter")] {
        let record: Value = serde_json::from_slice(&fs::read(&path).unwrap()).unwrap();
        assert_eq!(record["pages"][0]["regions"][0]["source_text"], source);
        assert!(!path.parent().unwrap().join(".revayat-lock").exists());
    }
}

#[test]
fn hosted_drafts_follow_context_and_preserve_manual_edits() {
    let fixture = Fixture::staged();
    let path = fixture.cwd.as_path().join("comic.json");
    let mut doc = json!({"version":1,"pages":[{"id":"p0001","width":64,"height":64,
        "regions":[{"id":"r1","kind":"speech","source_text":"Hello","bbox":[2,2,50,40]}]}]});
    fs::write(&path, doc.to_string()).unwrap();
    let listener = synthetic_provider();
    let address = listener.local_addr().unwrap();
    let run = |model: &str| {
        let output = Running::spawn(provider_command(&fixture, address).args([
            "translate",
            "--doc",
            "comic.json",
            "--page",
            "p0001",
            "--model",
            model,
        ]))
        .finish();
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
            reply(await_request(&server, WAIT).unwrap(), &answer("سلام"));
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
    let output = Running::spawn(provider_command(&fixture, address).args([
        "ocr",
        "--verify",
        "--doc",
        "comic.json",
        "--model",
        "reader",
    ]))
    .finish();
    super::success(&output);
    reply.join().unwrap();
    let result = super::json_stdout(&output);
    assert_eq!(result["comparisons"][0]["agrees"], false);
    assert_eq!(fs::read_to_string(path).unwrap(), before);
}
