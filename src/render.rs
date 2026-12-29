use crate::mask::{MaskMesh, ProjectedPoint};
use tiny_skia::{Color, Paint, PathBuilder, Pixmap, Stroke, Transform};

pub fn draw_frame(
    pixmap: &mut Pixmap,
    mesh: &MaskMesh,
    pts: &[ProjectedPoint],
    pulse: f32,
    visibility: f32,
) {
    pixmap.fill(Color::BLACK);

    if visibility <= 0.01 {
        return;
    }

    let camera_dist = 2.40_f32;
    let mut paint = Paint {
        anti_alias: true,
        ..Default::default()
    };
    let mut stroke = Stroke {
        width: 1.0,
        ..Default::default()
    };

    for &(a, b, is_main) in &mesh.edges {
        if is_main {
            continue;
        }
        let depth = (pts[a].z_cam + pts[b].z_cam) * 0.5;
        let alpha = (((camera_dist + 0.55 - depth) / 1.15).clamp(0.18, 1.0) * pulse * visibility)
            .clamp(0.0, 1.0);
        paint.set_color_rgba8(
            (22.0 * alpha) as u8,
            (130.0 * alpha) as u8,
            (58.0 * alpha) as u8,
            255,
        );

        let mut pb = PathBuilder::new();
        pb.move_to(pts[a].x, pts[a].y);
        pb.line_to(pts[b].x, pts[b].y);
        if let Some(path) = pb.finish() {
            pixmap.stroke_path(&path, &paint, &stroke, Transform::identity(), None);
        }
    }

    stroke.width = 1.6;
    for &(a, b, is_main) in &mesh.edges {
        if !is_main {
            continue;
        }
        let depth = (pts[a].z_cam + pts[b].z_cam) * 0.5;
        let alpha = (((camera_dist + 0.55 - depth) / 1.15).clamp(0.35, 1.0) * pulse * visibility)
            .clamp(0.0, 1.0);
        paint.set_color_rgba8(
            (120.0 * alpha) as u8,
            (255.0 * alpha) as u8,
            (160.0 * alpha) as u8,
            255,
        );

        let mut pb = PathBuilder::new();
        pb.move_to(pts[a].x, pts[a].y);
        pb.line_to(pts[b].x, pts[b].y);
        if let Some(path) = pb.finish() {
            pixmap.stroke_path(&path, &paint, &stroke, Transform::identity(), None);
        }
    }

    for (i, p) in pts.iter().enumerate() {
        let radius = mesh.point_radius(i);
        if radius < 0.5 {
            continue;
        }
        let alpha = (((camera_dist + 0.55 - p.z_cam) / 1.15).clamp(0.28, 1.0) * pulse * visibility)
            .clamp(0.0, 1.0);
        paint.set_color_rgba8(
            (215.0 * alpha) as u8,
            (255.0 * alpha) as u8,
            (225.0 * alpha) as u8,
            255,
        );
        let mut pb = PathBuilder::new();
        pb.push_circle(p.x, p.y, radius);
        if let Some(path) = pb.finish() {
            pixmap.fill_path(
                &path,
                &paint,
                tiny_skia::FillRule::Winding,
                Transform::identity(),
                None,
            );
        }
    }
}
