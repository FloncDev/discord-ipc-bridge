use std::{collections::HashMap, sync::Arc};

use tokio::sync::RwLock;

use crate::discord::events::VoiceParticipant;

pub mod discord;
pub mod ipc;

#[derive(Debug, Default)]
pub struct State {
    pub is_muted: bool,
    pub is_deafened: bool,
    pub channel_name: Option<String>,
    pub channel_id: Option<String>,
    pub guild_id: Option<String>,
    pub voice_participants: HashMap<String, VoiceParticipant>, // user ids to their voiceuser
}

impl State {
    pub fn new() -> Self {
        State::default()
    }

    pub fn audio_status(&self) -> (bool, bool) {
        (self.is_muted, self.is_deafened)
    }

    pub fn set_audio_status(&mut self, is_muted: bool, is_deafened: bool) {
        self.is_muted = is_muted;
        self.is_deafened = is_deafened;
    }

    pub fn voice_channel(&self) -> Option<(String, String)> {
        match (&self.channel_id, &self.guild_id) {
            (Some(channel_id), Some(guild_id)) => Some((channel_id.clone(), guild_id.clone())),
            _ => None,
        }
    }

    pub fn set_voice_channel(&mut self, channel_id: Option<String>, guild_id: Option<String>) {
        self.channel_id = channel_id;
        self.guild_id = guild_id;
        self.channel_name = None;

        // Whenever the voice channel changes, clear the voice users
        self.voice_participants.clear();
    }

    pub fn set_participants(&mut self, participants: Vec<VoiceParticipant>) {
        self.voice_participants = participants
            .into_iter()
            .map(|p| (p.user.id.clone(), p))
            .collect();
    }

    pub fn set_participant(&mut self, participant: VoiceParticipant) {
        self.voice_participants
            .insert(participant.user.id.clone(), participant);
    }

    pub fn remove_participant(&mut self, user_id: &str) {
        self.voice_participants.remove(user_id);
    }
}

pub type SharedState = Arc<RwLock<State>>;
