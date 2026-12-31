use crate::ipc::AvatarState;
use std::collections::BTreeMap;

#[derive(Clone, Copy)]
pub struct Vec3 {
    pub x: f32,
    pub y: f32,
    pub z: f32,
}

#[derive(Clone, Copy, Default)]
pub struct ProjectedPoint {
    pub x: f32,
    pub y: f32,
    pub z_cam: f32,
}

pub struct MaskMesh {
    base_verts: Vec<Vec3>,
    work_verts: Vec<Vec3>,
    mirror: Vec<usize>,
    pub pupils: [f32; 2],
    pub camera_dist: f32,
    pub yaw: f32,
    pub edges: Vec<(usize, usize, bool)>,
}

impl MaskMesh {
    pub fn new() -> Self {
        let half_verts: Vec<Vec3> = vec![
            Vec3 {
                x: 0.00,
                y: -0.17,
                z: 0.56,
            },
            Vec3 {
                x: 0.00,
                y: -0.25,
                z: 0.34,
            },
            Vec3 {
                x: 0.00,
                y: -0.29,
                z: 0.17,
            },
            Vec3 {
                x: 0.00,
                y: -0.41,
                z: -0.02,
            },
            Vec3 {
                x: 0.00,
                y: -0.29,
                z: -0.10,
            },
            Vec3 {
                x: 0.00,
                y: -0.28,
                z: -0.215,
            },
            Vec3 {
                x: 0.00,
                y: -0.26,
                z: -0.23,
            },
            Vec3 {
                x: 0.00,
                y: -0.27,
                z: -0.254,
            },
            Vec3 {
                x: 0.00,
                y: -0.29,
                z: -0.45,
            },
            Vec3 {
                x: 0.00,
                y: -0.21,
                z: -0.60,
            },
            Vec3 {
                x: 0.16,
                y: -0.19,
                z: 0.52,
            },
            Vec3 {
                x: 0.13,
                y: -0.25,
                z: 0.32,
            },
            Vec3 {
                x: 0.25,
                y: -0.22,
                z: 0.35,
            },
            Vec3 {
                x: 0.35,
                y: -0.15,
                z: 0.27,
            },
            Vec3 {
                x: 0.10,
                y: -0.23,
                z: 0.16,
            },
            Vec3 {
                x: 0.21,
                y: -0.21,
                z: 0.21,
            },
            Vec3 {
                x: 0.31,
                y: -0.15,
                z: 0.16,
            },
            Vec3 {
                x: 0.21,
                y: -0.23,
                z: 0.10,
            },
            Vec3 {
                x: 0.09,
                y: -0.31,
                z: -0.03,
            },
            Vec3 {
                x: 0.25,
                y: -0.25,
                z: -0.01,
            },
            Vec3 {
                x: 0.17,
                y: -0.25,
                z: -0.220,
            },
            Vec3 {
                x: 0.30,
                y: -0.19,
                z: -0.17,
            },
            Vec3 {
                x: 0.16,
                y: -0.24,
                z: -0.29,
            },
            Vec3 {
                x: 0.17,
                y: -0.22,
                z: -0.44,
            },
            Vec3 {
                x: 0.32,
                y: -0.07,
                z: 0.46,
            },
            Vec3 {
                x: 0.41,
                y: -0.03,
                z: 0.26,
            },
            Vec3 {
                x: 0.42,
                y: -0.04,
                z: 0.03,
            },
            Vec3 {
                x: 0.37,
                y: -0.05,
                z: -0.19,
            },
            Vec3 {
                x: 0.27,
                y: -0.08,
                z: -0.40,
            },
            Vec3 {
                x: 0.12,
                y: -0.11,
                z: -0.55,
            },
            // Contorno interior: labios en reposo, a mitad de camino a la comisura.
            Vec3 {
                x: 0.083,
                y: -0.285,
                z: -0.210,
            },
            Vec3 {
                x: 0.083,
                y: -0.280,
                z: -0.226,
            },
            // Ceja interior, arco y extremo. El punto 35 es la pupila.
            Vec3 {
                x: 0.079,
                y: -0.235,
                z: 0.255,
            },
            Vec3 {
                x: 0.201,
                y: -0.224,
                z: 0.307,
            },
            Vec3 {
                x: 0.332,
                y: -0.161,
                z: 0.252,
            },
            Vec3 {
                x: 0.207,
                y: -0.23,
                z: 0.156,
            },
        ];

        let half_edges: &[(usize, usize, bool)] = &[
            (0, 10, true),
            (10, 24, true),
            (24, 25, true),
            (25, 26, true),
            (26, 27, true),
            (27, 28, true),
            (28, 29, true),
            (29, 9, true),
            (1, 11, true),
            (11, 12, true),
            (12, 13, true),
            (1, 2, true),
            (2, 3, true),
            (3, 4, true),
            (3, 18, true),
            (4, 18, true),
            (2, 18, true),
            (20, 21, true),
            (21, 22, true),
            (22, 7, true),
            (0, 1, false),
            (4, 5, false),
            (7, 8, false),
            (8, 9, false),
            (1, 10, false),
            (10, 11, false),
            (10, 12, false),
            (12, 24, false),
            (13, 24, false),
            (13, 25, false),
            (2, 14, false),
            (11, 14, false),
            (11, 15, false),
            (12, 15, false),
            (13, 15, false),
            (13, 16, false),
            (16, 25, false),
            (14, 18, false),
            (17, 18, false),
            (17, 19, false),
            (16, 19, false),
            (19, 25, false),
            (19, 26, false),
            (18, 19, false),
            (18, 20, false),
            (19, 20, false),
            (19, 21, false),
            (21, 26, false),
            (21, 27, false),
            (6, 22, false),
            (8, 22, false),
            (8, 23, false),
            (22, 23, false),
            (21, 23, false),
            (23, 27, false),
            (23, 28, false),
            (23, 29, false),
            (9, 23, false),
        ];

        let mut verts = half_verts.clone();
        let mut mirror_map = Vec::with_capacity(half_verts.len());

        for (i, v) in half_verts.iter().enumerate() {
            if v.x.abs() < 1e-6 {
                mirror_map.push(i);
            } else {
                let idx = verts.len();
                verts.push(Vec3 {
                    x: -v.x,
                    y: v.y,
                    z: v.z,
                });
                mirror_map.push(idx);
            }
        }

        let mut edge_map: BTreeMap<(usize, usize), bool> = BTreeMap::new();
        for &(a, b, is_main) in half_edges {
            let k1 = (a.min(b), a.max(b));
            edge_map
                .entry(k1)
                .and_modify(|m| *m = *m || is_main)
                .or_insert(is_main);

            let ma = mirror_map[a];
            let mb = mirror_map[b];
            let k2 = (ma.min(mb), ma.max(mb));
            edge_map
                .entry(k2)
                .and_modify(|m| *m = *m || is_main)
                .or_insert(is_main);
        }

        let edges = edge_map.into_iter().map(|((a, b), m)| (a, b, m)).collect();
        let work_verts = verts.clone();

        Self {
            base_verts: verts,
            work_verts,
            mirror: mirror_map,
            pupils: [4.0; 2],
            camera_dist: 2.4,
            yaw: 0.,
            edges,
        }
    }

    pub fn side_index(&self, side: usize, index: usize) -> usize {
        if side == 0 {
            index
        } else {
            self.mirror[index]
        }
    }

    pub fn update_and_project(
        &mut self,
        width: f32,
        height: f32,
        pose: &AvatarState,
    ) -> [ProjectedPoint; 62] {
        let AvatarState {
            yaw,
            pitch,
            roll,
            mouth_open,
            mouth_width,
            smile,
            visibility,
            offset_y,
            ..
        } = *pose;
        // Las coordenadas Y negativas están más cerca de la cámara.
        let camera_dist = 2.40 + (1.0 - visibility) * 1.40 - pose.depth * 0.45;
        self.camera_dist = camera_dist;
        self.yaw = yaw;
        let fov = width.min(height) * 1.12;
        let (cy, sy) = (yaw.cos(), yaw.sin());
        let (cx, sx) = (pitch.cos(), pitch.sin());
        let (cz, sz) = (roll.cos(), roll.sin());

        self.work_verts.copy_from_slice(&self.base_verts);

        // Índices de la media cara. El vértice 6 es la línea entre ambos labios.
        let face = &mut self.work_verts;
        // Ambos párpados se encuentran sobre la línea de las comisuras del ojo.
        for (eye, side) in [1.0, -1.0].into_iter().enumerate() {
            let blink = pose.blink.max(pose.wink * side);
            let index = |i: usize| if side > 0.0 { i } else { self.mirror[i] };
            let mid = (face[index(14)].z + face[index(16)].z) * 0.5;
            let aperture = (1.0 + pose.lids * 0.45 - pose.smile * 0.17) * (1.0 - blink);
            self.pupils[eye] = (fov * 0.024 / (camera_dist - 0.23)) * aperture.min(1.);
            for i in [15, 17] {
                let lid = &mut face[index(i)];
                lid.z = mid + (lid.z - mid) * aperture;
                lid.y = -0.20 + (lid.y + 0.20) * (1.0 - blink);
            }
            let pupil = &mut face[index(35)];
            pupil.x += pose.gaze_x * 0.055 * (1.0 - blink);
            pupil.y += side * pose.gaze_x * 0.02;
            pupil.z = mid + pose.gaze_y * 0.021 * aperture;
            face[index(19)].z += pose.smile * 0.044;
            face[index(21)].z += pose.smile * 0.046;
            let asym = side * pose.asymmetry;
            face[index(32)].z += pose.brow * 0.093 + asym * 0.045;
            face[index(32)].x -= pose.brow.min(0.0).abs() * 0.034;
            face[index(33)].z += pose.brow * 0.059 + asym * 0.065;
            face[index(34)].z += pose.brow * 0.016 + asym * 0.028;
            face[index(20)].z -= pose.tension * 0.041;
            face[index(20)].x *= 1.0 - pose.tension * 0.14;
        }
        // La tensión se libera al abrir los labios, sin afectar la mandíbula.
        face[5].z -= pose.tension * 0.009;
        face[6].z += pose.tension * 0.005;
        face[5].z += mouth_open * 0.020;
        face[6].z -= mouth_open * 0.089;
        face[7].z -= mouth_open * 0.100;
        face[7].y += mouth_open * 0.020;
        face[8].z -= mouth_open * 0.053;
        face[9].z -= mouth_open * 0.053;
        for corner in [20, self.mirror[20]] {
            face[corner].z += smile * 0.069 - mouth_open * 0.018;
            face[corner].x *= 1.0 + smile * 0.085 + mouth_width * 0.19 - mouth_open * 0.09;
        }
        for i in [30, 31] {
            for lip in [i, self.mirror[i]] {
                face[lip].z += smile * 0.015;
                face[lip].z += mouth_open * if i == 30 { 0.013 } else { -0.071 };
                face[lip].x *= 1.0 + mouth_width * 0.16 - mouth_open * 0.1;
            }
        }
        for jaw in [22, 23] {
            face[jaw].z -= mouth_open * 0.045;
            face[self.mirror[jaw]].z -= mouth_open * 0.045;
        }

        let center_y = height * 0.5 + offset_y * (height * 0.16);
        let center_x = width * 0.5 + pose.offset_x * width * 0.22;

        // 36 vértices de base y 26 reflejados, sin asignaciones por cuadro.
        let mut points = std::array::from_fn(|index| {
            let v = self.work_verts[index];
            // Roll (eje Z pantalla / Y local frontal)
            let xr = v.x * cz - v.z * sz;
            let zr = v.x * sz + v.z * cz;
            let yr = v.y;

            // Yaw
            let x1 = xr * cy - yr * sy;
            let y1 = xr * sy + yr * cy;
            let z1 = zr;

            // Pitch
            let y2 = y1 * cx - z1 * sx;
            let z2 = y1 * sx + z1 * cx;

            let z_cam = (camera_dist + y2).max(0.2);
            let scale = fov / z_cam;

            ProjectedPoint {
                x: center_x + x1 * scale,
                y: center_y - z2 * scale,
                z_cam,
            }
        });
        // Al combinar acercamiento, inclinación y desplazamiento, conservar el mentón en cuadro.
        if pose.depth > 0. || pose.offset_x != 0. || offset_y != 0. {
            let (mut left, mut right, mut top, mut bottom) = (0_f32, 0_f32, 0_f32, 0_f32);
            for point in &points {
                left = left.max(5. - point.x);
                right = right.max(point.x - width + 5.);
                top = top.max(5. - point.y);
                bottom = bottom.max(point.y - height + 5.);
            }
            for point in &mut points {
                point.x += left - right;
                point.y += top - bottom;
            }
        }
        points
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wink_closes_only_one_eye_and_depth_preserves_visibility() {
        let mut mesh = MaskMesh::new();
        let rest = mesh.update_and_project(640., 640., &AvatarState::default());
        let close = mesh.update_and_project(
            640.,
            640.,
            &AvatarState {
                wink: 1.,
                depth: 0.65,
                offset_x: 0.6,
                ..Default::default()
            },
        );
        assert_eq!(mesh.pupils[0], 0.);
        assert!(mesh.pupils[1] > 0.);
        assert_eq!(close[15].y, close[17].y);
        assert!(close[mesh.mirror[15]].y < close[mesh.mirror[17]].y);
        assert!(close[3].x > rest[3].x);
        assert!(close[3].z_cam < close[25].z_cam);
        assert!(close[9].y - close[0].y > rest[9].y - rest[0].y);
    }

    #[test]
    fn eyes_blink_and_look_without_moving_lips() {
        let mut mesh = MaskMesh::new();
        let rest = mesh.update_and_project(800., 600., &AvatarState::default());
        let glance = mesh.update_and_project(
            800.,
            600.,
            &AvatarState {
                gaze_x: 0.9,
                asymmetry: 0.8,
                ..Default::default()
            },
        );
        for i in [35, mesh.mirror[35]] {
            assert!(glance[i].x > rest[i].x);
        }
        assert!(glance[33].y < rest[33].y);
        assert!(glance[mesh.mirror[33]].y > rest[mesh.mirror[33]].y);
        let blink = mesh.update_and_project(
            800.,
            600.,
            &AvatarState {
                blink: 1.,
                ..Default::default()
            },
        );
        assert!((blink[15].y - blink[17].y).abs() < 0.01);
        assert_eq!(blink[7].y, rest[7].y);
    }

    #[test]
    fn lips_move_independently_and_return_to_rest() {
        let mut mesh = MaskMesh::new();
        let mut pose = |open, width, smile| {
            mesh.update_and_project(
                800.,
                600.,
                &AvatarState {
                    mouth_open: open,
                    mouth_width: width,
                    smile,
                    ..Default::default()
                },
            )
        };
        let rest = pose(0., 0., 0.);
        let open = pose(1., 0., 0.);
        let wide = pose(0., 1., 0.);
        let smile = pose(0., 0., 1.);
        let closed = pose(0., 0., 0.);
        assert!(open[5].y < rest[5].y && open[7].y > rest[7].y);
        for i in [20, mesh.mirror[20]] {
            assert!((wide[i].x - 400.).abs() > (rest[i].x - 400.).abs());
            assert!(smile[i].y < rest[i].y);
            assert_eq!(closed[i].x, rest[i].x);
        }
        assert!(open[6].y - open[5].y > rest[6].y - rest[5].y + 15.);
        assert!(open[31].y - open[30].y > rest[31].y - rest[30].y + 10.);
        assert_eq!(closed[7].y, rest[7].y);
        assert_eq!(open[14].y, rest[14].y);
    }
}
