//! How a terrain's materials meet, against a recording (recorded_borders.txt, whose head says what its lines are).

use super::*;

const SIZE: [usize; 2] = [1600, 900];

/// Three materials side by side on bumpy ground: the nearest vertex's shows but for a narrow band where they mix. With Roblox's own
/// surface and r-object's rule 89 % of the points come within 8 levels, 14 levels off on average (RMS); with the nearest vertex alone
/// 84 % and 22, with the plain mean of the three 6 % and 46.
#[test]
fn three_materials_meet_as_recorded() {
	let studio = Studio::without_an_install("terrain-borders");
	let materials = [("Sand", 1296, [255, 0, 0]), ("Mud", 1344, [0, 255, 0]), ("Ground", 1360, [0, 0, 255])];
	let mut voxels = Voxels::default();
	voxels.slots.extend(materials.iter().zip(SLOT..).map(|(&(_, base, color), slot)| SlotEntry { slot, base, color, cleared: false, variant: "Plain".into() }));
	let mut points: Vec<[i32; 5]> = Vec::new();
	for line in include_str!("recorded_borders.txt").lines() {
		let words: Vec<&str> = line.split_whitespace().collect();
		let number = |index: usize| words[index].parse::<i32>().expect("a number");
		match words[0] {
			"cell" => {
				let slot = SLOT + materials.iter().position(|(name, ..)| *name == words[4]).expect("a material") as u8;
				voxels.set(IVec3::new(number(1), number(2), number(3)), Cell { slot, solid: ((number(5) * 255 + 128) / 256) as u8, liquid: 0 });
			}
			"point" => points.push([1, 2, 3, 4, 5].map(number)),
			_ => {}
		}
	}
	let variants = materials.iter().map(|&(_, base, _)| variant("Plain", base)).collect();
	let scene = place(&voxels, &[], &[], variants, |environment| environment.ambient = Vec3::splat(200.0 / 255.0));
	let camera = CameraSpec::LookAt { eye: [28.0, 62.0, 78.0], target: [28.0, 6.0, 30.0], fov: 40.0 };
	let (near, rms) = beside(&studio, &scene, camera, &points, 8);
	assert!(points.len() == 366 && near * 100 >= points.len() * 87 && rms < 16.0, "{near} of {} points within 8 levels, {rms:.1} off on average", points.len());
}

/// How many of the recorded `points` a picture of the scene comes within `levels` of, and how far it is off on average (RMS)
fn beside(studio: &Studio, scene: &Scene, camera: CameraSpec, points: &[[i32; 5]], levels: i32) -> (usize, f64) {
	let request = ViewRequest { width: SIZE[0] as u32, height: SIZE[1] as u32, camera, background: Background::Color([0.0; 3]), bloom: false, ..Default::default() };
	let (images, _) = studio.renderer.render(scene, std::slice::from_ref(&request)).unwrap();
	let off: Vec<i32> = points
		.iter()
		.flat_map(|&[x, y, r, g, b]| {
			let pixel = 4 * (y as usize * SIZE[0] + x as usize);
			[r, g, b].into_iter().zip(&images[0].rgba[pixel..pixel + 3]).map(|(recorded, &drawn)| (recorded - i32::from(drawn)).abs())
		})
		.collect();
	let near = off.as_chunks::<3>().0.iter().filter(|point| point.iter().all(|&off| off <= levels)).count();
	(near, (off.iter().map(|&off| f64::from(off * off)).sum::<f64>() / off.len() as f64).sqrt())
}

/// Two colours without maps on level ground mix along a straight ramp, a tenth of the way to either side, as they are stored. The rule itself comes
/// within 2 levels of all 160 points, 0.6 off on average (RMS); the cube it replaces came within 4 of 54 %, 4.3 off, and in light instead of the
/// stored colours the red and the blue would tell shares 0.13 apart.
#[test]
fn two_flat_materials_mix_along_a_ramp_as_recorded() {
	let studio = Studio::without_an_install("terrain-flat-border");
	let materials = [("Sandstone", 1312, [40, 40, 230]), ("Mud", 1344, [230, 40, 40])];
	let mut voxels = Voxels::default();
	voxels.slots.extend(materials.iter().zip(SLOT..).map(|(&(_, base, color), slot)| SlotEntry { slot, base, color, cleared: false, variant: "Plain".into() }));
	for x in 1..=40 {
		for z in 1..=24 {
			// a straight border, single cells of the second in the first, and patches of four by four
			let first = match z {
				..=8 => x <= 20,
				9..=16 => x % 4 != 0 || z % 4 != 0,
				_ => (x / 4 + z / 4) % 2 == 0,
			};
			for y in -4..0 {
				voxels.set(IVec3::new(x - 21, y, z - 13), Cell { slot: if first { SLOT } else { SLOT + 1 }, solid: 255, liquid: 0 });
			}
		}
	}
	let points: Vec<[i32; 5]> = include_str!("recorded_flat_border.txt").lines().filter_map(|line| line.strip_prefix("point ")).map(|line| line.split_whitespace().map(|word| word.parse().expect("a number")).collect::<Vec<i32>>().try_into().expect("five numbers")).collect();
	let variants = materials.iter().map(|&(_, base, _)| variant("Plain", base)).collect();
	let scene = place(&voxels, &[], &[], variants, |environment| environment.ambient = Vec3::splat(200.0 / 255.0));
	let camera = CameraSpec::CFrame { components: [0.0, 26.0, -32.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, -1.0, 0.0], fov: 40.0, near: None };
	let (near, rms) = beside(&studio, &scene, camera, &points, 6);
	assert!(points.len() == 160 && near * 100 >= points.len() * 95 && rms < 2.5, "{near} of {} points within 6 levels, {rms:.1} off on average", points.len());
}
