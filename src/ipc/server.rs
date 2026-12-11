use std::path::Path;

use anyhow::{Context, Result};
use tokio::{
    io::{AsyncBufReadExt, AsyncWriteExt, BufReader},
    net::{UnixListener, UnixStream},
    sync::{broadcast, mpsc},
};

use crate::{
    SharedState,
    discord::{EventData, events::User},
    ipc::Command,
};

fn get_socket_path() -> String {
    if let Ok(path) = dotenvy::var("IPC_socket_path") {
        return path;
    }

    if let Ok(path) = dotenvy::var("XDG_RUNTIME_DIR") {
        return format!("{}/discord-bridge", path);
    }

    "/tmp/discord-bridge".into()
}

pub async fn run_server(
    state: SharedState,
    broadcast_rx: broadcast::Receiver<EventData>,
    mpsc_tx: mpsc::Sender<Command>,
    user: User,
) -> ! {
    let socket_path = get_socket_path();

    if Path::new(&socket_path).exists() {
        let _ = tokio::fs::remove_file(&socket_path).await;
    }

    let listener = UnixListener::bind(&socket_path)
        .inspect_err(|e| {
            tracing::error!(path = &socket_path, error = %e, "Failed to bind to socket");
        })
        .unwrap();

    tracing::info!(path = &socket_path, "Listening for connections");

    loop {
        match listener.accept().await {
            Ok((mut stream, addr)) => {
                let mpsc_tx = mpsc_tx.clone();
                let broadcast_rx = broadcast_rx.resubscribe();

                // let channel_id = { state.read().await.channel_id.clone() };
                let s = state.read().await;

                let user_json = serde_json::json!({
                    "evt": "INIT",
                    "data": {
                        "user": user,
                        "channel_name": s.channel_name,
                        "channel_id": s.channel_id,
                        "guild_id": s.guild_id,
                        "mute": s.is_muted,
                        "deaf": s.is_deafened,
                        "voice_states": s.voice_participants.values().collect::<Vec<_>>()
                    }
                });

                let _ = stream.write_all(user_json.to_string().as_bytes()).await;
                let _ = stream.write_all(b"\n").await;
                let _ = stream.flush().await;

                tokio::spawn(async move {
                    tracing::info!(peer = ?addr, "Accepted connection");
                    if let Err(e) = handle_client(stream, mpsc_tx, broadcast_rx).await {
                        tracing::error!(error = format!("{e:#}"), "Error handling connection");
                    }
                });
            }
            Err(e) => {
                tracing::error!(error = %e, "Failed to accept connection");
            }
        }
    }
}

async fn handle_client(
    stream: UnixStream,
    mpsc_tx: mpsc::Sender<Command>,
    mut broadcast_rx: broadcast::Receiver<EventData>,
) -> Result<()> {
    let (reader, mut writer) = stream.into_split();
    let mut lines = BufReader::new(reader).lines();

    loop {
        tokio::select! {
            line = lines.next_line() => {
                match line.context("Failed to read from client")? {
                    Some(raw) => {
                        let Ok(cmd) = serde_json::from_str::<Command>(&raw).inspect_err(|e| {
                            tracing::warn!(error = %e, "Invalid client message");
                        }) else {
                            continue;
                        };

                        mpsc_tx
                            .send(cmd)
                            .await
                            .context("Failed to send command to Discord client")?;
                    },
                    None => break,
                }
            }

            event = broadcast_rx.recv() => {
                match event {
                    Ok(data) => {
                        let mut msg = serde_json::to_vec(&data)
                            .context("Failed to serialize event")?;
                        msg.push(b'\n');
                        writer
                            .write_all(&msg)
                            .await
                            .context("Failed to write to client")?;
                    }
                    Err(broadcast::error::RecvError::Lagged(count)) => {
                        tracing::warn!(count, "Client lagged behind broadcasts");
                    }
                    Err(broadcast::error::RecvError::Closed) => break,
                }
            }
        }
    }

    Ok(())
}
