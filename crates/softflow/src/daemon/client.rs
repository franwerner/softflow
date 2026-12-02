//! Client side of the daemon protocol, used by `sf up`, `sf down` and `sf ls`.

use std::time::Duration;

use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};
use tokio::net::UnixStream;

use super::protocol::{Request, Response, socket_path};

#[derive(Debug, thiserror::Error)]
pub enum ClientError {
    #[error("sf daemon is not running (start it with `sf daemon install`)")]
    NotRunning,
    #[error("sf daemon did not answer within {}s", .0.as_secs())]
    Timeout(Duration),
    #[error("cannot talk to sf daemon: {0}")]
    Io(#[from] std::io::Error),
    #[error("invalid response from sf daemon: {0}")]
    Protocol(#[from] serde_json::Error),
}

/// Sends one request and waits for the response.
pub async fn request(request: Request) -> Result<Response, ClientError> {
    // A reconcile queries every host over SSH, so it gets more time than a status.
    let limit = match request {
        Request::Status => Duration::from_secs(3),
        Request::Reconcile => Duration::from_secs(30),
    };
    tokio::time::timeout(limit, exchange(request))
        .await
        .map_err(|_| ClientError::Timeout(limit))?
}

async fn exchange(request: Request) -> Result<Response, ClientError> {
    let stream = UnixStream::connect(socket_path())
        .await
        .map_err(|_| ClientError::NotRunning)?;
    let (reader, mut writer) = stream.into_split();
    let mut line = serde_json::to_string(&request)?;
    line.push('\n');
    writer.write_all(line.as_bytes()).await?;

    let mut response = String::new();
    BufReader::new(reader).read_line(&mut response).await?;
    Ok(serde_json::from_str(&response)?)
}
