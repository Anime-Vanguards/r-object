// Image-space post effects (notes/render.md "Post effects"): DepthOfFieldEffect and BlurEffect on the
// scene's radiance before the bloom. Their blurs run at reduced resolution with few taps a pixel and are
// sampled back bilinearly, so no pass grows long on large renders.

struct PostParams {
	// x Gaussian sigma in input texels, y direction (0 horizontal, 1 vertical), z where the kernel ends;
	// fs_post_blur_out: x the blurred level's share
	blur: vec4<f32>,
	// depth of field: x FocusDistance, y InFocusRadius, z FarIntensity, w NearIntensity
	focus: vec4<f32>,
	// depth of field: x the camera's near plane (reversed-Z depth → view depth), y the near blur's scale
	// (render pixels)
	lens: vec4<f32>,
	// w the near level's texel size in render pixels, x the blurred level's in fs_post_over and
	// fs_post_blur_out; z the box factor of fs_post_radiance; fs_post_far has its own
	texels: vec4<f32>,
}

@group(0) @binding(0) var source: texture_2d<f32>;
@group(0) @binding(1) var<uniform> post: PostParams;
@group(0) @binding(2) var post_sampler: sampler;
@group(0) @binding(3) var level_mid: texture_2d<f32>;
@group(0) @binding(4) var level_wide: texture_2d<f32>;
@group(0) @binding(5) var scene_depth: texture_depth_2d;
@group(0) @binding(6) var level_near: texture_2d<f32>;

// A 2 x 2 box down to the next level, the frame's edge repeated
@fragment
fn fs_post_down(input: FullscreenOutput) -> @location(0) vec4<f32> {
	let size = vec2<i32>(textureDimensions(source));
	let origin = vec2<i32>(input.clip.xy) * 2;
	var sum = vec4<f32>(0.0);
	for (var y = 0; y < 2; y++) {
		for (var x = 0; x < 2; x++) {
			sum += textureLoad(source, min(origin + vec2<i32>(x, y), size - 1), 0);
		}
	}
	return sum * 0.25;
}

// One direction of a Gaussian that ends post.blur.z texels from its middle (the tap it ends in counts by the part within),
// the frame's edge repeated
@fragment
fn fs_post_blur(input: FullscreenOutput) -> @location(0) vec4<f32> {
	let center = vec2<i32>(input.clip.xy);
	let size = vec2<i32>(textureDimensions(source));
	let sigma = post.blur.x;
	let radius = i32(ceil(post.blur.z));
	let step = select(vec2<i32>(1, 0), vec2<i32>(0, 1), post.blur.y > 0.5);
	var sum = vec4<f32>(0.0);
	var total = 0.0;
	for (var i = -radius; i <= radius; i++) {
		let weight = exp(-f32(i * i) / (2.0 * sigma * sigma)) * saturate(post.blur.z + 0.5 - abs(f32(i)));
		sum += textureLoad(source, clamp(center + step * i, vec2<i32>(0), size - 1), 0) * weight;
		total += weight;
	}
	return sum / total;
}

// A premultiplied texel of the scene target as light by the sRGB curve. (Colours are squared into radiance, so the target's
// √x is a flat colour's own value: the light that curve encodes, which is what BlurEffect blurs, render::post::BLUR_HEIGHT.)
fn target_light(texel: vec4<f32>) -> vec4<f32> {
	let straight = select(vec3<f32>(0.0), texel.rgb / texel.a, texel.a > 1e-5);
	return vec4<f32>(srgb_to_linear(max(straight, vec3<f32>(0.0))) * texel.a, texel.a);
}

// The blurred level (`level_mid`, its texels texels.x render pixels, read back bilinearly) mixed with the sharp scene by
// its share (post.blur.x), as light, back to premultiplied √x
@fragment
fn fs_post_blur_out(input: FullscreenOutput) -> @location(0) vec4<f32> {
	let sharp = textureLoad(source, vec2<i32>(input.clip.xy), 0);
	let level = textureSampleLevel(level_mid, post_sampler, input.clip.xy / (vec2<f32>(textureDimensions(level_mid)) * post.texels.x), 0.0);
	let light = mix(target_light(sharp), target_light(level), post.blur.x);
	let straight = select(vec3<f32>(0.0), light.rgb / light.a, light.a > 1e-5);
	return vec4<f32>(linear_to_srgb(straight) * light.a, light.a);
}

// Depth of field (render::post DOF_FAR_REACH names what was measured). Behind the sharp band (FocusDistance +- InFocusRadius) every
// pixel spreads over a disc: dof_far is its size, in shares of FarIntensity's largest over DOF_FAR_SLOPE squared, and up to 1
// also how much of the blurred picture shows. Before the band, the picture itself blurred lies over the sharp one, by
// (1.6 c)^2 up to all of it, c the share of the pixel's view depth that lies before the band: dof_near.
const DOF_FAR_START: f32 = 0.55;
const DOF_FAR_SLOPE: f32 = 1.5;
const DOF_NEAR_SLOPE: f32 = 1.6;

// post.blur.xy: the tangents of half the view's angles. The far blur goes by the distance from the camera, not the view depth
fn dof_far(pixel: vec2<i32>) -> f32 {
	let depth_value = textureLoad(scene_depth, pixel, 0);
	let ray = (2.0 * (vec2<f32>(pixel) + 0.5) / vec2<f32>(textureDimensions(scene_depth)) - 1.0) * post.blur.xy;
	let distance = select(1e9, post.lens.x / depth_value * sqrt(1.0 + dot(ray, ray)), depth_value > 0.0);
	let past = DOF_FAR_SLOPE * saturate(1.0 - (post.focus.x + post.focus.y + DOF_FAR_START) / distance);
	return past * past;
}

fn dof_near(pixel: vec2<i32>) -> f32 {
	let depth_value = textureLoad(scene_depth, pixel, 0);
	let depth = select(1e9, post.lens.x / depth_value, depth_value > 0.0);
	let near_edge = post.focus.x - post.focus.y;
	let before = select(0.0, saturate((near_edge - depth) / max(depth, 1e-3)), near_edge > 0.0);
	let near = min(DOF_NEAR_SLOPE * before, 1.0);
	return select(0.0, near * near, post.focus.w > 0.0);
}

fn premultiplied_radiance(texel: vec4<f32>) -> vec3<f32> {
	// the scene target holds premultiplied √x
	let straight = select(vec3<f32>(0.0), texel.rgb / texel.a, texel.a > 1e-5);
	return straight * straight * texel.a;
}

// The far blur's level: the scene's light, and in the alpha dof_far. post.texels: xy a texel's render pixels (the level spans the
// view, whose size may be odd), z the view pixels a texel stands for (2, or 1: the level is then as large as the view), w the
// render pixels of a view pixel. The light is the box of those pixels, sharp ones too; the size is read at the four view pixels
// at the corners of the 3 x 3 round the texel's first
@fragment
fn fs_post_far(input: FullscreenOutput) -> @location(0) vec4<f32> {
	let last = vec2<i32>(textureDimensions(source)) - 1;
	let middle = input.clip.xy * post.texels.xy;
	let half_box = 0.5 * post.texels.z * post.texels.w;
	let first = vec2<i32>(floor(middle - half_box));
	let end = vec2<i32>(ceil(middle + half_box));
	var light = vec4<f32>(0.0);
	for (var y = first.y; y < end.y; y++) {
		for (var x = first.x; x < end.x; x++) {
			let corner = vec2<f32>(vec2<i32>(x, y));
			let covered = min(corner + 1.0, middle + half_box) - max(corner, middle - half_box);
			light += vec4<f32>(premultiplied_radiance(textureLoad(source, clamp(vec2<i32>(x, y), vec2<i32>(0), last), 0)), 1.0) * covered.x * covered.y;
		}
	}
	let texel = vec2<i32>(input.clip.xy) * i32(post.texels.z);
	let pixel = i32(post.texels.w);
	var size = 0.0;
	if (post.texels.z > 1.5) {
		for (var i = 0; i < 4; i++) {
			let corner = texel + vec2<i32>(2 * (i % 2) - 1, 2 * (i / 2) - 1);
			size += 0.25 * dof_far(clamp(corner * pixel + pixel / 2, vec2<i32>(0), last));
		}
	} else {
		size = dof_far(clamp(texel * pixel + pixel / 2, vec2<i32>(0), last));
	}
	return vec4<f32>(light.rgb / light.a, size);
}

// The mean of the level over a disc of post.blur.x texels per unit of the texel's own size and post.blur.y more. Each point counts
// by the size read there, at most the texel's own: what is in focus gives no light to what lies behind it, and what lies behind
// a surface no more than its own share to it. The points lie on a sunflower's spiral, close enough for the second pass to smooth;
// reading them between texels blurs by a variance of a sixth of a texel already, which comes off the disc's (a quarter of its
// radius squared)
@fragment
fn fs_post_far_gather(input: FullscreenOutput) -> @location(0) vec4<f32> {
	let own = textureLoad(source, vec2<i32>(input.clip.xy), 0);
	let whole = own.a * post.blur.x + post.blur.y;
	let radius = sqrt(max(whole * whole - 4.0 / 6.0, 0.0));
	if (radius < 0.02) {
		return own;
	}
	let taps = min(16.0 + radius * radius, 256.0);
	let texel = 1.0 / vec2<f32>(textureDimensions(source));
	var direction = vec2<f32>(1.0, 0.0);
	var sum = vec4<f32>(0.0);
	for (var i = 0.5; i < taps; i += 1.0) {
		let there = textureSampleLevel(source, post_sampler, (input.clip.xy + direction * radius * sqrt(i / taps)) * texel, 0.0);
		sum += vec4<f32>(there.rgb, 1.0) * select(there.a, min(there.a, own.a), own.a > 0.0);
		// on by the golden angle
		direction = vec2<f32>(-0.7373688 * direction.x - 0.6754903 * direction.y, 0.6754903 * direction.x - 0.7373688 * direction.y);
	}
	return vec4<f32>(select(own.rgb, sum.rgb / sum.a, sum.a > 1e-4), own.a);
}

// The near image lies this far off in Studio, in shares of the widest blur (0.9 px right and 0.7 up in a view 1620 px tall),
// and is this much brighter than the sharp one
const DOF_NEAR_OFF: vec2<f32> = vec2<f32>(0.094, -0.073);
const DOF_NEAR_GAIN: f32 = 1.025;

@fragment
fn fs_post_dof(input: FullscreenOutput) -> @location(0) vec4<f32> {
	let pixel = vec2<i32>(input.clip.xy);
	let sharp = premultiplied_radiance(textureLoad(source, pixel, 0));
	let position = input.clip.xy;
	let near = textureSampleLevel(level_near, post_sampler, (position - DOF_NEAR_OFF * post.lens.y) / (vec2<f32>(textureDimensions(level_near)) * post.texels.w), 0.0);
	var color = sharp;
	if (post.focus.z > 0.0) {
		let far = textureSampleLevel(level_mid, post_sampler, position / vec2<f32>(textureDimensions(source)), 0.0);
		color = mix(sharp, far.rgb, min(dof_far(pixel), 1.0));
	}
	color = mix(color, near.rgb * DOF_NEAR_GAIN, saturate(near.a * 2.0));
	return vec4<f32>(sqrt(max(color, vec3<f32>(0.0))), 1.0);
}

// What blends laid over the depth of field's image: the layer `level_mid` (its texels texels.x render
// pixels, at least 1) holds it premultiplied in √x over transparent black, as the scene would have
// taken it, read back bilinearly
@fragment
fn fs_post_over(input: FullscreenOutput) -> @location(0) vec4<f32> {
	let pixel = vec2<i32>(input.clip.xy);
	let below = textureLoad(source, pixel, 0);
	let layer = textureSampleLevel(level_mid, post_sampler, input.clip.xy / (vec2<f32>(textureDimensions(level_mid)) * max(post.texels.x, 1.0)), 0.0);
	return vec4<f32>(layer.rgb + below.rgb * (1.0 - layer.a), layer.a + below.a * (1.0 - layer.a));
}

// The scene's radiance boxed down by an integer factor (texels.z render pixels a side), and in the alpha each pixel's
// membership of the near layer
@fragment
fn fs_post_radiance(input: FullscreenOutput) -> @location(0) vec4<f32> {
	let factor = i32(post.texels.z);
	let size = vec2<i32>(textureDimensions(source));
	let origin = vec2<i32>(input.clip.xy) * factor;
	var sum = vec4<f32>(0.0);
	for (var y = 0; y < factor; y++) {
		for (var x = 0; x < factor; x++) {
			let pixel = min(origin + vec2<i32>(x, y), size - 1);
			let near = dof_near(pixel);
			// (fs_post_dof doubles it, so that a whole one reaches past its outline: this comes back as the share)
			let weight = near * (0.5 + 0.5 * near);
			sum += vec4<f32>(premultiplied_radiance(textureLoad(source, pixel, 0)), weight);
		}
	}
	return sum / f32(factor * factor);
}
