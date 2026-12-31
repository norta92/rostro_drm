use serde::{Deserialize, Serialize};
use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::os::unix::net::UnixDatagram;
use std::path::Path;
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};

pub const SOCKET_PATH: &str = "/tmp/rostro_ia.sock";

#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(default)]
pub struct AvatarState {
    pub mouth_open: f32,
    pub mouth_width: f32,
    pub pulse: f32,
    pub yaw: f32,
    pub pitch: f32,
    pub roll: f32,
    pub smile: f32,
    pub tension: f32,
    pub gaze_y: f32,
    pub gaze_x: f32,
    pub lids: f32,
    pub asymmetry: f32,
    pub brow: f32,
    pub blink: f32,
    pub wink: f32,
    pub offset_x: f32,
    pub depth: f32,
    pub visibility: f32,
    pub offset_y: f32,
    pub state: String,
    #[serde(skip)]
    pub last_update: Option<Instant>,
}

impl Default for AvatarState {
    fn default() -> Self {
        Self {
            mouth_open: 0.0,
            mouth_width: 0.0,
            pulse: 1.0,
            yaw: 0.0,
            pitch: 0.0,
            roll: 0.0,
            smile: 0.0,
            tension: 0.0,
            gaze_y: 0.0,
            gaze_x: 0.0,
            lids: 0.0,
            asymmetry: 0.0,
            brow: 0.0,
            blink: 0.0,
            wink: 0.0,
            offset_x: 0.0,
            depth: 0.0,
            visibility: 1.0,
            offset_y: 0.0,
            state: "idle".to_string(),
            last_update: None,
        }
    }
}

impl AvatarState {
    pub fn follow(&mut self, target: &Self) {
        // Evitar que un emisor interrumpido deje la boca abierta.
        let stale = target
            .last_update
            .is_some_and(|t| t.elapsed() > Duration::from_millis(250));
        let open = if stale { 0.0 } else { target.mouth_open };
        let width = if stale { 0.0 } else { target.mouth_width };
        self.mouth_open += (open - self.mouth_open) * 0.82;
        self.mouth_width += (width - self.mouth_width) * 0.75;
        self.pulse += (target.pulse - self.pulse) * 0.20;
        self.yaw += (target.yaw - self.yaw) * 0.12;
        self.pitch += (target.pitch - self.pitch) * 0.12;
        self.roll += (target.roll - self.roll) * 0.10;
        self.smile += (target.smile - self.smile) * 0.12;
        self.blink = if stale { 0.0 } else { target.blink };
        self.wink = if stale { 0.0 } else { target.wink };
        self.offset_x += (target.offset_x - self.offset_x) * 0.09;
        self.depth += (target.depth - self.depth) * 0.09;
        self.gaze_x += (target.gaze_x - self.gaze_x) * 0.58;
        self.gaze_y += (target.gaze_y - self.gaze_y) * 0.58;
        self.brow += (target.brow - self.brow) * 0.38;
        self.asymmetry += (target.asymmetry - self.asymmetry) * 0.32;
        self.lids += (target.lids - self.lids) * 0.45;
        self.tension += (target.tension - self.tension) * 0.45;
        self.visibility += (target.visibility - self.visibility) * 0.05;
        self.offset_y += (target.offset_y - self.offset_y) * 0.06;
    }
}

pub fn spawn_ipc_listener(shared: Arc<Mutex<AvatarState>>) {
    thread::spawn(move || {
        let custom = std::env::var_os("ROSTRO_SOCKET");
        let path = custom
            .as_deref()
            .map(Path::new)
            .unwrap_or_else(|| Path::new(SOCKET_PATH));
        if custom.is_none() && path.exists() {
            let _ = fs::remove_file(path);
        }

        let socket = match UnixDatagram::bind(path) {
            Ok(s) => s,
            Err(e) => {
                eprintln!("[IPC] Error creando socket {}: {}", path.display(), e);
                return;
            }
        };
        if custom.is_none() {
            let _ = fs::set_permissions(path, fs::Permissions::from_mode(0o666));
        }
        let _ = socket.set_read_timeout(Some(Duration::from_millis(50)));
        eprintln!("[IPC] Escuchando en {}", path.display());

        let mut buf = [0u8; 1024];
        loop {
            match socket.recv(&mut buf) {
                Ok(n) if n > 0 => {
                    if let Ok(parsed) = serde_json::from_slice::<AvatarState>(&buf[..n]) {
                        if let Ok(mut guard) = shared.lock() {
                            guard.mouth_open = parsed.mouth_open.clamp(0.0, 1.0);
                            guard.mouth_width = parsed.mouth_width.clamp(0.0, 1.0);
                            guard.pulse = parsed.pulse.clamp(0.1, 1.8);
                            guard.yaw = parsed.yaw.clamp(-1.0, 1.0);
                            guard.pitch = parsed.pitch.clamp(-0.8, 0.8);
                            guard.roll = parsed.roll.clamp(-0.5, 0.5);
                            guard.smile = parsed.smile.clamp(0.0, 1.0);
                            guard.tension = parsed.tension.clamp(0.0, 1.0);
                            guard.gaze_y = parsed.gaze_y.clamp(-1.0, 1.0);
                            guard.gaze_x = parsed.gaze_x.clamp(-1.0, 1.0);
                            guard.lids = parsed.lids.clamp(-1.0, 1.0);
                            guard.asymmetry = parsed.asymmetry.clamp(-1.0, 1.0);
                            guard.brow = parsed.brow.clamp(-1.0, 1.0);
                            guard.blink = parsed.blink.clamp(0.0, 1.0);
                            guard.wink = parsed.wink.clamp(-1.0, 1.0);
                            guard.offset_x = parsed.offset_x.clamp(-1.0, 1.0);
                            guard.depth = parsed.depth.clamp(-1.0, 1.0);
                            guard.visibility = parsed.visibility.clamp(0.0, 1.0);
                            guard.offset_y = parsed.offset_y.clamp(-1.0, 1.0);
                            if !parsed.state.is_empty() {
                                guard.state = parsed.state;
                            }
                            guard.last_update = Some(Instant::now());
                        }
                    }
                }
                _ => {}
            }
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn interrupted_speech_releases_the_lips() {
        let mut current = AvatarState::default();
        let mut voice = AvatarState {
            mouth_open: 1.0,
            mouth_width: 0.9,
            last_update: Some(Instant::now()),
            ..Default::default()
        };
        current.follow(&voice);
        assert!(current.mouth_open > 0.8 && current.mouth_width > 0.6);
        voice.last_update = Some(Instant::now() - Duration::from_secs(1));
        for _ in 0..4 {
            current.follow(&voice);
        }
        assert!(current.mouth_open < 0.01 && current.mouth_width < 0.01);
    }
}
