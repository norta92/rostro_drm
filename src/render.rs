use crate::mask::{MaskMesh, ProjectedPoint as Point};
use tiny_skia::{Color, Paint, PathBuilder, Pixmap, Stroke, Transform};

fn ink(rgb: [u8; 3], light: f32) -> Paint<'static> {
    let mut paint = Paint::default();
    let [r, g, b] = rgb.map(|c| (f32::from(c) * light) as u8);
    paint.set_color_rgba8(r, g, b, 255);
    paint
}

fn dot(canvas: &mut Pixmap, x: f32, y: f32, radius: f32, paint: &Paint) {
    if let Some(path) = PathBuilder::from_circle(x, y, radius) {
        canvas.fill_path(
            &path,
            paint,
            tiny_skia::FillRule::Winding,
            Transform::identity(),
            None,
        );
    }
}

// La curva pasa por el vértice intermedio animado en t = 0.5.
fn arc(path: &mut PathBuilder, a: Point, mid: Point, b: Point) {
    path.move_to(a.x, a.y);
    path.quad_to(
        2. * mid.x - (a.x + b.x) * 0.5,
        2. * mid.y - (a.y + b.y) * 0.5,
        b.x,
        b.y,
    );
}

fn trace(canvas: &mut Pixmap, path: PathBuilder, paint: &Paint, width: f32) {
    if let Some(path) = path.finish() {
        let stroke = Stroke {
            width,
            ..Stroke::default()
        };
        canvas.stroke_path(&path, paint, &stroke, Transform::identity(), None);
    }
}

pub fn draw_frame(
    pixmap: &mut Pixmap,
    mesh: &MaskMesh,
    pts: &[Point],
    pulse: f32,
    visibility: f32,
) {
    pixmap.fill(Color::BLACK);
    if visibility <= 0.01 {
        return;
    }

    let light = pulse * visibility;
    let unit = (pixmap.width().min(pixmap.height()) as f32 / 640.).clamp(0.7, 2.5);
    let depth = |p: Point| (0.62 + (mesh.camera_dist - p.z_cam) * 0.94).clamp(0.14, 1.);
    // Agrupar por intensidad evita crear un trazado por cada arista de la malla.
    let mut lines: [[PathBuilder; 4]; 2] =
        std::array::from_fn(|_| std::array::from_fn(|_| PathBuilder::new()));
    for &(a, b, main) in &mesh.edges {
        let start = pts[a];
        let end = pts[b];
        let shade = (depth(start) + depth(end)) * 0.5;
        let path = &mut lines[usize::from(main)][(shade * 3.).round() as usize];
        path.move_to(start.x, start.y);
        path.line_to(end.x, end.y);
    }
    for (row, color) in lines.into_iter().zip([[26, 114, 81], [92, 222, 158]]) {
        for (path, shade) in row.into_iter().zip([0.16, 0.36, 0.67, 1.0]) {
            trace(pixmap, path, &ink(color, light * shade), 1.);
        }
    }

    for side in 0..2 {
        let p = |i| pts[mesh.side_index(side, i)];
        let angle = if side == 0 { mesh.yaw } else { -mesh.yaw };
        let strength = light * (1. - (angle - 0.54) * 2.7).clamp(0., 1.);
        if strength <= 0.01 {
            continue;
        }
        let mut lips = PathBuilder::new();
        arc(&mut lips, p(5), p(30), p(20));
        arc(&mut lips, p(6), p(31), p(20));
        trace(pixmap, lips, &ink([156, 255, 198], strength), 2.4 * unit);
        let mut brow = PathBuilder::new();
        arc(&mut brow, p(32), p(33), p(34));
        trace(pixmap, brow, &ink([117, 255, 187], strength), 3.1 * unit);
        let mut lids = PathBuilder::new();
        arc(&mut lids, p(14), p(15), p(16));
        arc(&mut lids, p(14), p(17), p(16));
        trace(pixmap, lids, &ink([151, 255, 210], strength), 2.1 * unit);

        let pupil = p(35);
        let radius = mesh.pupils[side];
        if radius >= 0.6 {
            dot(
                pixmap,
                pupil.x,
                pupil.y,
                radius,
                &ink([58, 236, 174], strength),
            );
            dot(
                pixmap,
                pupil.x,
                pupil.y,
                radius * 0.58,
                &ink([4, 42, 35], strength),
            );
            dot(
                pixmap,
                pupil.x - radius * 0.28,
                pupil.y - radius * 0.33,
                radius * 0.23,
                &ink([238, 255, 251], strength),
            );
        }
        for i in [10, 13, 18, 19, 20, 21, 23, 24, 25, 26, 27, 28, 29] {
            let v = p(i);
            dot(
                pixmap,
                v.x,
                v.y,
                1.65 * unit,
                &ink([156, 255, 210], light * depth(v)),
            );
        }
    }
}
