use std::{env, fmt::Display, io, path::Path, process::ExitCode, sync::Arc};

use axum::{
    body::{Body, Bytes},
    extract::State,
    http::{header, StatusCode},
    response::{IntoResponse, Response},
    routing::{get, post},
    Json, Router,
};
use futures_util::{stream, StreamExt};
use tokio::{
    fs::File,
    io::AsyncWriteExt,
    net::TcpListener,
    signal::unix::{signal, SignalKind},
    sync::Semaphore,
};
use tokio_util::io::ReaderStream;
use uuid::Uuid;

use crate::verifier;

const DEFAULT_ADDRESS: &str = "0.0.0.0:8080";
const MAX_UPLOAD_BYTES: usize = 500 * 1024 * 1024;
const CONCURRENT_VERIFICATIONS: usize = 1;

pub fn run() -> ExitCode {
    match tokio::runtime::Runtime::new().and_then(|runtime| runtime.block_on(serve())) {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("server failed: {error}");
            ExitCode::FAILURE
        }
    }
}

async fn serve() -> io::Result<()> {
    let address = env::var("LISTEN_ADDRESS").unwrap_or_else(|_| DEFAULT_ADDRESS.to_string());
    let listener = TcpListener::bind(&address).await?;
    let app = Router::new()
        .route("/health", get(|| async { StatusCode::OK }))
        .route("/verify", post(verify))
        .with_state(Arc::new(Semaphore::new(CONCURRENT_VERIFICATIONS)));
    let mut terminate = signal(SignalKind::terminate())?;
    axum::serve(listener, app)
        .with_graceful_shutdown(async move {
            terminate.recv().await;
        })
        .await
}

struct Failure(StatusCode, String);

impl IntoResponse for Failure {
    fn into_response(self) -> Response {
        (self.0, Json(serde_json::json!({ "error": self.1 }))).into_response()
    }
}

fn internal(error: impl Display) -> Failure {
    Failure(StatusCode::INTERNAL_SERVER_ERROR, error.to_string())
}

async fn verify(
    State(verifications): State<Arc<Semaphore>>,
    body: Body,
) -> Result<Response, Failure> {
    let directory = tempfile::tempdir().map_err(internal)?;
    let input = directory.path().join("book.epub");
    receive(body, &input).await?;

    let permit = verifications.acquire_owned().await.map_err(internal)?;
    let (directory, outcome) = tokio::task::spawn_blocking(move || {
        let _permit = permit;
        let outcome = check(&input);
        (directory, outcome)
    })
    .await
    .map_err(internal)?;

    let metadata = outcome?;
    let book = File::open(directory.path().join("book.epub.tmp"))
        .await
        .map_err(internal)?;
    Ok(multipart(metadata, book))
}

async fn receive(body: Body, path: &Path) -> Result<(), Failure> {
    let mut file = File::create(path).await.map_err(internal)?;
    let mut chunks = body.into_data_stream();
    let mut received = 0;
    while let Some(chunk) = chunks.next().await {
        let chunk = chunk.map_err(|error| Failure(StatusCode::BAD_REQUEST, error.to_string()))?;
        received += chunk.len();
        if received > MAX_UPLOAD_BYTES {
            let message = "book is too large".to_string();
            return Err(Failure(StatusCode::PAYLOAD_TOO_LARGE, message));
        }
        file.write_all(&chunk).await.map_err(internal)?;
    }
    file.flush().await.map_err(internal)
}

fn check(input: &Path) -> Result<Vec<u8>, Failure> {
    let name = input
        .to_str()
        .ok_or_else(|| internal("temporary path is not valid UTF-8"))?;
    let metadata = verifier::verify_epub(name)
        .map_err(|error| Failure(StatusCode::UNPROCESSABLE_ENTITY, error.to_string()))?;
    serde_json::to_vec(&metadata).map_err(internal)
}

fn multipart(metadata: Vec<u8>, book: File) -> Response {
    let boundary = Uuid::new_v4().simple().to_string();
    let mut head = format!(
        "--{boundary}\r\nContent-Disposition: form-data; name=\"metadata\"\r\nContent-Type: application/json\r\n\r\n"
    )
    .into_bytes();
    head.extend(metadata);
    head.extend(
        format!(
            "\r\n--{boundary}\r\nContent-Disposition: form-data; name=\"book\"; filename=\"book.epub\"\r\nContent-Type: application/epub+zip\r\n\r\n"
        )
        .into_bytes(),
    );
    let tail = format!("\r\n--{boundary}--\r\n");
    let parts = stream::once(async { io::Result::Ok(Bytes::from(head)) })
        .chain(ReaderStream::new(book))
        .chain(stream::once(async { Ok(Bytes::from(tail)) }));
    let content_type = format!("multipart/form-data; boundary={boundary}");
    (
        [(header::CONTENT_TYPE, content_type)],
        Body::from_stream(parts),
    )
        .into_response()
}