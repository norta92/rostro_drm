mod eva;
mod gestures;
mod ipc;
mod mask;
mod render;

use drm::buffer::DrmFourcc;
use drm::control::{connector, Device as ControlDevice};
use drm::Device;
use std::fs::{File, OpenOptions};
use std::os::unix::io::{AsFd, BorrowedFd};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use tiny_skia::Pixmap;

struct Card(File);

impl AsFd for Card {
    fn as_fd(&self) -> BorrowedFd<'_> {
        self.0.as_fd()
    }
}

impl Device for Card {}
impl ControlDevice for Card {}

fn open_drm_card() -> Card {
    for path in ["/dev/dri/card0", "/dev/dri/card1"] {
        if let Ok(file) = OpenOptions::new().read(true).write(true).open(path) {
            eprintln!("[DRM] Abierto {}", path);
            return Card(file);
        }
    }
    panic!("No se pudo abrir /dev/dri/card0 ni /dev/dri/card1.");
}

fn draw_avatar(
    shared_state: &Mutex<ipc::AvatarState>,
    current: &mut ipc::AvatarState,
    mesh: &mut mask::MaskMesh,
    pixmap: &mut Pixmap,
) {
    if let Ok(target) = shared_state.lock() {
        current.follow(&target);
    }
    let pts = mesh.update_and_project(pixmap.width() as f32, pixmap.height() as f32, current);
    render::draw_frame(pixmap, mesh, &pts, current.pulse, current.visibility);
}

fn preview(eva_mode: bool) -> std::io::Result<()> {
    use std::io::Write;
    use std::process::{Command, Stdio};

    let mut player = Command::new("mpv")
        .args([
            "--no-config",
            "--no-terminal",
            "--no-cache",
            "--untimed",
            if eva_mode {
                "--title=Eva · Decí Eva para empezar"
            } else {
                "--title=Rostro · Demo en vivo"
            },
            "--demuxer=rawvideo",
            "--demuxer-rawvideo-w=640",
            "--demuxer-rawvideo-h=640",
            "--demuxer-rawvideo-mp-format=rgba",
            "--demuxer-rawvideo-fps=60",
            "-",
        ])
        .stdin(Stdio::piped())
        .spawn()?;
    let mut pipe = player.stdin.take().unwrap();
    let shared_state = Arc::new(Mutex::new(ipc::AvatarState::default()));
    let mut current = ipc::AvatarState::default();
    if eva_mode {
        current.visibility = 0.;
        eva::screen(Arc::clone(&shared_state));
    } else {
        ipc::spawn_ipc_listener(Arc::clone(&shared_state));
    }
    let mut mesh = mask::MaskMesh::new();
    let mut pixmap = Pixmap::new(640, 640).unwrap();
    pixmap.fill(tiny_skia::Color::BLACK);
    let mut sent_black = false;
    let interval = Duration::from_nanos(1_000_000_000 / 60);
    loop {
        let start = Instant::now();
        let idle = eva_mode
            && current.visibility < 0.001
            && shared_state.lock().is_ok_and(|s| s.visibility == 0.);
        if idle && sent_black {
            if player.try_wait()?.is_some() {
                return Ok(());
            }
            std::thread::sleep(Duration::from_millis(30));
            continue;
        }
        sent_black = idle;
        if !idle {
            draw_avatar(&shared_state, &mut current, &mut mesh, &mut pixmap);
        }
        if let Err(error) = pipe.write_all(pixmap.data()) {
            player.wait()?;
            return if error.kind() == std::io::ErrorKind::BrokenPipe {
                Ok(())
            } else {
                Err(error)
            };
        }
        std::thread::sleep(interval.saturating_sub(start.elapsed()));
    }
}

fn main() {
    let mode = std::env::args().nth(1);
    if matches!(mode.as_deref(), Some("--eva" | "--eva-ventana")) {
        if let Err(error) = eva::run(mode.as_deref() == Some("--eva-ventana")) {
            eprintln!("Eva: {error}");
            std::process::exit(1);
        }
        return;
    }
    if matches!(mode.as_deref(), Some("--ventana" | "--eva-preview")) {
        if let Err(error) = preview(mode.as_deref() == Some("--eva-preview")) {
            eprintln!("Error al abrir la ventana con mpv: {error}");
            std::process::exit(1);
        }
        return;
    }
    let card = open_drm_card();
    let res = card
        .resource_handles()
        .expect("No se pudieron leer los recursos DRM");

    let con_info = res
        .connectors()
        .iter()
        .filter_map(|&c| card.get_connector(c, true).ok())
        .find(|c| c.state() == connector::State::Connected)
        .expect("No hay monitor/TV conectado en DRM");

    let mode = con_info.modes()[0];
    let (width, height) = (mode.size().0 as u32, mode.size().1 as u32);
    eprintln!(
        "[DRM] Modo: {}x{} (doble buffer, control externo)",
        width, height
    );

    let crtc_handle = res
        .crtcs()
        .first()
        .copied()
        .expect("No hay CRTC disponible");

    let mut dbs = [
        card.create_dumb_buffer((width, height), DrmFourcc::Xrgb8888, 32)
            .expect("No se pudo crear dumb buffer 0"),
        card.create_dumb_buffer((width, height), DrmFourcc::Xrgb8888, 32)
            .expect("No se pudo crear dumb buffer 1"),
    ];
    let fbs = [
        card.add_framebuffer(&dbs[0], 24, 32)
            .expect("No se pudo registrar fb 0"),
        card.add_framebuffer(&dbs[1], 24, 32)
            .expect("No se pudo registrar fb 1"),
    ];

    let mut front = 0usize;
    if std::env::args().nth(1).as_deref() == Some("--eva-screen") {
        card.map_dumb_buffer(&mut dbs[front])
            .expect("Pantalla inicial")
            .as_mut()
            .fill(0);
    }
    card.set_crtc(
        crtc_handle,
        Some(fbs[front]),
        (0, 0),
        &[con_info.handle()],
        Some(mode),
    )
    .expect("No se pudo tomar control del CRTC");

    let eva = std::env::args().nth(1).as_deref() == Some("--eva-screen");
    let shared_state = Arc::new(Mutex::new(ipc::AvatarState::default()));
    if eva {
        eva::screen(Arc::clone(&shared_state));
    } else {
        ipc::spawn_ipc_listener(Arc::clone(&shared_state));
    }

    let mut mesh = mask::MaskMesh::new();
    let mut pixmap = Pixmap::new(width, height).expect("No se pudo crear pixmap");
    let frame_time = Duration::from_nanos(1_000_000_000 / 60);

    let mut current = ipc::AvatarState::default();
    if eva {
        current.visibility = 0.0;
    }

    loop {
        let loop_start = Instant::now();
        if eva
            && current.visibility < 0.001
            && shared_state.lock().is_ok_and(|s| s.visibility == 0.0)
        {
            std::thread::sleep(Duration::from_millis(30));
            continue;
        }
        let back = 1 - front;

        draw_avatar(&shared_state, &mut current, &mut mesh, &mut pixmap);

        if let Ok(mut map) = card.map_dumb_buffer(&mut dbs[back]) {
            let src = pixmap.data();
            let dst = map.as_mut();
            for (s, d) in src
                .as_chunks::<4>()
                .0
                .iter()
                .zip(dst.as_chunks_mut::<4>().0.iter_mut())
            {
                d[0] = s[2];
                d[1] = s[1];
                d[2] = s[0];
                d[3] = 255;
            }
        }

        let _ = card.set_crtc(
            crtc_handle,
            Some(fbs[back]),
            (0, 0),
            &[con_info.handle()],
            Some(mode),
        );
        front = back;

        let elapsed = loop_start.elapsed();
        if elapsed < frame_time {
            std::thread::sleep(frame_time - elapsed);
        }
    }
}
