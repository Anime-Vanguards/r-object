// SunRaysEffect (notes/render.md "Post effects"; render::post): what the rays add to the scene's
// radiance, drawn at a quarter of the resolution and read back bilinearly by the resolve. In open
// sky the rays follow the angle from the sun alone (post-sunrays-time: the same at 25, 50 and 90
// degree views), their profile set by Spread; what covers the path from the pixel towards the sun
// shades them by a weight along the path that rises from near nothing at the pixel to 1 from a third of the
// way on (render::post::SUN_RAYS_COVER_FROM, SUN_RAYS_COVER_SOFT: rays through a hole in a ceiling, round a plate
// over the sun).

struct SunRays {
	// the camera's rays: its rotation and projection inverted, the eye at the origin
	// (render::camera::Camera::ray_unprojection)
	rays: mat4x4<f32>,
	// xyz towards the sun, w its angle from the view's axis (radians)
	sun: vec4<f32>,
	// xy the sun's place on the view (uv, may lie outside 0..1), z the cosine of its angle from the view's
	// axis, w how much the profile bends towards the view's centre (render::post::SUN_RAYS_TOWARD)
	screen: vec4<f32>,
	// rgb Intensity times the rays' colour, w the view's aspect (width / height)
	color: vec4<f32>,
	// the open-sky profile: its angles (degrees) and values, 22 of each
	angles: array<vec4<f32>, 6>,
	profile: array<vec4<f32>, 6>,
	// x the middle of the rise of what covers the path's weight, from the pixel (0) to the sun (1), y its half width
	// (render::post::SUN_RAYS_COVER_FROM, SUN_RAYS_COVER_SOFT, by Spread); z and w SUN_RAYS_EDGE_REACH and
	// SUN_RAYS_EDGE_MIDDLE, for a sun past the view's edge
	path: vec4<f32>,
	// the fade of a sun past the view's edge: xy render::post::SUN_RAYS_EDGE_NEAR (by Spread), zw SUN_RAYS_EDGE_FAR
	edge: vec4<f32>,
}
@group(0) @binding(1) var<uniform> rays: SunRays;
@group(0) @binding(5) var scene_depth: texture_depth_2d;

// samples along the part of the path that counts: at 32 the share they leave open stepped in bands of
// 1/32 across a ceiling, where Studio's is smooth
const SUN_RAYS_SAMPLES: i32 = 128;

fn profile_angle(index: u32) -> f32 {
	return rays.angles[index / 4u][index % 4u];
}

fn profile_value(index: u32) -> f32 {
	return rays.profile[index / 4u][index % 4u];
}

// the profile between its angles, geometric (it falls about exponentially)
fn open_sky(angle: f32) -> f32 {
	for (var index = 1u; index < 22u; index++) {
		let next = profile_angle(index);
		if (angle <= next) {
			let previous = profile_angle(index - 1u);
			let t = (angle - previous) / max(next - previous, 1e-4);
			return exp(mix(log(max(profile_value(index - 1u), 1e-8)), log(max(profile_value(index), 1e-8)), t));
		}
	}
	return profile_value(21u);
}

// the fade of a sun past the view's edge (render::post::SUN_RAYS_EDGE_NEAR), `theta` the pixel's angle from it in degrees
fn past_the_edge(theta: f32, ndc: vec2<f32>) -> f32 {
	let sun = vec2<f32>(rays.screen.x * 2.0 - 1.0, 1.0 - rays.screen.y * 2.0);
	let outside = max(abs(sun.x), abs(sun.y));
	if (outside <= 1.0) {
		return 1.0;
	}
	// where the way from the pixel to the sun leaves the view, and the line from the view's middle to it
	let way = sun - ndc;
	let reach = (select(vec2<f32>(-1.0), vec2<f32>(1.0), way > vec2<f32>(0.0)) - ndc) / select(way, vec2<f32>(1e-6), abs(way) < vec2<f32>(1e-6));
	let leaves = ndc + way * clamp(min(abs(reach.x), abs(reach.y)), 0.0, 1.0);
	let border = rays.rays * vec4<f32>(mix(leaves, sun / outside, rays.path.w), 0.5, 1.0);
	let past = degrees(acos(clamp(dot(normalize(border.xyz / border.w), rays.sun.xyz), -1.0, 1.0)));
	let near = 1.0 / (1.0 + pow(past / rays.edge.x, rays.edge.y));
	let far = 1.0 / (1.0 + pow(past / rays.edge.z, rays.edge.w));
	return mix(far, near, exp(-max(theta - past, 0.0) / rays.path.z));
}

@fragment
fn fs_sun_rays(input: FullscreenOutput) -> @location(0) vec4<f32> {
	let point = rays.rays * vec4<f32>(input.ndc, 0.5, 1.0);
	let direction = normalize(point.xyz / point.w);
	let theta = acos(clamp(dot(direction, rays.sun.xyz), -1.0, 1.0));
	// with the sun off the view's axis the profile reads a smaller angle towards the view's centre and a
	// larger one away from it (render::post::SUN_RAYS_TOWARD): φ between the ways from the sun to the
	// pixel and to the centre, on the view in half heights
	let sun_place = vec2<f32>((rays.screen.x * 2.0 - 1.0) * rays.color.w, 1.0 - rays.screen.y * 2.0);
	let to_pixel = vec2<f32>(input.ndc.x * rays.color.w, input.ndc.y) - sun_place;
	var toward = 0.0;
	if (length(to_pixel) > 1e-6 && length(sun_place) > 1e-6) {
		toward = dot(normalize(to_pixel), -normalize(sun_place));
	}
	let angle = degrees(max(theta * (1.0 - rays.screen.w * rays.sun.w * theta * toward), 0.0));
	// the share of the path to the sun the opaque parts leave open; past the view's edge the edge
	// stands in (post-sunrays-sky beside: a wall running off the view towards the sun stays dark)
	let uv = vec2<f32>(input.ndc.x * 0.5 + 0.5, 0.5 - input.ndc.y * 0.5);
	let size = vec2<i32>(textureDimensions(scene_depth));
	let middle = rays.path.x;
	let soft = rays.path.y;
	let start = max(middle - soft, 0.0);
	var open = 0.0;
	var total = 0.0;
	for (var i = 0; i < SUN_RAYS_SAMPLES; i++) {
		let f = start + (1.0 - start) * (f32(i) + 0.5) / f32(SUN_RAYS_SAMPLES);
		let weight = smoothstep(middle - soft, middle + soft, f);
		let along = clamp(vec2<i32>(mix(uv, rays.screen.xy, f) * vec2<f32>(size)), vec2<i32>(0), size - 1);
		// reversed Z: nothing drawn reads 0
		open += weight * select(0.0, 1.0, textureLoad(scene_depth, along, 0) <= 0.0);
		total += weight;
	}
	let shade = open / max(total, 1e-6);
	return vec4<f32>(rays.color.rgb * open_sky(angle) * shade * rays.screen.z * past_the_edge(degrees(theta), input.ndc), 1.0);
}
