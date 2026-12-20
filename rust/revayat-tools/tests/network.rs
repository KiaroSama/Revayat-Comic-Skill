#![forbid(unsafe_code)]

use std::io::{self, Write};
use std::net::SocketAddr;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, mpsc};
use std::time::Duration;

use axum::Router;
use axum::http::{HeaderMap, StatusCode, header};
use axum::routing::post;
use revayat_tools::providers::{ProviderClient, ProviderError};
use revayat_tools::server::{self, StageDescriptor, StageDispatcher, StageError};
use serde_json::{Value, json};
use tokio::net::TcpListener;

const WAIT: Duration = Duration::from_secs(5);

type TestResult = Result<(), Box<dyn std::error::Error>>;

struct ConcurrentEcho {
    descriptors: Vec<StageDescriptor>,
    peer: Arc<tokio::sync::Barrier>,
    runtime: tokio::runtime::Handle,
}

impl StageDispatcher for ConcurrentEcho {
    fn descriptors(&self) -> &[StageDescriptor] {
        &self.descriptors
    }

    fn dispatch(&self, _: &str, args: &[String], out: &mut dyn Write) -> Result<i32, StageError> {
        write!(out, "{{\"arg\":")?;
        self.runtime
            .block_on(async { tokio::time::timeout(WAIT, self.peer.wait()).await })
            .map_err(|_| StageError::new("test", "requests never overlapped"))?;
        serde_json::to_writer(&mut *out, &args.first()).map_err(io::Error::other)?;
        write!(out, "}}")?;
        Ok(0)
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn rest_requires_token_and_concurrent_http_requests_have_private_output() -> TestResult {
    let stage = Arc::new(ConcurrentEcho {
        descriptors: vec![StageDescriptor::new("echo", "Echo one parameter")],
        peer: Arc::new(tokio::sync::Barrier::new(2)),
        runtime: tokio::runtime::Handle::current(),
    });
    let nonlocal = SocketAddr::from(([0, 0, 0, 0], 0));
    assert!(
        server::run_http_server(stage.clone(), nonlocal, Some("test"), |_, _| {})
            .await
            .is_err()
    );
    let (tx, rx) = tokio::sync::oneshot::channel();
    let listener = tokio::spawn(server::run_http_server(
        stage,
        SocketAddr::from(([127, 0, 0, 1], 0)),
        Some("test-token"),
        |addr, _| {
            let _ = tx.send(addr);
        },
    ));
    let addr = tokio::time::timeout(WAIT, rx).await??;
    let result = tokio::task::spawn_blocking(move || -> TestResultBlocking {
        let agent: ureq::Agent = ureq::config::Config::builder()
            .proxy(None)
            .timeout_global(Some(WAIT))
            .build()
            .into();
        let url = format!("http://{addr}/tools");
        let denied = agent.get(&url).call();
        assert!(matches!(denied, Err(ureq::Error::StatusCode(401))));
        let listed: Value = agent
            .get(&url)
            .header("X-Revayat-Token", "test-token")
            .call()?
            .body_mut()
            .read_json()?;
        assert_eq!(listed["tools"][0]["name"], "revayat_echo");
        let tasks: Vec<_> = ["اول", "دوم"]
            .into_iter()
            .map(|arg| {
                let url = format!("{url}/revayat_echo");
                let agent = agent.clone();
                std::thread::spawn(move || -> TestResultBlocking {
                    let reply: Value = agent
                        .post(&url)
                        .header("X-Revayat-Token", "test-token")
                        .send_json(json!({"args":[arg]}))?
                        .body_mut()
                        .read_json()?;
                    assert_eq!(reply["report"]["arg"], arg);
                    Ok(())
                })
            })
            .collect();
        for job in tasks {
            job.join().map_err(|_| "HTTP test worker panicked")??;
        }
        Ok(())
    })
    .await;
    listener.abort();
    let _ = listener.await;
    result?.map_err(|error| -> Box<dyn std::error::Error> { error })
}

type TestResultBlocking = Result<(), Box<dyn std::error::Error + Send + Sync>>;

struct Listener(tokio::task::JoinHandle<io::Result<()>>);
type CapturedMultipart = (HeaderMap, axum::body::Bytes);

impl Drop for Listener {
    fn drop(&mut self) {
        self.0.abort();
    }
}

fn png(image: image::DynamicImage) -> image::ImageResult<Vec<u8>> {
    let mut out = io::Cursor::new(Vec::new());
    image.write_to(&mut out, image::ImageFormat::Png)?;
    Ok(out.into_inner())
}

fn multipart_part<'a>(wire: &'a [u8], boundary: &str, name: &str) -> Option<(&'a str, &'a [u8])> {
    let boundary = format!("\r\n--{boundary}");
    let field = format!("; name=\"{name}\"");
    let mut start = 0;
    loop {
        let end = start
            + wire[start..]
                .windows(boundary.len())
                .position(|window| window == boundary.as_bytes())?;
        let part = &wire[start..end];
        let head = part.windows(4).position(|window| window == b"\r\n\r\n")?;
        let headers = std::str::from_utf8(&part[..head]).ok()?;
        if headers.contains(&field) {
            return Some((headers, &part[head + 4..]));
        }
        start = end + boundary.len();
    }
}

async fn multipart_fixture()
-> Result<(SocketAddr, Listener, mpsc::Receiver<CapturedMultipart>), Box<dyn std::error::Error>> {
    let (send, received) = mpsc::channel();
    let router = Router::new().route(
        "/v1/images/edits",
        post(move |headers: HeaderMap, body: axum::body::Bytes| {
            let _ = send.send((headers, body));
            async { axum::Json(json!({"data":[{"b64_json":"b2s="}]})) }
        }),
    );
    let socket = TcpListener::bind(("127.0.0.1", 0)).await?;
    let address = socket.local_addr()?;
    let listener = Listener(tokio::spawn(async { axum::serve(socket, router).await }));
    Ok((address, listener, received))
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn provider_wire_contract() -> TestResult {
    let (address, _listener, received) = multipart_fixture().await?;
    tokio::task::spawn_blocking(move || -> TestResultBlocking {
        let page = image::RgbImage::from_fn(3, 2, |x, y| image::Rgb([x as u8 * 70, y as u8 * 80, 200]));
        let mask = image::GrayImage::from_fn(3, 2, |x, _| image::Luma([[0, 127, 255][x as usize]]));
        let original = png(image::DynamicImage::ImageRgb8(page.clone()))?;
        let alpha = png(image::DynamicImage::ImageLuma8(mask))?;
        let client = ProviderClient::new(&format!("http://{address}/v1"), None, WAIT)?;
        assert_eq!(client.repair("mock", &original, &alpha, "pattern")?, Some(b"ok".to_vec()));
        let (headers, wire) = received.recv_timeout(WAIT)?;
        let boundary = headers[header::CONTENT_TYPE].to_str()?.split_once("boundary=").ok_or("missing boundary")?.1;
        assert_eq!(multipart_part(&wire, boundary, "model").ok_or("missing model")?.1, b"mock");
        assert_eq!(multipart_part(&wire, boundary, "prompt").ok_or("missing prompt")?.1, b"pattern");
        assert_eq!(multipart_part(&wire, boundary, "response_format").ok_or("missing format")?.1, b"b64_json");
        let (heading, image) = multipart_part(&wire, boundary, "image").ok_or("missing image")?;
        assert!(heading.contains("filename=\"page.png\"") && heading.to_ascii_lowercase().contains("content-type: image/png"));
        assert_eq!(image, original);
        let (heading, mask) = multipart_part(&wire, boundary, "mask").ok_or("missing mask")?;
        assert!(heading.contains("filename=\"mask.png\"") && heading.to_ascii_lowercase().contains("content-type: image/png"));
        let mask = image::load_from_memory(mask)?.into_rgba8();
        assert_eq!(mask.dimensions(), page.dimensions());
        for (x, y, pixel) in mask.enumerate_pixels() {
            let [r, g, b] = page.get_pixel(x, y).0;
            assert_eq!(pixel.0, [r, g, b, [255, 128, 0][x as usize]]);
        }
        let wrong = png(image::DynamicImage::ImageLuma8(image::GrayImage::new(1, 1)))?;
        assert!(matches!(client.repair("mock", &original, &wrong, "pattern"), Err(ProviderError::MaskDimensions)));
        assert!(received.try_recv().is_err());

        // Announce an oversized JSON body without transmitting a large fixture.
        use std::io::{BufRead, BufReader, Read};
        let raw = std::net::TcpListener::bind("127.0.0.1:0")?;
        raw.set_nonblocking(true)?;
        let client = ProviderClient::new(&format!("http://{}/v1", raw.local_addr()?), None, WAIT)?;
        std::thread::scope(|scope| -> TestResultBlocking {
            let request = scope.spawn(|| client.chat("mock", &json!([])));
            let deadline = std::time::Instant::now() + WAIT;
            let mut stream = loop {
                match raw.accept() {
                    Ok((stream, _)) => break stream,
                    Err(e) if e.kind() == io::ErrorKind::WouldBlock && std::time::Instant::now() < deadline => std::thread::yield_now(),
                    Err(e) => return Err(e.into()),
                }
            };
                stream.set_nonblocking(false)?;
                stream.set_read_timeout(Some(WAIT))?;
            stream.set_write_timeout(Some(WAIT))?;
            let mut reader = BufReader::new(&stream);
            let mut len = 0;
            for line in reader.by_ref().lines().take(16) {
                let line = line?.to_ascii_lowercase();
                if line.is_empty() { break; }
                if let Some(number) = line.strip_prefix("content-length: ") { len = number.parse::<usize>()?; }
            }
            assert!(len < 4096);
            reader.read_exact(&mut vec![0; len])?;
            write!(stream, "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n", 64 * 1024 * 1024 + 1)?;
            assert!(matches!(request.join().map_err(|_| "provider request panicked")?, Err(ProviderError::InvalidResponse)));
            Ok(())
        })
    }).await?.map_err(|error| -> Box<dyn std::error::Error> { error })
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn repair_buffers_contract() -> TestResult {
    let (address, _listener, received) = multipart_fixture().await?;
    tokio::task::spawn_blocking(move || -> TestResultBlocking {
        let page =
            image::RgbImage::from_fn(4, 3, |x, y| image::Rgb([x as u8 * 70, y as u8 * 80, 200]));
        let source = png(image::DynamicImage::ImageRgb8(page.clone()))?;
        let client = ProviderClient::new(&format!("http://{address}/v1"), None, WAIT)?;
        for value in [0, 127, 255] {
            let mask = image::GrayImage::from_pixel(4, 3, image::Luma([value]));
            let old_mask = png(image::DynamicImage::ImageLuma8(mask.clone()))?;
            let expected = revayat_tools::providers::edit_mask(&source, &old_mask)?;
            client.repair_pixels("gpt-image-synthetic", &source, &page, &mask, "paint")?;
            let (headers, wire) = received.recv_timeout(WAIT)?;
            let boundary = headers[header::CONTENT_TYPE]
                .to_str()?
                .split_once("boundary=")
                .ok_or("missing boundary")?
                .1;
            let mask_png = multipart_part(&wire, boundary, "mask")
                .ok_or("missing mask")?
                .1;
            assert_eq!(
                image::load_from_memory(mask_png)?.into_rgba8(),
                image::load_from_memory(&expected)?.into_rgba8()
            );
            assert!(multipart_part(&wire, boundary, "response_format").is_none());
        }
        let wrong = image::GrayImage::new(2, 2);
        assert!(matches!(
            client.repair_pixels("mock", &source, &page, &wrong, "paint"),
            Err(ProviderError::MaskDimensions)
        ));
        assert!(received.try_recv().is_err());
        Ok(())
    })
    .await?
    .map_err(|error| -> Box<dyn std::error::Error> { error })
}

async fn start_rest(
    dispatcher: Arc<dyn StageDispatcher>,
) -> Result<(SocketAddr, Listener), Box<dyn std::error::Error>> {
    let (tx, rx) = tokio::sync::oneshot::channel();
    let listener = Listener(tokio::spawn(server::run_http_server(
        dispatcher,
        SocketAddr::from(([127, 0, 0, 1], 0)),
        Some("test-token"),
        move |addr, _| {
            let _ = tx.send(addr);
        },
    )));
    Ok((tokio::time::timeout(WAIT, rx).await??, listener))
}

fn agent() -> ureq::Agent {
    ureq::config::Config::builder()
        .proxy(None)
        .timeout_global(Some(WAIT))
        .http_status_as_error(false)
        .build()
        .into()
}

fn call(
    addr: SocketAddr,
    stage: &str,
    token: Option<&str>,
    body: Value,
) -> Result<(u16, Value), ureq::Error> {
    let mut request = agent().post(format!("http://{addr}/tools/{stage}"));
    if let Some(token) = token {
        request = request.header("X-Revayat-Token", token);
    }
    let mut reply = request.send_json(body)?;
    Ok((reply.status().as_u16(), reply.body_mut().read_json()?))
}

struct Echo {
    tools: Vec<StageDescriptor>,
    calls: AtomicUsize,
}

impl StageDispatcher for Echo {
    fn descriptors(&self) -> &[StageDescriptor] {
        &self.tools
    }

    fn dispatch(&self, _: &str, args: &[String], out: &mut dyn Write) -> Result<i32, StageError> {
        self.calls.fetch_add(1, Ordering::Relaxed);
        serde_json::to_writer(out, args).map_err(io::Error::other)?;
        Ok(0)
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn http_args_contract() -> TestResult {
    let dispatcher = Arc::new(Echo {
        tools: vec![StageDescriptor::new("echo", "Echo the arguments")],
        calls: AtomicUsize::new(0),
    });
    let (addr, _listener) = start_rest(dispatcher.clone()).await?;
    tokio::task::spawn_blocking(move || -> TestResultBlocking {
        for (body, expected) in [
            (json!({}), Some(json!([]))),
            (json!({"args":[]}), Some(json!([]))),
            (json!({"args":["one",2]}), Some(json!(["one", "2"]))),
            (json!({"args":null}), None),
            (json!({"args":"one"}), None),
            (json!({"args":["one",false]}), None),
            (json!({"args":[1,{}]}), None),
        ] {
            let before = dispatcher.calls.load(Ordering::Relaxed);
            let (status, reply) = call(addr, "revayat_echo", Some("test-token"), body.clone())?;
            let rpc = server::handle_rpc(
                dispatcher.as_ref(),
                json!({
                    "jsonrpc":"2.0","id":1,"method":"tools/call",
                    "params":{"name":"revayat_echo","arguments":body}
                }),
            )
            .ok_or("missing MCP reply")?;
            if let Some(expected) = expected {
                assert_eq!(status, 200);
                assert_eq!(reply["report"], expected);
                assert_eq!(rpc["result"]["isError"], false);
                assert_eq!(dispatcher.calls.load(Ordering::Relaxed), before + 2);
            } else {
                assert_eq!(status, 400);
                assert_eq!(reply["kind"], "invalid-arguments");
                assert_eq!(rpc["error"]["code"], -32602);
                assert_eq!(dispatcher.calls.load(Ordering::Relaxed), before);
            }
        }
        let (status, _) = call(addr, "echo", None, json!({"args":null}))?;
        assert_eq!(status, 401);
        Ok(())
    })
    .await?
    .map_err(|error| -> Box<dyn std::error::Error> { error })
}

struct Controlled {
    tools: Vec<StageDescriptor>,
    entered: mpsc::Sender<(String, mpsc::Sender<()>)>,
    timed_out: Mutex<Vec<String>>,
}

impl StageDispatcher for Controlled {
    fn descriptors(&self) -> &[StageDescriptor] {
        &self.tools
    }

    fn dispatch(&self, _: &str, args: &[String], out: &mut dyn Write) -> Result<i32, StageError> {
        let arg = args.first().map_or("", String::as_str);
        if arg.starts_with("hold") {
            let (finish, finished) = mpsc::channel();
            self.entered
                .send((arg.to_owned(), finish))
                .map_err(io::Error::other)?;
            if finished.recv_timeout(WAIT).is_err() {
                self.timed_out.lock().unwrap().push(arg.to_owned());
                return Err(StageError::new("test", "worker was never released"));
            }
        }
        assert_ne!(arg, "panic", "injected dispatcher panic");
        serde_json::to_writer(out, &arg).map_err(io::Error::other)?;
        Ok(0)
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn http_budget_contract() -> TestResult {
    use std::net::TcpStream;

    let (entered, arrivals) = mpsc::channel();
    let dispatcher = Arc::new(Controlled {
        tools: vec![
            StageDescriptor::new("clean", "Synthetic page work"),
            StageDescriptor::new("echo", "Cheap task"),
        ],
        entered,
        timed_out: Mutex::new(Vec::new()),
    });
    let (addr, _listener) = start_rest(dispatcher.clone()).await?;
    tokio::task::spawn_blocking(move || -> TestResultBlocking {
        let request = |arg| call(addr, "clean", Some("test-token"), json!({"args":[arg]}));
        let body = r#"{"args":["hold-disconnect"]}"#;
        let mut disconnected = TcpStream::connect_timeout(&addr, WAIT)?;
        disconnected.set_write_timeout(Some(WAIT))?;
        write!(disconnected, "POST /tools/clean HTTP/1.1\r\nHost: {addr}\r\nX-Revayat-Token: test-token\r\nContent-Type: application/json\r\nContent-Length: {}\r\n\r\n{body}", body.len())?;
        let (tag, release_disconnected) = arrivals.recv_timeout(WAIT)?;
        assert_eq!(tag, "hold-disconnect");
        drop(disconnected);
        std::thread::scope(|scope| -> TestResultBlocking {
            let job = scope.spawn(|| request("hold-normal"));
            let (tag, release_normal) = arrivals.recv_timeout(WAIT)?;
            assert_eq!(tag, "hold-normal");
            let (status, reply) = request("busy")?;
            assert_eq!(status, 503);
            assert_eq!(reply["kind"], "busy");
            assert_eq!(reply["retryable"], true);
            assert_eq!(call(addr, "clean", Some("test-token"), json!({"args":null}))?.0, 400);
            assert_eq!(call(addr, "echo", Some("test-token"), json!({"args":["cheap"]}))?.0, 200);
            let tools = agent().get(format!("http://{addr}/tools"))
                .header("X-Revayat-Token", "test-token").call()?;
            assert_eq!(tools.status(), 200);
            release_normal.send(())?;
            let (status, output) = job.join().map_err(|_| "normal request panicked")??;
            assert_eq!(status, 200);
            assert_eq!(output["report"], "hold-normal");
            assert_eq!(request("panic")?.0, 500);
            assert_eq!(request("after-panic")?.0, 200);
            Ok(())
        })?;
        release_disconnected.send(())?;
        // When the disconnected worker finishes, two fresh jobs can enter again.
        std::thread::scope(|scope| -> TestResultBlocking {
            let job = scope.spawn(|| request("hold-recovered"));
            let (tag, release) = arrivals.recv_timeout(WAIT)?;
            assert_eq!(tag, "hold-recovered");
            let deadline = std::time::Instant::now() + WAIT;
            loop {
                let (status, _) = request("after-disconnect")?;
                if status == 200 { break; }
                assert_eq!(status, 503);
                assert!(std::time::Instant::now() < deadline, "disconnected worker retained its permit");
                std::thread::yield_now();
            }
            release.send(())?;
            assert_eq!(job.join().map_err(|_| "recovered request panicked")??.0, 200);
            Ok(())
        })?;
        assert!(dispatcher.timed_out.lock().unwrap().is_empty());
        Ok(())
    }).await?.map_err(|error| -> Box<dyn std::error::Error> { error })
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn provider_sends_utf8_to_localhost_and_does_not_follow_redirects() -> TestResult {
    let (data_tx, data_rx) = mpsc::channel();
    let (redirect_tx, redirect_rx) = mpsc::channel();
    let router = Router::new()
        .route("/v1/chat/completions", post(move |headers: HeaderMap, axum::Json(payload): axum::Json<Value>| {
            let data_tx = data_tx.clone();
            async move {
                let bearer = headers.get(header::AUTHORIZATION).and_then(|h| h.to_str().ok()).map(str::to_owned);
                let _ = data_tx.send((bearer, payload));
                axum::Json(json!({"choices":[{"finish_reason":"stop","message":{"content":"سلام دنیا"}}]}))
            }
        }))
        // Read the complete POST before responding. Dropping a partially read
        // request can close the connection while the client is still writing.
        .route("/v1/redirect", post(move |axum::Json(payload): axum::Json<Value>| {
            let _ = redirect_tx.send(payload);
            async { (StatusCode::TEMPORARY_REDIRECT, [(header::LOCATION, "/v1/chat/completions")]) }
        }));
    let socket = TcpListener::bind(("127.0.0.1", 0)).await?;
    let port = socket.local_addr()?.port();
    let listener = tokio::spawn(async { axum::serve(socket, router).await });
    let result = tokio::task::spawn_blocking(move || -> TestResultBlocking {
        let client = ProviderClient::new(
            &format!("http://localhost:{port}/v1"),
            Some("test-key"),
            WAIT,
        )?;
        let result = client.translate("synthetic-model", "今日は", &serde_json::Map::new())?;
        assert_eq!(result.as_deref(), Some("سلام دنیا"));
        let (bearer, payload) = data_rx.recv_timeout(WAIT)?;
        assert_eq!(bearer.as_deref(), Some("Bearer test-key"));
        let content = payload["messages"][1]["content"]
            .as_str()
            .ok_or("missing user data")?;
        assert_eq!(serde_json::from_str::<Value>(content)?["source"], "今日は");
        for sent in [json!({}), json!({"source": "سلام".repeat(8192)})] {
            let result = client.post_json("redirect", &sent);
            assert!(
                matches!(&result, Err(ProviderError::Redirect)),
                "expected redirect refusal, got {result:?}"
            );
            assert_eq!(redirect_rx.recv_timeout(WAIT)?, sent);
            assert!(matches!(data_rx.try_recv(), Err(mpsc::TryRecvError::Empty)));
        }
        Ok(())
    })
    .await;
    listener.abort();
    let _ = listener.await;
    result?.map_err(|error| -> Box<dyn std::error::Error> { error })
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn https_provider_starts_tls_and_reports_a_rejected_handshake() -> TestResult {
    use std::io::Read;

    let listener = TcpListener::bind("127.0.0.1:0").await?;
    let endpoint = format!("https://{}/v1", listener.local_addr()?);
    let request = tokio::task::spawn_blocking(move || {
        ProviderClient::new(&endpoint, None, WAIT)?.chat("local", &json!([]))
    });
    let (socket, _) = tokio::time::timeout(WAIT, listener.accept()).await??;
    let mut socket = socket.into_std()?;
    socket.set_nonblocking(false)?;
    socket.set_read_timeout(Some(WAIT))?;
    socket.set_write_timeout(Some(WAIT))?;
    let mut header = [0; 5];
    socket.read_exact(&mut header)?;
    assert_eq!(header[0], 22, "expected a TLS handshake record");
    let record_length = u16::from_be_bytes([header[3], header[4]]);
    let mut handshake = vec![0; usize::from(record_length)];
    socket.read_exact(&mut handshake)?;
    // Reject the ClientHello before the client can send an HTTP request.
    socket.write_all(&[21, 3, 3, 0, 2, 2, 40])?;
    let result = tokio::time::timeout(WAIT, request).await??;
    assert!(matches!(result, Err(ProviderError::Transport)));
    Ok(())
}
