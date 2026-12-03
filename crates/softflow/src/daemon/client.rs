//! Client side of the daemon protocol, used by `sf up`, `sf down` and `sf ls`.
//!
//! The daemon serving this user is the user's own (`socket_path`) or, without one, the
//! machine's shared daemon (`shared_socket_path`), which another user may run.

use std::os::unix::fs::MetadataExt;
use std::time::Duration;

use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};
use tokio::net::UnixStream;

use super::protocol::{Request, Response, shared_socket_path, socket_path};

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
    let stream = connect().await?;
    let (reader, mut writer) = stream.into_split();
    let mut line = serde_json::to_string(&request)?;
    line.push('\n');
    writer.write_all(line.as_bytes()).await?;

    let mut response = String::new();
    BufReader::new(reader).read_line(&mut response).await?;
    Ok(serde_json::from_str(&response)?)
}

/// The user's own daemon first, then the machine's shared one.
async fn connect() -> Result<UnixStream, ClientError> {
    if let Ok(stream) = UnixStream::connect(socket_path()).await {
        return Ok(stream);
    }
    UnixStream::connect(shared_socket_path())
        .await
        .map_err(|_| ClientError::NotRunning)
}

/// Name of the user whose daemon answers on the shared socket, when it is not this user.
/// `None` when no daemon answers there or it is this user's own.
pub async fn other_users_daemon() -> Option<String> {
    let stream = UnixStream::connect(shared_socket_path()).await.ok()?;
    let owner = stream.peer_cred().ok()?.uid();
    let me = std::fs::metadata("/proc/self").ok()?.uid();
    (owner != me).then(|| user_name(owner))
}

/// Login name of `uid` from `/etc/passwd`, or `uid <n>` when it is not listed.
fn user_name(uid: u32) -> String {
    std::fs::read_to_string("/etc/passwd")
        .ok()
        .and_then(|passwd| name_in_passwd(&passwd, uid))
        .unwrap_or_else(|| format!("uid {uid}"))
}

fn name_in_passwd(passwd: &str, uid: u32) -> Option<String> {
    passwd.lines().find_map(|line| {
        let mut fields = line.split(':');
        let name = fields.next()?;
        let id = fields.nth(1)?.parse::<u32>().ok()?;
        (id == uid).then(|| name.to_owned())
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_the_login_name_of_a_uid() {
        let passwd =
            "root:x:0:0::/root:/bin/bash\nfranquillo:x:1000:1000::/home/franquillo:/bin/bash\n";
        assert_eq!(name_in_passwd(passwd, 1000).as_deref(), Some("franquillo"));
        assert_eq!(name_in_passwd(passwd, 0).as_deref(), Some("root"));
        assert_eq!(name_in_passwd(passwd, 1003), None);
    }
}
