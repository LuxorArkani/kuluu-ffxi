//! Walks the player over the real terrain of West Ronfaure (zone 100) and
//! makes sure that the ground always stops the fall. Skips without a retail
//! DAT install.

use bevy::math::Vec2;
use kuluu::view_native::walker::{obstacles::ObstacleSet, step, Walker};
use kuluu_render::dat_mzb::{build_collision_geometry, load_mzb_placed, MzbCollisionGeometry};

const ZONE: u16 = 100;
const SPEED_YPS: f32 = 5.0;
const HZ: f32 = 60.0;
const DIRECTIONS: usize = 8;
const WALK_TICKS: usize = 480;

/// The steep banks where a live walk went through the ground, in ffxi x and y.
const BANKS_FROM: (f32, f32) = (-150.0, 110.0);
const START_SPACING: f32 = 6.0;
const STARTS_PER_SIDE: usize = 15;

/// Above all the floors of the zone.
const SKY_Y: f32 = 1000.0;

/// How far the feet can be below the lowest surface near them. A body on a
/// steep face has its feet a little below the face on one side.
const BELOW_SLACK: f32 = 1.0;
/// Columns around the feet that the check reads. One column on the line
/// between two triangles can have no hit.
const RING: [(f32, f32); 5] = [(0.0, 0.0), (0.1, 0.0), (-0.1, 0.0), (0.0, 0.1), (0.0, -0.1)];

fn ronfaure() -> Option<MzbCollisionGeometry> {
    let root = ffxi_dat::archive::open_test_install()?;
    bevy::tasks::AsyncComputeTaskPool::get_or_init(bevy::tasks::TaskPool::new);
    let file_id = ffxi_dat::zone_dat::effective_zone_dat_file_id(Some(ZONE), None)
        .expect("zone 100 -> mzb file id");
    let (submeshes, instances) = load_mzb_placed(&root, file_id, None).expect("load zone 100 MZB");
    Some(MzbCollisionGeometry::from_block(build_collision_geometry(
        &submeshes,
        &instances,
        Some(file_id),
    )))
}

fn lowest_surface(geom: &MzbCollisionGeometry, xz: Vec2) -> f32 {
    RING.iter()
        .flat_map(|&(x, z)| geom.ground_raycast_all(xz + Vec2::new(x, z)))
        .map(|(height, _)| height)
        .fold(f32::INFINITY, f32::min)
}

#[test]
fn a_walk_over_the_steep_banks_never_goes_below_the_ground() {
    let Some(geom) = ronfaure() else {
        return;
    };
    let obstacles = ObstacleSet::default();
    let dt = 1.0 / HZ;
    for start in 0..STARTS_PER_SIDE * STARTS_PER_SIDE {
        let x0 = BANKS_FROM.0 + (start % STARTS_PER_SIDE) as f32 * START_SPACING;
        let y0 = BANKS_FROM.1 + (start / STARTS_PER_SIDE) as f32 * START_SPACING;
        let Some(height) = geom.ground_raycast(Vec2::new(x0, -y0), SKY_Y) else {
            continue;
        };
        for k in 0..DIRECTIONS {
            let angle = k as f32 * std::f32::consts::TAU / DIRECTIONS as f32;
            let (dx, dy) = (angle.cos() * SPEED_YPS * dt, angle.sin() * SPEED_YPS * dt);
            let mut walker = Walker::default();
            let (mut x, mut y, mut z) = (x0, y0, -height);
            for tick in 0..WALK_TICKS {
                let moved = step(
                    &geom,
                    &obstacles,
                    &mut walker,
                    x,
                    y,
                    z,
                    dx,
                    dy,
                    SPEED_YPS,
                    dt,
                    false,
                    true,
                );
                x += moved.dx;
                y += moved.dy;
                z = moved.feet_z;
                let lowest = lowest_surface(&geom, Vec2::new(x, -y));
                assert!(
                    -z >= lowest - BELOW_SLACK,
                    "from ({x0}, {y0}) direction {k} tick {tick}: the feet are at \
                     ({x:.2}, {y:.2}, {z:.2}) and the lowest surface is at {lowest:.2}"
                );
            }
        }
    }
}
