//! The surface types' art, drawn where there is no Roblox install to read theirs from (own_art): made here from what the documentation says of each
//! (reference/engine/enums/SurfaceType): Studs "Adds square studs across the surface", Inlet "Adds square holes across the surface
//! where studs would be", Universal "Adds a checker pattern to the surface using studs and inlets", Glue and Weld "Adds an "X" pattern
//! across the surface". How large, bright and steep the marks are is r-object's own choice.

use r_object_image::{Image, generate_mips};

/// Texels a stud
const STUD: usize = 32;
/// Tiles of 2 x 2 studs under one another, four to a group (Studs, Glue / Weld, Inlet, Universal), as mesh.wgsl reads them: a
/// group's mips take from its neighbours at its two ends alone
const TILES: usize = 16;
/// How far a stud's or a hole's side is from its cell's edge, in texels
const MARGIN: usize = 7;
/// How wide the slope round a stud or a hole is, in texels
const SLOPE: usize = 2;
/// The slope's lean out of the face
const LEAN: f32 = 0.45;

#[derive(Clone, Copy, PartialEq)]
enum Mark {
	Stud,
	Hole,
	Cross,
}

/// A texel of a mark's 1-stud cell: its shade, 128 where the part's own colour shows, and its normal's lean right and up. Each mark
/// averages about 128: a surface type leaves a far part's brightness as it is.
fn texel(mark: Mark, x: usize, y: usize) -> (u8, [f32; 2]) {
	let edge = x.min(y).min(STUD - 1 - x).min(STUD - 1 - y);
	if mark == Mark::Cross {
		let off = (x as i32 - y as i32).abs().min((x as i32 + y as i32 - (STUD as i32 - 1)).abs());
		return (if edge >= 4 && off <= 3 { 106 } else { 134 }, [0.0; 2]);
	}
	let (top, round) = if mark == Mark::Stud { (142, 122) } else { (112, 135) };
	let shade = if edge >= MARGIN { top } else { round };
	if !(MARGIN..MARGIN + SLOPE).contains(&edge) {
		return (shade, [0.0; 2]);
	}
	// a stud's sides lean outward, a hole's inward
	let out = if mark == Mark::Stud { LEAN } else { -LEAN };
	let lean = if edge == x {
		[-out, 0.0]
	} else if edge == STUD - 1 - x {
		[out, 0.0]
	} else if edge == y {
		[0.0, out]
	} else {
		[0.0, -out]
	};
	(shade, lean)
}

/// The shades and the normals (x in alpha, y in green, as mesh.wgsl reads a two-channel normal map).
pub(super) fn images() -> [Image; 2] {
	let (width, height) = (STUD * 2, STUD * 2 * TILES);
	let (mut shades, mut normals) = (Vec::with_capacity(width * height * 4), Vec::with_capacity(width * height * 4));
	for y in 0..height {
		let group = y / (STUD * 2 * 4);
		for x in 0..width {
			let mark = match group {
				0 => Mark::Stud,
				1 => Mark::Cross,
				2 => Mark::Hole,
				_ if (x / STUD + y / STUD).is_multiple_of(2) => Mark::Stud,
				_ => Mark::Hole,
			};
			let (shade, lean) = texel(mark, x % STUD, y % STUD);
			let stored = lean.map(|value| ((value * 0.5 + 0.5) * 255.0).round() as u8);
			shades.extend_from_slice(&[shade, shade, shade, 255]);
			normals.extend_from_slice(&[255, stored[1], 255, stored[0]]);
		}
	}
	[shades, normals].map(|pixels| {
		let mut image = Image::from_rgba8(width as u32, height as u32, pixels);
		generate_mips(&mut image);
		image
	})
}

/// Studio Edit 0.751.0.7511587, surfaces/Inlet-on-cornerwedge, Studs-on-cornerwedge
/// and fuzz-17. Look straight at each slope with our own atlas. The two triangular faces
/// show five centres down the column nearest the apex. A 1.53 by 2 slope
/// has three. Compare the centres with the gaps, in studs above the face centre.
#[test]
fn surface_rows_on_wedge_slopes() {
	use super::docs_parts_tests::{body, look, one};
	use super::documented_tests::Studio;
	use glam::Vec3;
	use rbx_dom_weak::types::Enum;

	let studio = Studio::without_an_install("surface-rows");
	let cube = Vec3::splat(3.0);
	let corner_rows = [1.05, 0.34, -0.38, -1.09, -1.81];
	for (class, size, property, from, right, rows) in [
		("CornerWedgePart", cube, "BackSurface", Vec3::Y + Vec3::Z, 1.0, &corner_rows[..]),
		("CornerWedgePart", cube, "LeftSurface", Vec3::Y - Vec3::X, -1.0, &corner_rows[..]),
		("WedgePart", Vec3::new(2.91, 1.53, 2.0), "FrontSurface", Vec3::new(0.0, 2.0, -1.53), 0.0, &[0.90, 0.18, -0.54][..]),
		("Part", cube, "BackSurface", Vec3::Z, 0.0, &[1.0, 0.0, -1.0][..]),
	] {
		for (surface, sign) in [(3, 1), (4, -1)] {
			let mut model = one(|part| {
				part.class = class;
				part.size = size;
				part.material = 256;
			});
			let part = body(&model);
			model.set(part, property, Enum::from_u32(surface));
			let shot = look(&studio, model, from.normalize());
			let value = |up| sign * shot.at(right, up)[1];
			for pair in rows.windows(2) {
				let gap = value((pair[0] + pair[1]) * 0.5);
				assert!(value(pair[0]).min(value(pair[1])) > gap + 6, "{class} {property} surface {surface} at {pair:?}");
			}
		}
	}
}

/// Studio Edit 0.751.0.7511587, surfaces/Studs-on-ball and Inlet-on-ball. Enlarge the
/// ball to separate the two mappings in our own atlas. In the Back face's cell (22, 22)
/// the two pixels sample (0.35, 0.64) and (0.65, 0.92). Projecting per pixel instead
/// gives (0.10, 0.38) and (0.39, 0.66), exchanging the mark and the gap.
#[test]
fn ball_marks_follow_the_cube_uvs_across_each_triangle() {
	use super::docs_parts_tests::{body, look, one};
	use super::documented_tests::Studio;
	use glam::Vec3;
	use rbx_dom_weak::types::Enum;

	let studio = Studio::without_an_install("ball-surface-uv");
	for (surface, sign) in [(3, 1), (4, -1)] {
		let mut model = one(|part| {
			part.shape = Some(0);
			part.size = Vec3::splat(30.0);
			part.material = 256;
		});
		let part = body(&model);
		model.set(part, "BackSurface", Enum::from_u32(surface));
		let shot = look(&studio, model, Vec3::new(1.0, -1.0, 2.0).normalize());
		let mark = shot.pixel(42, 47)[1];
		let gap = shot.pixel(46, 50)[1];
		assert!(sign * (mark - gap) > 6, "surface {surface}: mark {mark}, gap {gap}");
	}
}

/// The scaled Sphere in Studio Edit 0.751, audit-special-mesh, has two studs across its top
/// and four along it. Enlarge it to separate the mappings. Both points fall in cell (11, 23)
/// of a 15 by 30 top. Universal and Weld take the coordinates that Studs, Inlet and the materials
/// take: on Balls and Sphere SpecialMeshes recorded in Studio 0.751 (studio-automation sim-385b170, ro-surf-1223
/// ballmarks, three views) their marks lie closer to the client's so than projected onto the cube.
/// The image changes colour between the points, independently of the green channel used to see the marks.
#[test]
fn scaled_sphere_marks_use_the_drawn_top_face() {
	use super::docs_parts_tests::{body, look, one};
	use super::documented_tests::Studio;
	use glam::Vec3;
	use rbx_dom_weak::InstanceBuilder;
	use rbx_dom_weak::types::{Enum, Vector3};

	let studio = Studio::without_an_install("sphere-top-marks");
	let mut pixels = vec![[255, 255, 0, 255]; 256 * 256];
	pixels[201 * 256..].fill([0, 255, 255, 255]);
	let image = studio.image("bands.dds", 256, &pixels);
	for (surface, sign) in [(3, 1), (4, -1), (5, 1)] {
		let mut model = one(|part| {
			part.size = Vec3::splat(30.0);
			part.material = 256;
		});
		let part = body(&model);
		model.set(part, "TopSurface", Enum::from_u32(surface));
		model.set(part, "BackSurface", Enum::from_u32(2));
		let mesh = InstanceBuilder::new("SpecialMesh").with_property("MeshType", Enum::from_u32(3)).with_property("Scale", Vector3::new(0.5, 2.0, 1.0));
		if surface == 4 {
			model.child(part, mesh);
			model.child(part, InstanceBuilder::new("SurfaceAppearance").with_property("ColorMap", image.clone()));
		} else {
			model.child(part, mesh.with_property("TextureId", image.clone()));
		}
		let shot = look(&studio, model, Vec3::new(-1.0, 8.0, -2.0).normalize());
		let a = shot.pixel(45, 57);
		let b = shot.pixel(42, 66);
		assert!(a[0] > a[2] + 40 && b[2] > b[0] + 40, "surface {surface}: image {a:?}, {b:?}");
		assert!(sign * (a[1] - b[1]) > 6, "surface {surface}: marks {a:?}, {b:?}");
	}
}
