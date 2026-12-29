// SunRaysEffect (notes/render.md "Post effects"; render::post::SUN_RAYS_G): what the rays add to the scene's radiance, drawn at a quarter of the
// resolution and read back bilinearly by the resolve. Three passes: where the sky shows, at half the resolution; how much of each pixel's way to
// the sun is open sky; then the mean of a Henyey-Greenstein glow over equal steps along the first half of that way, each by how open the rest
// of its own way is.

struct SunRays {
	// the camera's rays: its rotation and projection inverted, the eye at the origin (render::camera::Camera::ray_unprojection)
	rays: mat4x4<f32>,
	// xyz towards the sun, w the glow's g (render::post::SUN_RAYS_G, by Spread)
	sun: vec4<f32>,
	// xy the sun's place on the view (clip space, may lie outside ±1), z the glow's steps, w the open way's
	place: vec4<f32>,
	// rgb Intensity times the rays' colour times the cosine of the sun's angle from the view's axis, w the supersample factor
	color: vec4<f32>,
}
// the pass before's: the sky for fs_sun_rays_open, the open way for fs_sun_rays
@group(0) @binding(0) var source: texture_2d<f32>;
@group(0) @binding(1) var<uniform> rays: SunRays;
@group(0) @binding(2) var linear_sampler: sampler;
@group(0) @binding(5) var scene_depth: texture_depth_2d;

// the straight way on the view from a point to the sun, or to where it leaves the view for a sun past its edge
fn way_to_sun(ndc: vec2<f32>) -> vec2<f32> {
	let way = rays.place.xy - ndc;
	let border = (select(vec2<f32>(-1.0), vec2<f32>(1.0), way > vec2<f32>(0.0)) - ndc) / select(way, vec2<f32>(1e-6), abs(way) < vec2<f32>(1e-6));
	return way * clamp(min(abs(border.x), abs(border.y)), 0.0, 1.0);
}

fn view_uv(ndc: vec2<f32>) -> vec2<f32> {
	return vec2<f32>(ndc.x * 0.5 + 0.5, 0.5 - ndc.y * 0.5);
}

// Test the same subpixel in each of the 2 x 2 output pixels. Any clear depth means sky (reversed Z).
fn sky_at(block: vec2<i32>, last: vec2<i32>, scale: i32, offset: vec2<i32>) -> f32 {
	var farthest = 1.0;
	for (var i = 0; i < 4; i++) {
		let pixel = min(block + vec2<i32>(i & 1, i >> 1u), last);
		farthest = min(farthest, textureLoad(scene_depth, pixel * scale + offset, 0));
	}
	return select(0.0, 1.0, farthest <= 0.0);
}

@fragment
fn fs_sun_rays_sky(input: FullscreenOutput) -> @location(0) vec4<f32> {
	let block = vec2<i32>(input.clip.xy) * 2;
	let scale = i32(rays.color.w);
	let last = vec2<i32>(textureDimensions(scene_depth)) / vec2<i32>(scale) - 1;
	if (scale == 1) {
		return vec4<f32>(sky_at(block, last, 1, vec2<i32>(0)), 0.0, 0.0, 1.0);
	}
	// Average the masks, keeping the footprint and the path to the sun in output pixels.
	var sky = 0.0;
	for (var y = 0; y < scale; y++) {
		for (var x = 0; x < scale; x++) {
			sky += sky_at(block, last, scale, vec2<i32>(x, y));
		}
	}
	return vec4<f32>(sky / f32(scale * scale), 0.0, 0.0, 1.0);
}

@fragment
fn fs_sun_rays_open(input: FullscreenOutput) -> @location(0) vec4<f32> {
	let way = way_to_sun(input.ndc);
	let size = vec2<f32>(textureDimensions(scene_depth)) / rays.color.w;
	// the sky is read at a pixel's first sample, an eighth of a pixel left of its centre and three eighths up (render::post::SUN_RAYS_COVER_STEPS)
	let first = vec2<f32>(-0.125, -0.375);
	// (half of an odd size rounds up)
	let texels = 0.5 / vec2<f32>(textureDimensions(source));
	let steps = i32(rays.place.w);
	var open = 0.0;
	for (var i = 0; i < steps; i++) {
		let pixel = view_uv(input.ndc + way * (f32(i) + 0.5) / rays.place.w) * size + first;
		open += textureSampleLevel(source, linear_sampler, pixel * texels, 0.0).r;
	}
	return vec4<f32>(open / rays.place.w, 0.0, 0.0, 1.0);
}

@fragment
fn fs_sun_rays(input: FullscreenOutput) -> @location(0) vec4<f32> {
	let stride = way_to_sun(input.ndc) * 0.5 / rays.place.z;
	let steps = i32(rays.place.z);
	let g = rays.sun.w;
	var light = 0.0;
	for (var i = 1; i <= steps; i++) {
		let at = input.ndc + stride * f32(i);
		let point = rays.rays * vec4<f32>(at, 0.5, 1.0);
		let toward = dot(normalize(point.xyz / point.w), rays.sun.xyz);
		light += textureSampleLevel(source, linear_sampler, view_uv(at), 0.0).r * (1.0 - g * g) / pow(clamp(1.0 + g * g - 2.0 * g * toward, 0.01, 1.0), 1.5);
	}
	return vec4<f32>(rays.color.rgb * light / rays.place.z, 1.0);
}
