use serde::Deserialize;

use crate::discord::events::{User, VoiceParticipant};

#[derive(Deserialize, Debug)]
pub struct Response {
    #[serde(flatten)]
    pub cmd: Commands,
}

#[derive(Deserialize, Debug)]
pub struct SelectedChannel {
    #[serde(rename = "id")]
    pub channel_id: String,
    pub guild_id: Option<String>,
}

#[derive(Deserialize, Debug)]
#[serde(tag = "cmd", content = "data")]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
#[non_exhaustive]
pub enum Commands {
    Authorize {
        code: String,
    },
    Authenticate {
        user: User,
    },
    Error {
        code: u32,
        message: String,
    },
    // `data` is null when not in a voice channel
    GetSelectedVoiceChannel(Option<SelectedChannel>),
    GetChannel {
        #[serde(rename = "id")]
        channel_id: String,
        #[serde(default)]
        name: String,
        #[serde(default)]
        voice_states: Vec<VoiceParticipant>,
    },
    Subscribe {
        #[serde(rename = "evt")]
        event: String,
    },
    Unsubscribe {
        #[serde(rename = "evt")]
        event: String,
    },
    // Dont need to handle it because we get same data from VoiceStatusUpdate event
    SetVoiceSettings {
        mute: bool,
        deaf: bool,
    },
}
