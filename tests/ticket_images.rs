//! Images on tickets. Decisions: docs/decisions/2026-12-23-ticket-images.md.

mod common;

use std::{
    collections::HashMap,
    sync::{Arc, Mutex},
};

use axum::{
    Router,
    body::Bytes,
    extract::State,
    http::{HeaderMap, Method, StatusCode, Uri},
    response::{IntoResponse, Response as AxumResponse},
};
use common::{BASE_URL, TestApp, json_of};
use monita::platform::{db::query_i64, now};
use reqwest::{Response, header};
use serde_json::{Value, json};

const SHOT: &[u8] = include_bytes!("fixtures/shot.png");
const PHOTO: &[u8] = include_bytes!("fixtures/photo.jpg");
const ANIMATED: &[u8] = include_bytes!("fixtures/animated.webp");
const WEBP: &[u8] = include_bytes!("fixtures/lossy.webp");

const TEAM: &str = "/api/ui/projects/payments/tickets";
const PUBLIC: &str = "/api/ui/public/payments/report";
const API: &str = "/api/v1/tickets";
const STORAGE: &str = "/api/ui/admin/image-storage";

/// A form as a browser sends it: the fields, then a file part for each image.
async fn send(
    app: &TestApp,
    path: &str,
    fields: &[(&str, &str)],
    images: &[&[u8]],
    cookie: Option<&str>,
) -> Response {
    let mut body = Vec::new();
    for (name, value) in fields {
        body.extend(
            format!("--XX\r\nContent-Disposition: form-data; name=\"{name}\"\r\n\r\n{value}\r\n")
                .into_bytes(),
        );
    }
    for image in images {
        body.extend(b"--XX\r\nContent-Disposition: form-data; name=\"images\"; filename=\"a.png\"\r\nContent-Type: image/png\r\n\r\n");
        body.extend(*image);
        body.extend(b"\r\n");
    }
    body.extend(b"--XX--\r\n");
    let mut req = app
        .http
        .post(app.url(path))
        .header(header::ORIGIN, BASE_URL)
        .header(header::CONTENT_TYPE, "multipart/form-data; boundary=XX")
        .body(body);
    if let Some(c) = cookie {
        req = req.header(header::COOKIE, c);
    }
    req.send().await.unwrap()
}

fn team_fields() -> [(&'static str, &'static str); 3] {
    [
        ("title", "Export stays grey"),
        ("description", "Seen on the March report"),
        ("stage", "backlog"),
    ]
}

fn report_fields(ref_id: &str) -> [(&str, &str); 3] {
    [
        ("ref_id", ref_id),
        ("title", "Checkout does nothing"),
        ("description", "Card 4111 failed"),
    ]
}

/// A tech lead with the project `payments`, and a ref ID of it.
async fn setup(app: &TestApp) -> (String, String) {
    let tl = app.tl("rina@x.co").await;
    app.project(&tl, "Payments", "payments").await;
    let (ref_id, _) = monita::tickets::issue_ref_id(&app.state.db, 1, false)
        .await
        .unwrap();
    (tl, ref_id)
}

async fn supervisor(app: &TestApp) -> String {
    let cookie = app.tl("sari@x.co").await;
    app.state
        .db
        .write(async |c| {
            c.execute(
                "UPDATE users SET role = 'supervisor' WHERE email = 'sari@x.co'",
                (),
            )
            .await?;
            Ok(())
        })
        .await
        .unwrap();
    cookie
}

async fn images_of(app: &TestApp, number: i64, cookie: &str) -> Vec<Value> {
    let res = app.api_get(&format!("{TEAM}/{number}"), Some(cookie)).await;
    json_of(res).await["data"]["images"]
        .as_array()
        .unwrap()
        .clone()
}

async fn count(app: &TestApp, table: &str) -> i64 {
    let c = app.state.db.read().await.unwrap();
    query_i64(&c, &format!("SELECT count(*) FROM {table}"), ())
        .await
        .unwrap()
        .unwrap()
}

fn files(app: &TestApp) -> usize {
    let folder = app.state.config.db_path.with_file_name("ticket-images");
    std::fs::read_dir(folder).map_or(0, Iterator::count)
}

#[tokio::test]
async fn everyone_who_can_file_a_ticket_can_attach_images_and_only_the_team_sees_them() {
    let app = TestApp::spawn("test").await;
    let (tl, ref_id) = setup(&app).await;
    let filed = send(&app, TEAM, &team_fields(), &[SHOT, PHOTO], Some(&tl)).await;
    assert_eq!(filed.status(), 201);
    let form = send(&app, PUBLIC, &report_fields(&ref_id), &[WEBP], None).await;
    assert_eq!(form.status(), 201);
    let api = send(&app, API, &report_fields(&ref_id), &[SHOT; 4], None).await;
    assert_eq!(api.status(), 201);
    assert_eq!(api.headers()["access-control-allow-origin"], "*");

    let images = images_of(&app, 1, &tl).await;
    let sizes: Vec<_> = images.iter().map(|i| (&i["width"], &i["height"])).collect();
    assert_eq!(
        sizes,
        [(&json!(120), &json!(80)), (&json!(40), &json!(20))],
        "in the order they were sent"
    );
    assert_eq!(images_of(&app, 2, &tl).await.len(), 1);
    assert_eq!(images_of(&app, 3, &tl).await.len(), 4);

    let path = format!("{TEAM}/1/images/{}", images[0]["id"]);
    let res = app.get(&path, Some(&tl)).await;
    assert_eq!(res.status(), 200);
    assert_eq!(res.headers()["content-type"], "image/png");
    assert_eq!(res.headers()["cache-control"], "no-store");
    assert_eq!(res.headers()["x-content-type-options"], "nosniff");
    assert_eq!(res.headers()["cross-origin-resource-policy"], "same-origin");
    let policy = res.headers()["content-security-policy"].to_str().unwrap();
    assert!(
        policy.starts_with("default-src 'none'") && policy.ends_with("sandbox"),
        "{policy}"
    );
    assert_eq!(
        res.headers()["content-disposition"],
        format!("inline; filename=\"ticket-1-{}.png\"", images[0]["id"])
    );
    let stored = res.bytes().await.unwrap();
    assert!(stored.starts_with(b"\x89PNG") && stored.len() < SHOT.len());

    let supervisor = supervisor(&app).await;
    assert_eq!(app.get(&path, Some(&supervisor)).await.status(), 200);
    let other = app.tl("budi@x.co").await;
    assert_eq!(app.get(&path, Some(&other)).await.status(), 404);
    assert_eq!(app.get(&path, None).await.status(), 401);
    let elsewhere = format!("{TEAM}/2/images/{}", images[0]["id"]);
    assert_eq!(
        app.get(&elsewhere, Some(&tl)).await.status(),
        404,
        "an image opens only under its own ticket"
    );

    // The team's lists say how many images a ticket has.
    let board = json_of(app.api_get(TEAM, Some(&tl)).await).await["data"]["tickets"].clone();
    let counts: HashMap<i64, i64> = board
        .as_array()
        .unwrap()
        .iter()
        .map(|t| {
            let n = |k: &str| t[k].as_i64().unwrap();
            (n("number"), n("image_count"))
        })
        .collect();
    assert_eq!(counts, HashMap::from([(1, 2), (2, 1), (3, 4)]));
    let across = json_of(app.api_get("/api/ui/tickets", Some(&tl)).await).await;
    assert_eq!(across["data"]["tickets"][0]["image_count"], 4);

    // SEC-14: the public board and the reporter's own list say nothing of images.
    app.api_send(
        reqwest::Method::PUT,
        &format!("{TEAM}/2/stage"),
        json!({ "stage": "backlog" }),
        Some(&tl),
    )
    .await;
    let board = app.get("/api/ui/public/payments/tickets", None).await;
    let mine = app
        .api_post(
            "/api/ui/public/payments/mine",
            json!({ "ref_id": ref_id }),
            None,
        )
        .await;
    for res in [board, mine] {
        assert_eq!(res.status(), 200);
        let text = res.text().await.unwrap();
        assert!(text.contains("Checkout does nothing") && !text.contains("image"));
    }
}

#[tokio::test]
async fn a_form_without_images_still_files_a_ticket_either_way() {
    let app = TestApp::spawn("test").await;
    let (tl, ref_id) = setup(&app).await;
    // A browser sends one empty part for a file field left blank.
    let blank = send(&app, PUBLIC, &report_fields(&ref_id), &[b""], None).await;
    assert_eq!(blank.status(), 201);
    let json = json!({ "title": "Export stays grey", "description": "x", "stage": "triage" });
    assert_eq!(app.api_post(TEAM, json, Some(&tl)).await.status(), 201);
    assert_eq!(images_of(&app, 1, &tl).await.len(), 0);
    assert_eq!(images_of(&app, 2, &tl).await.len(), 0);
}

/// The message on the form's Images field.
async fn refusal(res: Response) -> String {
    assert_eq!(res.status(), 422);
    json_of(res).await["error"]["fields"]["images"]
        .as_str()
        .unwrap()
        .to_string()
}

#[tokio::test]
async fn a_refused_image_names_its_reason_and_files_no_ticket() {
    let app = TestApp::spawn("test").await;
    let (tl, ref_id) = setup(&app).await;
    let mut large = SHOT.to_vec();
    large.resize(10 * 1024 * 1024 + 1, 0);
    // A picture with 8 MB after its end: what counts is what was sent.
    let mut half = PHOTO.to_vec();
    half.resize(8 * 1024 * 1024, 0);
    for (images, reason) in [
        (vec![&b"<svg/>"[..]], "Use PNG, JPEG or WebP images."),
        (vec![&large], "Each image must be 10 MB or less."),
        (vec![&half; 2], "15 MB or less together"),
        (vec![ANIMATED], "Animated images are not taken"),
        (vec![WEBP; 5], "A ticket takes up to 4 images."),
        (vec![&SHOT[..300]], "damaged"),
    ] {
        let res = send(&app, TEAM, &team_fields(), &images, Some(&tl)).await;
        let said = refusal(res).await;
        assert!(said.contains(reason), "{said}");
    }
    let api = send(&app, API, &report_fields(&ref_id), &[b"GIF89a"], None).await;
    assert_eq!(api.status(), 400);
    assert_eq!(json_of(api).await["error"]["code"], "invalid_request");
    assert_eq!(count(&app, "tickets").await, 0);
}

#[tokio::test]
async fn the_ref_id_and_the_fields_are_checked_before_an_image_is_kept() {
    let app = TestApp::spawn("test").await;
    let (_, ref_id) = setup(&app).await;
    // Larger than the socket buffers: the answer must still arrive.
    let large = vec![0; 9 * 1024 * 1024];
    let unknown = send(
        &app,
        PUBLIC,
        &report_fields("rf_nope"),
        &[&large[..]; 4],
        None,
    )
    .await;
    assert_eq!(unknown.status(), 422);
    assert!(json_of(unknown).await["error"]["fields"]["ref_id"].is_string());
    let no_title = [("ref_id", ref_id.as_str()), ("description", "x")];
    let untitled = send(&app, PUBLIC, &no_title, &[SHOT], None).await;
    assert_eq!(untitled.status(), 422);
    assert!(json_of(untitled).await["error"]["fields"]["title"].is_string());
    let signed_out = send(&app, TEAM, &team_fields(), &[SHOT], None).await;
    assert_eq!(signed_out.status(), 401);
    assert_eq!((count(&app, "ticket_images").await, files(&app)), (0, 0));
}

/// The fields after an `images` part were not there when the ref ID was checked, and blank parts
/// hold the sender's turn, so neither goes on for long.
#[tokio::test]
async fn nothing_follows_the_images_and_blank_ones_count_too() {
    let app = TestApp::spawn("test").await;
    let (_, ref_id) = setup(&app).await;
    let part = |name: &str, value: &str| {
        format!("--XX\r\nContent-Disposition: form-data; name=\"{name}\"\r\n\r\n{value}\r\n")
    };
    let fields: String = report_fields(&ref_id)
        .iter()
        .map(|(name, value)| part(name, value))
        .collect();
    let blank = part("images", "");
    for (rest, reason) in [
        (
            blank.clone() + &part("ref_id", "rf_other"),
            "after every other field",
        ),
        (blank.repeat(5), "up to 4 images"),
    ] {
        let res = app
            .http
            .post(app.url(API))
            .header(header::CONTENT_TYPE, "multipart/form-data; boundary=XX")
            .body(format!("{fields}{rest}--XX--\r\n"))
            .send()
            .await
            .unwrap();
        assert_eq!(res.status(), 400);
        let said = json_of(res).await["error"]["message"].to_string();
        assert!(said.contains(reason), "{said}");
    }
    assert_eq!(count(&app, "tickets").await, 0);
}

#[tokio::test]
async fn a_store_that_fails_files_no_ticket_and_says_so() {
    let app = TestApp::spawn("test").await;
    let (tl, ref_id) = setup(&app).await;
    // A file where the folder should be.
    std::fs::write(
        app.state.config.db_path.with_file_name("ticket-images"),
        "x",
    )
    .unwrap();
    let res = send(&app, TEAM, &team_fields(), &[SHOT], Some(&tl)).await;
    assert!(refusal(res).await.contains("could not save the images"));
    let api = send(&app, API, &report_fields(&ref_id), &[SHOT], None).await;
    assert_eq!(api.status(), 503);
    assert_eq!(json_of(api).await["error"]["code"], "storage_unavailable");
    assert_eq!(count(&app, "tickets").await, 0);
}

#[tokio::test]
async fn images_leave_with_their_project_and_so_do_those_no_ticket_took() {
    let app = TestApp::spawn("test").await;
    let (tl, _) = setup(&app).await;
    send(&app, TEAM, &team_fields(), &[SHOT, PHOTO], Some(&tl)).await;
    // The second image is refused, so the first one waits for a ticket that never comes.
    send(&app, TEAM, &team_fields(), &[SHOT, b"GIF89a"], Some(&tl)).await;
    assert_eq!((count(&app, "ticket_images").await, files(&app)), (3, 3));

    let sweep = async |at: i64| {
        monita::tickets::images::sweep(&app.state, at)
            .await
            .unwrap()
    };
    sweep(now()).await;
    assert_eq!(files(&app), 3, "a form may still be on its way");
    sweep(now() + 3_601).await;
    assert_eq!((count(&app, "ticket_images").await, files(&app)), (2, 2));

    app.state
        .db
        .write(async |c| {
            c.execute("DELETE FROM projects", ()).await?;
            Ok(())
        })
        .await
        .unwrap();
    sweep(now() + 3_601).await;
    assert_eq!((count(&app, "ticket_images").await, files(&app)), (0, 0));
}

#[tokio::test]
async fn images_count_toward_the_daily_cap_even_when_no_ticket_takes_them() {
    let app = TestApp::spawn("test").await;
    let (tl, ref_id) = setup(&app).await;
    let fields = report_fields(&ref_id);
    // Five tickets a day hold 20 images. Each of these forms saves 4 and is then refused.
    for _ in 0..5 {
        let res = send(&app, PUBLIC, &fields, &[WEBP; 5], None).await;
        assert!(refusal(res).await.contains("up to 4 images"));
    }
    assert_eq!(count(&app, "ticket_images").await, 20);
    let over = send(&app, API, &fields, &[WEBP], None).await;
    assert_eq!(over.status(), 429);
    assert_eq!(json_of(over).await["error"]["code"], "daily_cap_reached");
    assert_eq!(files(&app), 20);
    let words = send(&app, PUBLIC, &fields, &[], None).await;
    assert_eq!(words.status(), 201, "a report without images still goes");
    let team = send(&app, TEAM, &team_fields(), &[WEBP], Some(&tl)).await;
    assert_eq!(team.status(), 201);
}

#[tokio::test]
async fn a_stranger_cannot_make_monita_hold_a_large_form() {
    let app = TestApp::spawn("test").await;
    setup(&app).await;
    // 8 MB before the first part, in a part's headers, and in a text field.
    let junk = "x".repeat(8 * 1024 * 1024);
    for body in [
        junk.clone(),
        format!("--XX\r\nContent-Disposition: form-data; name=\"title\"\r\nX-Junk: {junk}"),
        format!(
            "--XX\r\nContent-Disposition: form-data; name=\"title\"\r\n\r\n{junk}\r\n--XX--\r\n"
        ),
    ] {
        let res = app
            .http
            .post(app.url(API))
            .header(header::CONTENT_TYPE, "multipart/form-data; boundary=XX")
            .body(body)
            .send()
            .await
            .unwrap();
        assert_eq!(res.status(), 413);
        assert_eq!(json_of(res).await["error"]["code"], "too_large");
    }
}

#[tokio::test]
async fn one_ref_id_sends_one_form_with_images_at_a_time() {
    let app = TestApp::spawn("test").await;
    let (tl, ref_id) = setup(&app).await;
    // A form that stops in the middle of its first image, and stays open.
    let addr = app.base.strip_prefix("http://").unwrap();
    let mut slow = tokio::net::TcpStream::connect(addr).await.unwrap();
    let mut head = format!(
        "POST {API} HTTP/1.1\r\nHost: x\r\nContent-Type: multipart/form-data; boundary=XX\r\nContent-Length: 100000\r\n\r\n"
    );
    for (name, value) in report_fields(&ref_id) {
        head +=
            &format!("--XX\r\nContent-Disposition: form-data; name=\"{name}\"\r\n\r\n{value}\r\n");
    }
    head +=
        "--XX\r\nContent-Disposition: form-data; name=\"images\"; filename=\"a.png\"\r\n\r\nhalf";
    tokio::io::AsyncWriteExt::write_all(&mut slow, head.as_bytes())
        .await
        .unwrap();
    let mut busy = String::new();
    for _ in 0..50 {
        let res = send(&app, PUBLIC, &report_fields(&ref_id), &[b"no image"], None).await;
        busy = refusal(res).await;
        if busy.contains("still sending") {
            break;
        }
        tokio::time::sleep(std::time::Duration::from_millis(20)).await;
    }
    assert!(busy.contains("still sending"), "{busy}");

    // Others go on: another reporter, the team, and this reporter without images.
    let (other, _) = monita::tickets::issue_ref_id(&app.state.db, 1, false)
        .await
        .unwrap();
    let another = send(&app, PUBLIC, &report_fields(&other), &[WEBP], None).await;
    assert_eq!(another.status(), 201);
    let team = send(&app, TEAM, &team_fields(), &[WEBP], Some(&tl)).await;
    assert_eq!(team.status(), 201);
    let words = send(&app, PUBLIC, &report_fields(&ref_id), &[], None).await;
    assert_eq!(words.status(), 201);

    // The turn ends with the connection.
    drop(slow);
    for _ in 0..50 {
        let res = send(&app, PUBLIC, &report_fields(&ref_id), &[WEBP], None).await;
        if res.status() == 201 {
            return;
        }
        tokio::time::sleep(std::time::Duration::from_millis(20)).await;
    }
    panic!("the ref ID never got its turn back");
}

type Objects = Arc<Mutex<HashMap<String, Vec<u8>>>>;

/// A small S3: it keeps objects by path and refuses a request that is not signed for its bucket.
async fn bucket(
    State(objects): State<Objects>,
    method: Method,
    uri: Uri,
    headers: HeaderMap,
    body: Bytes,
) -> AxumResponse {
    let signed = headers["authorization"]
        .to_str()
        .unwrap()
        .starts_with("AWS4-HMAC-SHA256 Credential=AKIA1/");
    if !signed || !uri.path().starts_with("/shop-") {
        let xml = "<Error><Code>AccessDenied</Code><Message>Access Denied.</Message></Error>";
        return (StatusCode::FORBIDDEN, xml).into_response();
    }
    let mut objects = objects.lock().unwrap();
    match method {
        Method::PUT => {
            objects.insert(uri.path().to_string(), body.to_vec());
            StatusCode::OK.into_response()
        }
        Method::GET => match objects.get(uri.path()) {
            Some(data) => data.clone().into_response(),
            None => StatusCode::NOT_FOUND.into_response(),
        },
        _ => {
            objects.remove(uri.path());
            StatusCode::NO_CONTENT.into_response()
        }
    }
}

#[tokio::test]
async fn an_admin_sends_images_to_a_bucket_and_old_ones_still_open_after_a_change() {
    let app = TestApp::spawn("test").await;
    let (tl, _) = setup(&app).await;
    let admin = app.super_admin("root@x.co").await;
    let objects = Objects::default();
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let endpoint = format!("http://{}", listener.local_addr().unwrap());
    let server = Router::new().fallback(bucket).with_state(objects.clone());
    tokio::spawn(async move { axum::serve(listener, server).await.unwrap() });
    let form = |name: &str, secret: &str| json!({ "place": "bucket", "endpoint": endpoint, "region": "us-east-1", "bucket": name, "access_key": "AKIA1", "secret_key": secret });
    let keys = || {
        let mut keys: Vec<String> = objects.lock().unwrap().keys().cloned().collect();
        keys.sort();
        keys
    };
    let put = async |who: &str, body: Value| {
        app.api_send(reqwest::Method::PUT, STORAGE, body, Some(who))
            .await
            .status()
            .as_u16()
    };
    let file = async || {
        let res = send(&app, TEAM, &team_fields(), &[SHOT], Some(&tl)).await;
        json_of(res).await["data"]["number"].as_i64().unwrap()
    };
    let opens = async |number: i64| {
        let id = images_of(&app, number, &tl).await[0]["id"].clone();
        app.get(&format!("{TEAM}/{number}/images/{id}"), Some(&tl))
            .await
            .status()
            .as_u16()
    };

    let on_server = file().await;
    let before = json_of(app.api_get(STORAGE, Some(&admin)).await).await;
    assert_eq!(before["data"]["place"], "local");
    assert!(
        before["data"]["folder"]
            .as_str()
            .unwrap()
            .ends_with("ticket-images")
    );

    let test = format!("{STORAGE}/test");
    let good = app
        .api_post(&test, form("shop-images", "s3cret"), Some(&admin))
        .await;
    assert_eq!(json_of(good).await["data"]["ok"], true);
    assert!(objects.lock().unwrap().is_empty(), "the test cleans up");
    let wrong = app
        .api_post(&test, form("other-bucket", "s3cret"), Some(&admin))
        .await;
    let said = json_of(wrong).await["data"]["error"].to_string();
    assert!(said.contains("AccessDenied"), "{said}");

    assert_eq!(put(&tl, form("shop-images", "s3cret")).await, 403);
    assert_eq!(put(&admin, form("Not A Bucket", "s3cret")).await, 422);
    assert_eq!(put(&admin, form("shop-images", "s3cret")).await, 204);
    assert_eq!(put(&admin, form("shop-images", "")).await, 204, "kept");
    let in_bucket = file().await;
    assert_eq!(keys().len(), 1);
    assert!(keys()[0].starts_with("/shop-images/ticket-images/") && keys()[0].ends_with(".png"));
    assert_eq!((opens(on_server).await, opens(in_bucket).await), (200, 200));

    // Another bucket, then the server again: each image opens where it was saved.
    assert_eq!(put(&admin, form("shop-new", "")).await, 204);
    let in_new = file().await;
    assert!(keys()[1].starts_with("/shop-new/ticket-images/"));
    assert_eq!((opens(in_bucket).await, opens(in_new).await), (200, 200));
    assert_eq!(put(&admin, json!({ "place": "local" })).await, 204);
    assert_eq!((opens(in_bucket).await, opens(in_new).await), (200, 200));

    // A supervisor reads the page without the key's ID.
    let supervisor = supervisor(&app).await;
    let seen = json_of(app.api_get(STORAGE, Some(&supervisor)).await).await;
    assert_eq!(seen["data"]["bucket"], "shop-new");
    assert_eq!(seen["data"]["access_key"], Value::Null);
    assert_eq!(put(&supervisor, json!({ "place": "local" })).await, 403);

    let view = app
        .api_get(STORAGE, Some(&admin))
        .await
        .text()
        .await
        .unwrap();
    assert!(view.contains("\"has_secret\":true") && !view.contains("s3cret"));

    // The clean-up reaches every place.
    app.state
        .db
        .write(async |c| {
            c.execute("DELETE FROM projects", ()).await?;
            Ok(())
        })
        .await
        .unwrap();
    monita::tickets::images::sweep(&app.state, now() + 3_601)
        .await
        .unwrap();
    assert_eq!((keys().len(), files(&app)), (0, 0));
}
