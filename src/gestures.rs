//! Órdenes breves y animación local. Una frase ambigua queda para la conversación.
use crate::ipc::AvatarState;
use std::time::Instant;

#[derive(Clone, Copy, Default)]
enum Expression {
    #[default]
    Rest,
    Smile,
    Laugh,
    Doubt,
    Surprise,
    Wink(f32),
    Nod,
    Shake,
}

#[derive(Clone, Copy, Default)]
struct Posture {
    gaze: f32,
    yaw: f32,
    x: f32,
    y: f32,
    depth: f32,
}

#[derive(Clone, Copy, Default)]
pub struct Gestures {
    posture: Posture,
    expression: Expression,
    started: Option<Instant>,
    hold: bool,
    intensity: f32,
}

fn smooth(value: f32) -> f32 {
    let x = value.clamp(0., 1.);
    x * x * (3. - 2. * x)
}

pub fn blink(time: f32) -> f32 {
    // Una secuencia irregular, con cierre más rápido que la reapertura.
    let phase = time % 13.;
    for start in [2.2, 5.9, 8.6, 12.1] {
        let t = phase - start;
        if (0.0..0.19).contains(&t) {
            return smooth(t / 0.07) * smooth((0.19 - t) / 0.12);
        }
    }
    0.
}

fn normalize(text: &str) -> String {
    text.to_lowercase()
        .chars()
        .map(|c| match c {
            'á' => 'a',
            'é' => 'e',
            'í' => 'i',
            'ó' => 'o',
            'ú' => 'u',
            c if c.is_alphanumeric() => c,
            _ => ' ',
        })
        .collect::<String>()
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
}

impl Gestures {
    pub fn command(&mut self, text: &str, now: Instant) -> bool {
        let normalized = normalize(text);
        let request = normalized.strip_prefix("por favor ").unwrap_or(&normalized);
        let request = request.strip_suffix(" por favor").unwrap_or(request);
        let request = if request == "acercate y irrite" {
            "acercate y reite"
        } else {
            request
        };
        // Confirmar el conjunto completo antes de aplicar cualquier cambio.
        let mut next = *self;
        for part in request.split(" y ") {
            if !next.apply(part, now) {
                return false;
            }
        }
        *self = next;
        true
    }

    fn apply(&mut self, part: &str, now: Instant) -> bool {
        let p = &mut self.posture;
        let action = part
            .trim_end_matches(" un poquito")
            .trim_end_matches(" un poco");
        let amount = if action == part { 1. } else { 0.5 };
        // Variantes de voseo transcritas por Vosk español, solo como órdenes completas.
        let action = match action {
            "guiñaba un ojo" => "guiña un ojo",
            "bonete de perfil" | "perfil" | "gira de perfil" | "girate de perfil"
            | "girar de perfil" | "girar perfil" => "ponete de perfil",
            "perfil izquierdo" => "perfil a la izquierda",
            "perfil derecho" => "perfil a la derecha",
            "gira" | "girar" | "girate" | "gira the" => "gira a la derecha",
            "volvi al centro" => "volve al centro",
            "hache cara de duda" => "hace cara de duda",
            "hache cara de sorpresa" | "sopresa" => "sorpresa",
            other => other,
        };
        let expression = match action {
            "sonrei"
            | "sonrie"
            | "sonreime"
            | "sonreir"
            | "una sonrisa"
            | "mostrame una sonrisa" => Expression::Smile,
            "reite" | "riete" | "rei" | "reir" | "una carcajada" | "largate a reir" => {
                Expression::Laugh
            }
            "guiñame un ojo" | "guiña un ojo" | "guiñame" | "guiña el ojo izquierdo" => {
                Expression::Wink(-1.)
            }
            "guiña el ojo derecho" => Expression::Wink(1.),
            "duda" | "dudar" | "cara de duda" | "hace cara de duda" | "levanta una ceja" => {
                Expression::Doubt
            }
            "sorpresa" | "sorprendete" | "cara de sorpresa" | "hace cara de sorpresa" => {
                Expression::Surprise
            }
            "asenti" | "asiente" | "deci que si con la cabeza" => Expression::Nod,
            "nega con la cabeza" | "deci que no con la cabeza" => Expression::Shake,
            "no sonrias" | "deja de reirte" | "para" | "basta" => Expression::Rest,
            "quedate asi" => {
                if self
                    .started
                    .is_some_and(|t| now.duration_since(t).as_secs_f32() >= 3.)
                {
                    return true;
                }
                self.hold = true;
                return true;
            }
            "volve al centro"
            | "volve a normal"
            | "al centro"
            | "de frente"
            | "volve a la normalidad" => {
                *self = Self::default();
                return true;
            }
            other => {
                match other {
                    "acercate" | "veni mas cerca" => p.depth = (p.depth + 0.65 * amount).min(1.),
                    "alejate" | "anda para atras" => p.depth = (p.depth - 0.65 * amount).max(-1.),
                    "subi" | "move hacia arriba" => p.y = (p.y - 0.65 * amount).max(-1.),
                    "baja" | "move hacia abajo" => p.y = (p.y + 0.65 * amount).min(1.),
                    "mirame" => {
                        p.yaw = 0.;
                        p.gaze = 0.;
                    }
                    "ponete de perfil" | "de perfil" => {
                        p.yaw = 1.4;
                        p.gaze = 0.;
                    }
                    _ => {
                        let (verb, sign) = if let Some(v) = other.strip_suffix(" a la izquierda") {
                            (v, -1.)
                        } else if let Some(v) = other.strip_suffix(" a la derecha") {
                            (v, 1.)
                        } else {
                            return false;
                        };
                        match verb {
                            "mira" => {
                                p.gaze = sign * amount * 0.78;
                                p.yaw = sign * amount * 0.24;
                            }
                            "gira" | "girate" | "girar" => {
                                p.yaw = sign * amount * 0.8;
                                p.gaze = 0.;
                            }
                            "ponete de perfil" | "perfil" | "de perfil" => {
                                p.yaw = sign * 1.4;
                                p.gaze = 0.;
                            }
                            "correte" | "movete" => p.x = sign * amount * 0.95,
                            _ => return false,
                        }
                    }
                }
                return true;
            }
        };
        self.expression = expression;
        self.intensity = amount;
        self.started = Some(now);
        self.hold = false;
        true
    }

    pub fn animate(&self, face: &mut AvatarState, now: Instant, listening: bool) {
        let p = self.posture;
        face.offset_x = p.x;
        face.offset_y = p.y;
        face.depth = p.depth;
        face.yaw += p.yaw;
        face.gaze_x = (face.gaze_x + p.gaze).clamp(-1., 1.);
        if !listening {
            return;
        }
        let Some(started) = self.started else {
            return;
        };
        let time = now.duration_since(started).as_secs_f32();
        let decay = if self.hold {
            1.
        } else {
            smooth((3. - time) / 0.6)
        };
        let strength = smooth(time / 0.2) * decay * self.intensity;
        match self.expression {
            Expression::Rest => {}
            Expression::Smile => {
                face.smile = strength;
                face.brow += 0.22 * strength;
                face.lids = -0.16 * strength;
            }
            Expression::Doubt => {
                face.asymmetry = 0.95 * strength;
                face.brow -= 0.35 * strength;
                face.gaze_x -= 0.4 * strength;
                face.roll -= 0.23 * strength;
                face.tension = 0.48 * strength;
            }
            Expression::Surprise => {
                face.lids = 0.85 * strength;
                face.brow += 0.78 * strength;
                face.mouth_open = 0.72 * strength;
                face.pitch += 0.12 * strength;
            }
            Expression::Wink(side) => {
                if time < 0.7 {
                    face.blink = 0.;
                }
                face.wink = side * smooth(time / 0.13) * smooth((0.62 - time) / 0.2);
                face.smile = 0.78 * strength;
                face.roll = side * 0.10 * strength;
            }
            Expression::Laugh => {
                let mut pulse = 0.;
                for (peak, size) in [(0.36, 1.), (0.72, 0.82), (1.05, 0.54)] {
                    pulse += size * smooth(1. - (time - peak).abs() / 0.20);
                }
                face.smile = strength;
                face.mouth_open = pulse * strength;
                face.lids = -(0.42 + 0.55 * pulse) * strength;
                face.pitch += (0.065 - 0.19 * pulse) * strength;
                face.offset_y -= pulse * 0.11 * strength;
            }
            Expression::Nod | Expression::Shake => {
                let wave = (time * 10.).sin() * smooth((1.28 - time) / 0.5) * strength;
                if matches!(self.expression, Expression::Nod) {
                    face.pitch += 0.24 * wave;
                } else {
                    face.yaw += 0.34 * wave;
                }
            }
        }
    }
}
