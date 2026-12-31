//! La consola controla el ciclo de vida. El adaptador sólo entrega voz y texto.
use crate::gestures::{blink, Gestures};
use crate::ipc::AvatarState;
use serde::Deserialize;
use serde_json::json;
use std::io::{self, BufRead, BufReader, Write};
use std::os::fd::OwnedFd;
use std::os::unix::net::UnixStream;
use std::process::{Child, Command, Stdio};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

const SILENCE: Duration = Duration::from_secs(15);

#[derive(Debug, PartialEq)]
enum Phase {
    Black,
    Listening(Instant),
    Thinking,
    Speaking,
}

#[derive(Default, Deserialize)]
#[serde(default)]
struct Event {
    text: String,
    final_text: bool,
    turn: Option<u64>,
    speech: Option<String>,
    lips: Option<[f32; 3]>,
    done: bool,
}

struct Session {
    phase: Phase,
    turn: u64,
    start: Instant,
    lips: [f32; 3],
    gestures: Gestures,
    question: bool,
    negative: bool,
    upbeat: bool,
}

fn after_name(text: &str) -> Option<&str> {
    let boundary = |c: char| !c.is_alphanumeric();
    let mut end = 0;
    for part in text.split_inclusive(boundary) {
        end += part.len();
        let word = part.trim_end_matches(boundary);
        if word.eq_ignore_ascii_case("eva") {
            return Some(text[end..].trim_start_matches(boundary));
        }
    }
    None
}

impl Session {
    fn new(now: Instant) -> Self {
        Self {
            phase: Phase::Black,
            turn: 0,
            start: now,
            lips: [0.; 3],
            gestures: Gestures::default(),
            question: false,
            negative: false,
            upbeat: false,
        }
    }

    fn reset(&mut self) {
        self.turn += 1;
        self.phase = Phase::Black;
        self.lips = [0.; 3];
        self.gestures = Gestures::default();
    }

    fn event(&mut self, event: Event, now: Instant) -> Option<serde_json::Value> {
        if let Some(turn) = event.turn {
            if turn != self.turn {
                return None;
            }
            if event.done {
                self.phase = Phase::Listening(now);
                self.lips = [0.; 3];
            } else if let Some(phrase) = event.speech {
                self.negative = negation(&phrase);
                self.question = phrase.contains(['?', '¿']);
                self.upbeat = !self.negative && phrase.contains(['!', '¡']);
                self.phase = Phase::Speaking;
                self.start = now;
            } else if let Some(lips) = event.lips {
                self.lips = lips;
            }
            return None;
        }
        let text = event.text.trim();
        if text.is_empty() {
            return None;
        }
        let rest = after_name(text);
        let mut cancel = false;
        match self.phase {
            Phase::Black | Phase::Thinking | Phase::Speaking => {
                rest?;
                cancel = true;
                self.turn += 1;
                self.start = now;
                self.lips = [0.; 3];
            }
            Phase::Listening(_) => {}
        }
        self.phase = Phase::Listening(now);
        let question = rest.unwrap_or(text);
        if event.final_text && !question.is_empty() {
            if self.gestures.command(question, now) {
                return cancel.then(|| json!({"stop":true}));
            }
            self.turn += 1;
            self.phase = Phase::Thinking;
            return Some(json!({"ask":question,"turn":self.turn}));
        }
        cancel.then(|| json!({"stop":true}))
    }

    fn frame(&mut self, now: Instant) -> AvatarState {
        if matches!(self.phase, Phase::Listening(last) if now.duration_since(last)>=SILENCE) {
            self.reset();
        }
        let time = now.duration_since(self.start).as_secs_f32();
        let mut face = AvatarState {
            visibility: if self.phase == Phase::Black { 0. } else { 1. },
            blink: blink(time),
            yaw: 0.025 * (time * 1.3).sin(),
            ..Default::default()
        };
        match self.phase {
            Phase::Thinking => {
                face.gaze_x = 0.38;
                face.pitch = -0.08;
            }
            Phase::Listening(_) => {
                face.brow = 0.15;
                face.gaze_x = 0.055 * (time * 1.7).sin();
                face.gaze_y = 0.035 * (time * 2.1).sin();
            }
            Phase::Speaking => {
                let [open, width, onset] = self.lips;
                face.mouth_open = open;
                face.mouth_width = width;
                face.pitch = 0.045 * open * (time * 4.).sin() - onset.min(0.15);
                face.brow = (onset * 2.).min(0.26);
                if self.upbeat {
                    face.smile = 0.36 + 0.16 * open;
                    face.lids = -0.12;
                    face.brow += 0.18;
                }
                if self.negative && time < 0.87 {
                    face.yaw += 0.18 * (time * std::f32::consts::TAU / 0.87).sin();
                }
                if self.question {
                    face.brow += 0.38;
                    face.asymmetry = 0.25;
                    face.roll = -0.07;
                }
            }
            Phase::Black => return face,
        }
        self.gestures
            .animate(&mut face, now, matches!(self.phase, Phase::Listening(_)));
        face
    }
}

fn negation(text: &str) -> bool {
    text.split(|c: char| !c.is_alphanumeric())
        .find(|w| !w.is_empty())
        .is_some_and(|w| matches!(w.to_lowercase().as_str(), "no" | "nunca" | "tampoco"))
}

pub fn screen(state: Arc<Mutex<AvatarState>>) {
    if let Ok(mut initial) = state.lock() {
        initial.visibility = 0.;
    }
    std::thread::spawn(move || {
        for line in io::stdin().lock().lines().map_while(Result::ok) {
            if let Ok(frame) = serde_json::from_str(&line) {
                if let Ok(mut target) = state.lock() {
                    *target = frame;
                }
            }
        }
        std::process::exit(0);
    });
}

struct Process(Child);
impl Drop for Process {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

fn send(child: &mut Child, message: serde_json::Value) -> io::Result<()> {
    writeln!(
        child
            .stdin
            .as_mut()
            .ok_or_else(|| io::Error::other("Canal cerrado"))?,
        "{message}"
    )
}

fn console_name() -> io::Result<String> {
    let tty = std::fs::read_link("/proc/self/fd/0")?;
    let name = tty
        .strip_prefix("/dev")
        .map_err(io::Error::other)?
        .to_string_lossy();
    if !name.starts_with("tty") || name[3..].parse::<u16>().is_err() {
        return Err(io::Error::other("Usá una TTY Linux"));
    }
    Ok(name.into_owned())
}

pub fn run(window: bool) -> io::Result<()> {
    let console = if window { None } else { Some(console_name()?) };
    let (reader, writer) = UnixStream::pair()?;
    reader.set_nonblocking(true)?;
    let mut input = BufReader::new(reader);
    let mut audio = Command::new(".eva/bin/python");
    audio.args(["-u", "eva_audio.py"]);
    for option in std::env::args().skip(2) {
        match option.as_str() {
            "--cel" if window => {
                audio.arg("--cel");
            }
            "--solo-gestos" => {
                audio.arg("--solo-gestos");
            }
            _ => {
                return Err(io::Error::other(format!(
                    "Opción inválida para este modo: {option}"
                )))
            }
        }
    }
    let mut worker = audio
        .stdin(Stdio::piped())
        .stdout(Stdio::from(OwnedFd::from(writer)))
        .spawn()?;
    // El adaptador observa EOF y cierra su servidor y el micrófono al salir.
    let mut display: Option<Process> = None;
    let mut session = Session::new(Instant::now());
    let mut epoch = 0;
    let mut sent_black = false;
    let mut frame = Vec::with_capacity(512);
    let mut line = String::new();
    loop {
        let active = match &console {
            None => true,
            Some(name) => std::fs::read_to_string("/sys/class/tty/tty0/active")?.trim() == name,
        };
        if !active {
            if display.take().is_some() {
                session.reset();
                send(&mut worker, json!({"active":false}))?;
            }
        } else if display.is_none() {
            display = Some(Process(
                Command::new(std::env::current_exe()?)
                    .arg(if window {
                        "--eva-preview"
                    } else {
                        "--eva-screen"
                    })
                    .stdin(Stdio::piped())
                    .spawn()?,
            ));
            epoch += 1;
            sent_black = false;
            send(&mut worker, json!({"active":true,"session":epoch}))?;
        }
        for _ in 0..64 {
            match input.read_line(&mut line) {
                Ok(0) => return Err(io::Error::other("Se cerró el adaptador de voz")),
                Ok(_) => {
                    if !line.ends_with('\n') {
                        break;
                    }
                    let data: serde_json::Value = serde_json::from_str(&line)?;
                    if display.is_some() && data["session"].as_u64() == Some(epoch) {
                        if let Some(cmd) =
                            session.event(serde_json::from_value(data)?, Instant::now())
                        {
                            send(&mut worker, cmd)?;
                        }
                    }
                    line.clear();
                }
                Err(e) if e.kind() == io::ErrorKind::WouldBlock => break,
                Err(e) => return Err(e),
            }
        }
        if let Some(child) = display.as_mut() {
            if let Some(status) = child.0.try_wait()? {
                if window && status.success() {
                    return Ok(());
                }
                return Err(io::Error::other(format!("Se cerró la pantalla: {status}")));
            }
            let f = session.frame(Instant::now());
            if !sent_black || f.visibility > 0. {
                let pipe = child
                    .0
                    .stdin
                    .as_mut()
                    .ok_or_else(|| io::Error::other("Pantalla desconectada"))?;
                frame.clear();
                serde_json::to_writer(&mut frame, &f)?;
                frame.push(b'\n');
                pipe.write_all(&frame)?;
                sent_black = f.visibility == 0.;
            }
        }
        std::thread::sleep(Duration::from_millis(16));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn heard(text: &str) -> Event {
        Event {
            text: text.into(),
            final_text: true,
            ..Default::default()
        }
    }
    #[test]
    fn silence_only_counts_after_playback() {
        let now = Instant::now();
        let mut s = Session::new(now);
        s.event(heard("Eva hola"), now);
        let turn = Some(s.turn);
        let end = now + SILENCE * 2;
        assert_eq!(s.frame(end).visibility, 1.);
        s.event(
            Event {
                turn,
                done: true,
                ..Default::default()
            },
            end,
        );
        let later = end + Duration::from_secs(14);
        s.event(
            Event {
                text: "seguimos".into(),
                ..Default::default()
            },
            later,
        );
        assert_eq!(s.frame(end + SILENCE).visibility, 1.);
        assert_eq!(s.frame(later + SILENCE).visibility, 0.);
    }

    #[test]
    fn spoken_actions_stay_local_and_reset_on_sleep() {
        let now = Instant::now();
        for command in [
            "sonreí",
            "guiñaba un ojo",
            "acércate y irrite",
            "gira a la derecha",
            "bonete de perfil",
            "volví al centro",
            "hache cara de duda",
            "mira a la izquierda",
            "hacé cara de sorpresa",
            "guiñame un ojo",
            "asentí",
            "negá con la cabeza",
        ] {
            let mut s = Session::new(now);
            let result = s.event(heard(&format!("Eva, {command}")), now);
            assert_eq!(result, Some(json!({"stop":true})), "{command}");
            assert_eq!(s.phase, Phase::Listening(now));
        }
        let mut s = Session::new(now);
        s.event(heard("Eva, acercate y reíte"), now);
        let laugh = s.frame(now + Duration::from_millis(360));
        assert!(laugh.depth > 0.5 && laugh.smile > 0.9 && laugh.mouth_open > 0.9);
        assert!(s.frame(now + Duration::from_millis(550)).mouth_open < 0.1);
        s.frame(now + SILENCE);
        s.event(heard("Eva"), now + SILENCE);
        assert_eq!(s.frame(now + SILENCE).depth, 0.);
    }

    #[test]
    fn short_commands_change_the_pose_without_asking_the_model() {
        let start = Instant::now();
        let pose = |command: &str| {
            let mut session = Session::new(start);
            session.event(heard("Eva"), start);
            assert!(session.event(heard(command), start).is_none(), "{command}");
            assert_eq!(session.phase, Phase::Listening(start));
            session.frame(start + Duration::from_millis(400))
        };
        for command in ["girar", "girá", "girate", "gira the"] {
            assert!(pose(command).yaw > 0.7);
        }
        assert!(pose("girar a la izquierda").yaw < -0.7);
        assert!(pose("perfil").yaw > 1.3);
        assert!(pose("perfil izquierdo").yaw < -1.3);
        let doubt = pose("duda");
        assert!(doubt.asymmetry > 0.8 && doubt.roll < -0.2);
        for command in ["sorpresa", "sopresa", "hache cara de sorpresa"] {
            let surprise = pose(command);
            assert!(surprise.lids > 0.7 && surprise.mouth_open > 0.6);
        }
        let mut session = Session::new(start);
        let result = session
            .event(heard("Eva, qué significa duda"), start)
            .unwrap();
        assert_eq!(result["ask"], "qué significa duda");
    }

    #[test]
    fn gesture_commands_are_atomic_and_do_not_swallow_questions() {
        let now = Instant::now();
        let mut s = Session::new(now);
        s.event(heard("Eva, sonreí un poquito"), now);
        let later = now + Duration::from_millis(400);
        assert_eq!(s.frame(later).smile, 0.5);
        s.event(heard("no sonrías"), later);
        assert_eq!(s.frame(later).smile, 0.);
        let result = s
            .event(heard("acercate y explicame qué es la luna"), later)
            .unwrap();
        assert!(result.get("ask").is_some());
        assert_eq!(s.frame(later).depth, 0.);
    }

    #[test]
    fn speech_with_expression_retains_lip_sync() {
        let now = Instant::now();
        let mut s = Session::new(now);
        s.event(heard("Eva, hola"), now);
        let turn = Some(s.turn);
        s.event(
            Event {
                turn,
                speech: Some("¡Hola!".into()),
                ..Default::default()
            },
            now,
        );
        s.event(
            Event {
                turn,
                lips: Some([0.6, 0.4, 0.15]),
                ..Default::default()
            },
            now,
        );
        let frame = s.frame(now);
        assert!(frame.smile > 0.3 && frame.brow > 0.2);
        assert_eq!((frame.mouth_open, frame.mouth_width), (0.6, 0.4));
    }

    #[test]
    fn wake_and_fade() {
        let now = Instant::now();
        let mut s = Session::new(now);
        assert!(s.event(heard("lleva"), now).is_none());
        assert_eq!(s.frame(now).visibility, 0.);
        s.event(heard("Eva"), now);
        assert_eq!(
            s.frame(now + SILENCE - Duration::from_millis(1)).visibility,
            1.
        );
        assert_eq!(s.frame(now + SILENCE).visibility, 0.);
    }
    #[test]
    fn interruption_and_followup() {
        let now = Instant::now();
        let mut s = Session::new(now);
        assert_eq!(
            s.event(heard("Eva, qué hora es"), now).unwrap()["ask"],
            "qué hora es"
        );
        let turn = Some(s.turn);
        s.event(
            Event {
                turn,
                speech: Some("No, gracias".into()),
                ..Default::default()
            },
            now,
        );
        assert!(s.frame(now + Duration::from_millis(200)).yaw > 0.15);
        assert!(!negation("Nos vemos"));
        assert!(s.event(heard("pará"), now).is_none());
        assert_eq!(s.phase, Phase::Speaking);
        assert_eq!(s.event(heard("Eva"), now).unwrap()["stop"], true);
        s.event(
            Event {
                turn,
                done: true,
                ..Default::default()
            },
            now,
        );
        assert!(s.event(heard("otra pregunta"), now).is_some());
        s.reset();
        assert_eq!(s.frame(now).visibility, 0.);
    }
}
