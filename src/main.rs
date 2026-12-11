use std::sync::Arc;

use anyhow::{Context, Result};
use discord_ipc_bridge::{
    State,
    discord::{Client, EventData},
    ipc::{Command, server::run_server},
};
use tokio::sync::{RwLock, broadcast, mpsc};

#[tokio::main]
async fn main() -> Result<()> {
    tracing_subscriber::fmt::init();
    dotenvy::dotenv().ok();

    let client_id = std::env::var("CLIENT_ID").context("CLIENT_ID not set")?;
    let client_secret = std::env::var("CLIENT_SECRET").context("CLIENT_SECRET not set")?;

    // TODO: Wait for IPC socket to be there, discord may not have launched yet
    let client = Client::connect(&client_id, &client_secret)
        .await
        .context("Failed to connect to Discord IPC")?;

    let (mpsc_tx, mpsc_rx) = mpsc::channel::<Command>(32);
    let (broadcast_tx, broadcast_rx) = broadcast::channel::<EventData>(32);
    let state = Arc::new(RwLock::new(State::new()));

    // Spawn a listener to log broadcasted events
    // tokio::spawn(async move {
    //     let broadcast_rx = broadcast_tx.subscribe();
    //     while let Ok(event) = broadcast_rx.recv().await {
    //         tracing::debug!("Received broadcast event: {event:?}");
    //     }
    // });

    // Run the client
    let user = client.user.clone().unwrap();

    let cloned_state = state.clone();
    let mut client_handle =
        tokio::spawn(async move { client.run(cloned_state, broadcast_tx, mpsc_rx).await });

    let ipc_handle = tokio::spawn(async move {
        run_server(state, broadcast_rx, mpsc_tx, user).await;
    });

    // let _ = cmd_tx.send(Command::ToggleMute).await;

    // Exit with an error if the Discord client stops (e.g. Discord closed),
    // so systemd's Restart=on-failure restarts us.
    tokio::select! {
        res = &mut client_handle => {
            ipc_handle.abort();
            res.context("Discord client task panicked")?
                .context("Discord client stopped")?;
        }
        res = tokio::signal::ctrl_c() => {
            res.context("Failed to listen for Ctrl+C")?;
            tracing::info!("Shutting down..");
            client_handle.abort();
            ipc_handle.abort();
        }
    }

    Ok(())
}
