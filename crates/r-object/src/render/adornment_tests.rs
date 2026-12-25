	use super::*;
	use crate::render::fixture_state::offline_renderer;

	/// A line across a wide view has a narrower fade than one standing upright (line-widths,
	/// audit-adornments). Check the core, partial edge and backdrop on a new pair of axes.
	#[test]
	fn line_handle_edges_follow_the_projected_axis() {
		use crate::render::documented_tests::{Studio, lit};
		use crate::scene::build::{ModelBuilder, PartSpec, cframe};
		use rbx_dom_weak::InstanceBuilder;
		use rbx_dom_weak::types::Color3;

		let studio = Studio::without_an_install("line-edges");
		let request = ViewRequest { width: 320, height: 180, gui_scale: Some(1.5), camera: CameraSpec::LookAt { eye: [0.0, 0.0, 10.0], target: [0.0; 3], fov: 50.0 }, background: Background::Color([0.0; 3]), bloom: false, ..Default::default() };
		for upright in [false, true] {
			let mut model = ModelBuilder::new("Line");
			let target = model.part(&PartSpec { transparency: 1.0, cframe: Affine3A::IDENTITY, ..Default::default() });
			let turn = if upright { Affine3A::from_rotation_x(std::f32::consts::FRAC_PI_2) } else { Affine3A::from_rotation_y(-std::f32::consts::FRAC_PI_2) };
			let at = turn * Affine3A::from_translation(Vec3::Z * 2.0);
			let line = model.child(model.model, InstanceBuilder::new("LineHandleAdornment").with_property("Length", 4.0f32).with_property("Thickness", 4.0f32).with_property("CFrame", cframe(at)).with_property("Color3", Color3::new(1.0, 1.0, 1.0)));
			model.set(line, "Adornee", target);
			let (images, _) = studio.renderer.render(&lit(model, |_| {}), std::slice::from_ref(&request)).unwrap();
			let levels = [0, 1, 2, 3].map(|offset: usize| {
				let (x, y) = if upright { (160 + offset, 90) } else { (160, 90 + offset) };
				images[0].rgba[(y * 320 + x) * 4]
			});
			assert!(levels[0] > 200 && levels[3] < 10, "{levels:?}");
			if upright {
				assert!(levels[1] > 200 && (20..150).contains(&levels[2]), "{levels:?}");
			} else {
				assert!(levels[1] < 10 && levels[2] < 10, "{levels:?}");
			}
		}
	}

	fn upright_line(on_top: bool) -> crate::scene::build::ModelBuilder {
		use crate::scene::build::{ModelBuilder, PartSpec, cframe};
		use rbx_dom_weak::InstanceBuilder;
		use rbx_dom_weak::types::Color3;

		let mut model = ModelBuilder::new("Line");
		let target = model.part(&PartSpec { transparency: 1.0, cframe: Affine3A::IDENTITY, ..Default::default() });
		let upright = Affine3A::from_rotation_x(std::f32::consts::FRAC_PI_2) * Affine3A::from_translation(Vec3::Z * 2.0);
		let line = model.child(model.model, InstanceBuilder::new("LineHandleAdornment").with_property("Length", 4.0f32).with_property("Thickness", 12.0f32).with_property("CFrame", cframe(upright)).with_property("Color3", Color3::new(1.0, 1.0, 1.0)));
		model.set(line, "Adornee", target);
		if on_top {
			model.set(line, "AlwaysOnTop", true);
			model.set(line, "ZIndex", 1i32);
		}
		model
	}

	/// Across an upright line of thickness 12, the pixel 7.5 from the axis is outside
	/// at scale 1 and fully inside at 1.5, even at both horizontal subsamples.
	#[test]
	fn line_handle_scale_is_independent_of_view_height() {
		use crate::render::documented_tests::{Studio, lit};

		let studio = Studio::without_an_install("line-scale");
		let scene = lit(upright_line(false), |_| {});
		for (height, supersample) in [(128, 1), (128, 2), (1620, 1)] {
			for gui_scale in [None, Some(1.0), Some(1.5)] {
				let request = ViewRequest { width: 128, height, gui_scale, supersample, camera: CameraSpec::LookAt { eye: [0.0, 0.0, 10.0], target: [0.0; 3], fov: 50.0 }, background: Background::Color([0.0; 3]), bloom: false, ..Default::default() };
				let (images, _) = studio.renderer.render(&scene, &[request]).unwrap();
				let [core, edge, outside] = [0, 7, 12].map(|x: usize| images[0].rgba[((height as usize / 2) * 128 + 64 + x) * 4]);
				assert!(core > outside, "{height} at {gui_scale:?} x{supersample}");
				assert_eq!(edge, if gui_scale == Some(1.5) { core } else { outside }, "{height} at {gui_scale:?} x{supersample}");
			}
		}
	}

	/// A line that is always on top is drawn over the finished picture, which has fewer pixels than a supersampled view's frame: it is as
	/// wide there as in a view without supersampling.
	#[test]
	fn a_line_over_the_finished_picture_is_as_wide_in_a_supersampled_view() {
		use crate::render::documented_tests::{Studio, lit};

		let studio = Studio::without_an_install("line-on-top-supersampled");
		let scene = lit(upright_line(true), |_| {});
		let [plain, supersampled] = [1, 2].map(|supersample| {
			let request = ViewRequest { width: 128, height: 128, gui_scale: Some(1.5), supersample, camera: CameraSpec::LookAt { eye: [0.0, 0.0, 10.0], target: [0.0; 3], fov: 50.0 }, background: Background::Color([0.0; 3]), bloom: false, ..Default::default() };
			let (images, _) = studio.renderer.render(&scene, &[request]).unwrap();
			images[0].rgba[64 * 128 * 4..65 * 128 * 4].iter().step_by(4).copied().collect::<Vec<u8>>()
		});
		assert!(plain.iter().filter(|&&red| red > 200).count() >= 12, "{plain:?}");
		assert!(plain.iter().zip(&supersampled).all(|(one, other)| one.abs_diff(*other) <= 2), "{plain:?} and supersampled {supersampled:?}");
	}

	/// A picture with a transparent background holds straight alpha, so a see-through handle over it keeps its own colour there.
	#[test]
	fn a_handle_over_a_transparent_background_keeps_its_colour() {
		use crate::render::documented_tests::{Studio, lit};
		use crate::scene::build::{ModelBuilder, PartSpec};
		use rbx_dom_weak::InstanceBuilder;
		use rbx_dom_weak::types::{Color3, Vector3};

		let studio = Studio::without_an_install("adornment-transparent-background");
		for (transparency, alpha) in [(0.0f32, 255u8), (0.5, 128)] {
			let mut model = ModelBuilder::new("Adorned");
			let target = model.part(&PartSpec { transparency: 1.0, ..Default::default() });
			let handle = InstanceBuilder::new("BoxHandleAdornment").with_property("Size", Vector3::new(2.0, 2.0, 0.2)).with_property("Color3", Color3::new(0.2, 0.6, 1.0)).with_property("Transparency", transparency);
			let handle = model.child(model.model, handle.with_property("AlwaysOnTop", true).with_property("ZIndex", 0i32));
			model.set(handle, "Adornee", target);
			let request = ViewRequest { width: 64, height: 64, camera: CameraSpec::LookAt { eye: [0.0, 0.0, 10.0], target: [0.0; 3], fov: 50.0 }, background: Background::Transparent, ..Default::default() };
			let (images, _) = studio.renderer.render(&lit(model, |_| {}), &[request]).unwrap();
			let middle = &images[0].rgba[(32 * 64 + 32) * 4..][..4];
			assert!(middle.iter().zip([51, 153, 255, alpha]).all(|(channel, wanted)| channel.abs_diff(wanted) <= 2), "Transparency {transparency}: {middle:?}");
			assert_eq!(images[0].rgba[..4], [0; 4], "nothing beside it");
		}
	}

	/// The unit tube misses the right plane even at its far side. The last pixel centre
	/// is 7.6 pixels from the projected axis, inside the scaled line's solid radius of 8.25.
	#[test]
	fn line_handle_reaches_into_the_view_past_its_mesh_bounds() {
		use crate::render::documented_tests::{Studio, lit};
		use crate::scene::build::PartSpec;

		let studio = Studio::without_an_install("line-frustum");
		let camera = CameraSpec::LookAt { eye: [-10.36, 0.0, 20.0], target: [-10.36, 0.0, 0.0], fov: 50.0 };
		let view = ViewRequest { width: 128, height: 128, gui_scale: Some(1.5), camera, background: Background::Color([0.0; 3]), bloom: false, ..Default::default() };
		for on_top in [false, true] {
			let mut model = upright_line(on_top);
			// A black wall hides the lower half unless AlwaysOnTop and a nonnegative ZIndex are set.
			model.part(&PartSpec { cframe: Affine3A::from_translation(Vec3::new(-5.18, -1.0, 10.0)), size: Vec3::new(4.0, 2.0, 0.2), color: [0; 3], ..Default::default() });
			let (images, _) = studio.renderer.render(&lit(model, |_| {}), std::slice::from_ref(&view)).unwrap();
			let red = |x: usize, y: usize| images[0].rgba[(y * 128 + x) * 4];
			assert!(red(127, 60) > 200 && red(123, 60) < 10, "right edge, on top {on_top}");
			assert_eq!(red(127, 68) > 200, on_top, "behind the wall");
		}
	}

	#[test]
	fn line_handle_ids_and_layers_use_the_projected_tube() {
		use crate::render::documented_tests::{Studio, lit};

		let studio = Studio::without_an_install("line-layers");
		let scene = lit(upright_line(false), |_| {});
		let line = scene.parts.iter().position(|part| part.class == "LineHandleAdornment").unwrap();
		let camera = CameraSpec::LookAt { eye: [0.0, 0.0, 10.0], target: [0.0; 3], fov: 50.0 };
		let view = ViewRequest { width: 128, height: 128, camera, ids: true, layers: true, msaa: 1, background: Background::Color([0.0; 3]), bloom: false, ..Default::default() };
		// At 1.5 the core extends beyond the raw mesh. At 1.25 the tube reaches 8.75
		// pixels but colour has faded to zero by 8.125. The auxiliary targets stay 128 square.
		for (scale, supersample, offset, visible) in [(1.5, 2, 7usize, true), (1.25, 1, 8, false)] {
			let full = ViewRequest { gui_scale: Some(scale), supersample, ..view.clone() };
			let alone = ViewRequest { layers_only: true, ids: false, ..full.clone() };
			let (images, _) = studio.renderer.render(&scene, &[full]).unwrap();
			let image = &images[0];
			let inside = 64 * 128 + 64 + offset;
			let outside = 64usize * 128 + 64 + 11;
			let red = image.rgba[inside * 4];
			assert!(if visible { red > 200 } else { red < 10 }, "scale {scale}, red {red}");
			let ids = image.ids.as_ref().unwrap();
			let depth = image.depth.as_ref().unwrap();
			assert_eq!((ids[inside], ids[outside]), (line as u32 + 1, 0));
			assert!(depth[inside] > 0.0 && depth[outside] == 0.0);
			let layers = image.layers.as_ref().unwrap();
			assert_eq!((layers.opaque[inside], layers.blended[inside], layers.blended[outside]), (0, 1, 0));
			assert_eq!(layers.part_blended[line], layers.blended.iter().sum::<u32>());
			let (only, _) = studio.renderer.render(&scene, &[alone]).unwrap();
			assert!(only[0].rgba.is_empty());
			let counts = only[0].layers.as_ref().unwrap();
			assert!(counts.blended == layers.blended && counts.part_blended == layers.part_blended);
		}
	}

	/// An adornment's pieces are unlit (SHADING_UNLIT): a BoxHandleAdornment of Color 0.5 grey reads 130 and white 223 in
	/// the dark as under light, as a Roblox client draws them (the scene board's highlight probes), its adornee unseen.
	#[test]
	fn adornments_draw_unlit() {
		use rbx_dom_weak::InstanceBuilder;
		use rbx_dom_weak::types::{Color3, Vector3};

		let (_state, renderer) = offline_renderer("adornment");
		let size = 32u32;
		let request = ViewRequest { width: size, height: size, camera: CameraSpec::LookAt { eye: [0.0, 0.0, 12.0], target: [0.0, 0.0, 0.0], fov: 20.0 }, background: Background::Color([0.0; 3]), bloom: false, ..Default::default() };
		let middle = |grey: f32, lit: bool| -> [u8; 3] {
			let mut model = crate::scene::build::ModelBuilder::new("Adorned");
			let root = model.model;
			let target = model.part(&crate::scene::build::PartSpec { name: "T".into(), size: Vec3::ONE, transparency: 1.0, ..Default::default() });
			let handle = model.child(root, InstanceBuilder::new("BoxHandleAdornment").with_property("Size", Vector3::new(6.0, 6.0, 0.2)).with_property("Color3", Color3::new(grey, grey, grey)));
			model.set(handle, "Adornee", target);
			let mut scene = crate::scene::extract::extract(&model.into_document());
			scene.environment = if lit {
				crate::scene::Environment { brightness: 3.0, ambient: Vec3::splat(0.5), ..Default::default() }
			} else {
				crate::scene::Environment { brightness: 0.0, ambient: Vec3::ZERO, outdoor_ambient: Vec3::ZERO, environment_diffuse_scale: 0.0, environment_specular_scale: 0.0, global_shadows: false, ..Default::default() }
			};
			let (images, _) = renderer.render(&scene, std::slice::from_ref(&request)).unwrap();
			let pixel = &images[0].rgba[(((size / 2) * size + size / 2) * 4) as usize..][..3];
			[pixel[0], pixel[1], pixel[2]]
		};
		for lit in [false, true] {
			let grey = middle(0.5, lit);
			assert!(grey.iter().all(|&channel| (127..=133).contains(&channel)), "0.5 grey, lit {lit}: {grey:?}");
			let white = middle(1.0, lit);
			assert!(white.iter().all(|&channel| (220..=226).contains(&channel)), "white, lit {lit}: {white:?}");
		}
	}

	/// An AlwaysOnTop handle of ZIndex 0 or more lies over the finished picture in its plain Color3: a sphere of Color3 0.2, 0.6, 1 reads
	/// 51, 153, 255 all over, before a wall or behind it, its glow gone and its edge a pixel's (the scene board's
	/// highlight/adorn-box-ontop-True-z, a Roblox client). Its box and its colour here are other ones than the recording's; the exposure is
	/// this test's own check that nothing after the scene changes it. One of ZIndex -1 takes the tone curve as before.
	#[test]
	fn a_handle_with_a_z_index_lies_over_the_finished_picture() {
		use rbx_dom_weak::InstanceBuilder;
		use rbx_dom_weak::types::{Color3, Vector3};

		let (_state, renderer) = offline_renderer("adornment-finished");
		let size = 64u32;
		let request = ViewRequest { width: size, height: size, camera: CameraSpec::LookAt { eye: [0.0, 0.0, 12.0], target: [0.0, 0.0, 0.0], fov: 20.0 }, background: Background::Color([0.0; 3]), bloom: true, ..Default::default() };
		let row = |z_index: i32, transparency: f32, exposure: f32| -> Vec<[u8; 3]> {
			let mut model = crate::scene::build::ModelBuilder::new("Adorned");
			let root = model.model;
			// (a wall before the handle, black, so that what lies over it shows alone)
			model.part(&crate::scene::build::PartSpec { name: "Wall".into(), size: Vec3::new(8.0, 8.0, 0.5), cframe: Affine3A::from_translation(Vec3::Z * 2.0), color: [0; 3], ..Default::default() });
			let target = model.part(&crate::scene::build::PartSpec { name: "T".into(), size: Vec3::ONE, transparency: 1.0, ..Default::default() });
			let handle = model.child(root, InstanceBuilder::new("BoxHandleAdornment").with_property("Size", Vector3::new(2.0, 6.0, 0.2)).with_property("Color3", Color3::new(0.4, 0.8, 1.0)).with_property("AlwaysOnTop", true).with_property("ZIndex", z_index).with_property("Transparency", transparency));
			model.set(handle, "Adornee", target);
			let mut scene = crate::scene::extract::extract(&model.into_document());
			scene.environment = crate::scene::Environment { exposure_compensation: exposure, brightness: 0.0, ambient: Vec3::ZERO, outdoor_ambient: Vec3::ZERO, environment_diffuse_scale: 0.0, environment_specular_scale: 0.0, global_shadows: false, ..Default::default() };
			let (images, _) = renderer.render(&scene, std::slice::from_ref(&request)).unwrap();
			let start = (size / 2 * size * 4) as usize;
			images[0].rgba[start..start + (size * 4) as usize].as_chunks::<4>().0.iter().map(|pixel| [pixel[0], pixel[1], pixel[2]]).collect()
		};
		let near = |pixel: [u8; 3], wanted: [u8; 3]| pixel.iter().zip(wanted).all(|(&channel, wanted)| channel.abs_diff(wanted) <= 1);
		for exposure in [0.0, 1.5] {
			let over = row(0, 0.0, exposure);
			assert!(near(over[32], [102, 204, 255]), "exposure {exposure}: {:?}", over[32]);
			// no pixel is between the handle and the wall
			assert!(over.iter().all(|&pixel| near(pixel, over[32]) || near(pixel, over[0])), "exposure {exposure}: {over:?}");
		}
		let through = row(10, 0.5, 0.0);
		assert!(near(through[32], [51, 102, 128]), "half over black: {:?}", through[32]);
		assert!(row(-1, 0.0, 0.0)[32][0] < 5, "ZIndex -1 stays behind the wall");
		drop(renderer);
	}

	/// An AlwaysOnTop handle of ZIndex -1 and a SelectionSphere's outline read the same in fog and at any ExposureCompensation, where a plain
	/// handle takes both: 181, 254, 255 against 200, 84, 158 in red fog and 126, 246, 255 at an exposure of 1.5 (studio-automation,
	/// fl-join/handles). The glow is off here, so the levels themselves are not the recording's.
	#[test]
	fn a_bright_handle_is_the_same_through_fog_and_at_any_exposure() {
		use rbx_dom_weak::InstanceBuilder;
		use rbx_dom_weak::types::{Color3, Vector3};

		let (_state, renderer) = offline_renderer("adornment-steady");
		let size = 64u32;
		let request = ViewRequest { width: size, height: size, camera: CameraSpec::LookAt { eye: [0.0, 0.0, 12.0], target: [0.0, 0.0, 0.0], fov: 20.0 }, background: Background::Color([0.0; 3]), bloom: false, ..Default::default() };
		let middle = |class: &str, on_top: bool, exposure: f32, fog_end: f32| -> [u8; 3] {
			let mut model = crate::scene::build::ModelBuilder::new("Adorned");
			let root = model.model;
			let target = model.part(&crate::scene::build::PartSpec { name: "T".into(), size: Vec3::splat(2.0), transparency: 1.0, ..Default::default() });
			let mut adornment = InstanceBuilder::new(class).with_property("Color3", Color3::new(0.1, 0.3, 0.2));
			if class == "BoxHandleAdornment" {
				adornment = adornment.with_property("Size", Vector3::new(2.0, 2.0, 0.2)).with_property("AlwaysOnTop", on_top).with_property("ZIndex", -1i32);
			}
			let adornment = model.child(root, adornment);
			model.set(adornment, "Adornee", target);
			let mut scene = crate::scene::extract::extract(&model.into_document());
			scene.environment = crate::scene::Environment { exposure_compensation: exposure, fog_end, fog_color: Vec3::X, ..Default::default() };
			let (images, _) = renderer.render(&scene, std::slice::from_ref(&request)).unwrap();
			// (half a stud above the middle, where a SelectionSphere's outline has its hole)
			let at = ((size * 3 / 8 * size + size / 2) * 4) as usize;
			[images[0].rgba[at], images[0].rgba[at + 1], images[0].rgba[at + 2]]
		};
		let near = |a: [u8; 3], b: [u8; 3]| a.iter().zip(b).all(|(&a, b)| a.abs_diff(b) <= 1);
		for class in ["BoxHandleAdornment", "SelectionSphere"] {
			let clear = middle(class, true, 0.0, 1e5);
			assert!(clear[1] > 60, "{class}: {clear:?}");
			for (exposure, fog_end) in [(1.5, 1e5), (-1.5, 1e5), (0.0, 24.0)] {
				let found = middle(class, true, exposure, fog_end);
				assert!(near(found, clear), "{class} at exposure {exposure}, FogEnd {fog_end}: {found:?}, not {clear:?}");
			}
		}
		let plain = middle("BoxHandleAdornment", false, 0.0, 1e5);
		assert!(middle("BoxHandleAdornment", false, 1.5, 1e5)[1] > plain[1] + 20 && middle("BoxHandleAdornment", false, 0.0, 24.0)[0] > plain[0] + 20, "a plain handle takes both");
		drop(renderer);
	}
