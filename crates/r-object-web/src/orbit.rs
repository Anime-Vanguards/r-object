//! The camera a page turns around a model.

use glam::Vec3;
use r_object_render::render::camera::CameraSpec;

const FOV: f32 = 40.0;
/// Straight up and down leave no side to call up
const STEEPEST: f32 = 89.0;

/// The most pixels a view is drawn with: a 5K screen has 14.7 million, and each takes some 100 bytes on the GPU.
const MOST_PIXELS: f64 = 4096.0 * 4096.0;

/// The size to draw a view of `width` x `height` at: itself, or one of its shape that no side of is past `side` (what the GPU
/// has, 8192 at most) and that has MOST_PIXELS at most.
pub fn drawn_size(width: u32, height: u32, side: u32) -> (u32, u32) {
	let (width, height) = (f64::from(width.max(1)), f64::from(height.max(1)));
	let shrink = (f64::from(side.min(crate::weigh::MOST_SIDE)) / width.max(height)).min((MOST_PIXELS / (width * height)).sqrt()).min(1.0);
	(((width * shrink) as u32).max(1), ((height * shrink) as u32).max(1))
}

pub struct Orbit {
	yaw: f32,
	pitch: f32,
	target: Vec3,
	/// None until the model is framed
	distance: Option<f32>,
}

impl Default for Orbit {
	fn default() -> Self {
		// (`--view iso`'s side of the model)
		Self { yaw: 35.0, pitch: 20.0, target: Vec3::ZERO, distance: None }
	}
}

impl Orbit {
	pub fn is_framed(&self) -> bool {
		self.distance.is_some()
	}

	/// Stands where the whole of `bounds` shows, as an orbit camera without a distance does.
	pub fn frame(&mut self, bounds: Option<(Vec3, Vec3)>, width: u32, height: u32) {
		self.target = bounds.map_or(Vec3::ZERO, |(low, high)| (low + high) * 0.5);
		let fitted = CameraSpec::Orbit { yaw: self.yaw, pitch: self.pitch, distance: None, padding: 0.08, target: None, fov: FOV }.place(bounds, width, height);
		self.distance = Some(fitted.eye.distance(self.target).max(0.01));
	}

	pub fn turn(&mut self, yaw: f32, pitch: f32) {
		self.yaw = (self.yaw + yaw).rem_euclid(360.0);
		self.pitch = (self.pitch + pitch).clamp(-STEEPEST, STEEPEST);
	}

	pub fn zoom(&mut self, factor: f32) {
		if let Some(distance) = self.distance.as_mut().filter(|_| factor.is_finite() && factor > 0.0) {
			*distance = (*distance * factor).clamp(0.01, 100_000.0);
		}
	}

	pub fn pan(&mut self, right: f32, up: f32) {
		let Some(distance) = self.distance else { return };
		let world = self.camera().place(None, 1, 1).world;
		let tall = 2.0 * distance * (FOV.to_radians() * 0.5).tan();
		self.target += (Vec3::from(world.matrix3.x_axis) * right + Vec3::from(world.matrix3.y_axis) * up) * tall;
	}

	pub fn camera(&self) -> CameraSpec {
		CameraSpec::Orbit { yaw: self.yaw, pitch: self.pitch, distance: self.distance, padding: 0.08, target: Some(self.target.to_array()), fov: FOV }
	}
}

#[cfg(test)]
mod tests {
	use super::*;

	fn framed() -> Orbit {
		let mut orbit = Orbit::default();
		orbit.frame(Some((Vec3::new(1.0, 0.0, 1.0), Vec3::new(5.0, 4.0, 5.0))), 800, 600);
		orbit
	}

	#[test]
	fn a_view_is_drawn_no_larger_than_a_tab_can_have_it() {
		assert_eq!(drawn_size(1280, 720, 16384), (1280, 720));
		assert_eq!(drawn_size(5120, 2880, 8192), (5120, 2880));
		assert_eq!(drawn_size(0, 0, 8192), (1, 1));
		// a scale of 20 on a page of 1280 x 720, the shape kept
		let (width, height) = drawn_size(25600, 14400, 16384);
		assert_eq!((width, height), (5461, 3072));
		assert_eq!(drawn_size(8192, 8192, 16384), (4096, 4096));
		assert_eq!(drawn_size(16384, 100, 16384), (8192, 50));
		assert_eq!(drawn_size(4000, 100, 2048), (2048, 51), "the GPU's own limit");
		assert_eq!(drawn_size(u32::MAX, 1, 8192), (8192, 1));
		for size in [(u32::MAX, u32::MAX), (1, u32::MAX), (9000, 7000)] {
			let (width, height) = drawn_size(size.0, size.1, 8192);
			assert!(width <= 8192 && height <= 8192 && u64::from(width) * u64::from(height) <= 1 << 24, "{size:?}: {width} x {height}");
		}
	}

	#[test]
	fn a_model_is_framed_around_its_middle() {
		let orbit = framed();
		assert!(orbit.is_framed() && !Orbit::default().is_framed());
		assert_eq!(orbit.target, Vec3::new(3.0, 2.0, 3.0));
		let distance = orbit.distance.unwrap();
		assert!(distance > 4.0 && distance < 40.0, "{distance}");
	}

	#[test]
	fn turning_never_goes_over_the_top_and_zooming_keeps_the_target() {
		let mut orbit = framed();
		orbit.turn(-50.0, 500.0);
		assert_eq!((orbit.yaw, orbit.pitch), (345.0, STEEPEST));
		let before = orbit.distance.unwrap();
		orbit.zoom(0.5);
		orbit.zoom(f32::NAN);
		orbit.zoom(-1.0);
		assert_eq!(orbit.distance, Some(before * 0.5));
		assert_eq!(orbit.target, Vec3::new(3.0, 2.0, 3.0));
	}

	#[test]
	fn panning_moves_across_the_view_and_not_into_it() {
		let mut orbit = framed();
		let (camera, target) = (orbit.camera().place(None, 1, 1), orbit.target);
		orbit.pan(0.25, -0.5);
		let moved = orbit.target - target;
		assert!(moved.length() > 0.1);
		assert!(moved.dot(Vec3::from(camera.world.matrix3.z_axis)).abs() < 1e-4);
	}
}
