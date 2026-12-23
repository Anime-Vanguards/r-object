// Image-space post effects (notes/render.md "Post effects"): DepthOfFieldEffect and BlurEffect on the
// scene's radiance before the bloom. Their blurs run at reduced resolution with few taps a pixel and are
// sampled back bilinearly, so no pass grows long on large renders.

struct PostParams {
	// x Gaussian sigma in input texels, y direction (0 horizontal, 1 vertical), z the taps to either side;
	// fs_post_blur_out: x the blurred level's share
	blur: vec4<f32>,
	// depth of field: x FocusDistance, y InFocusRadius, z FarIntensity, w NearIntensity
	focus: vec4<f32>,
	// depth of field: x the camera's near plane (reversed-Z depth → view depth), y the largest blur's
	// sigma, z the middle level's sigma, w the widest level's sigma (render pixels)
	lens: vec4<f32>,
	// x, y, w the middle, widest and near levels' texel sizes in render pixels (x alone: the blurred
	// level's in fs_post_over; x, y what a texel of fs_post_blur_down covers); z the box factor of fs_post_radiance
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

// BlurEffect's level: each texel the mean of the texels.x by texels.y render pixels it covers, read bilinearly where those are
// not whole
@fragment
fn fs_post_blur_down(input: FullscreenOutput) -> @location(0) vec4<f32> {
	let covered = post.texels.xy;
	let taps = max(vec2<i32>(round(covered)), vec2<i32>(1));
	let size = vec2<f32>(textureDimensions(source));
	let origin = floor(input.clip.xy) * covered;
	var sum = vec4<f32>(0.0);
	for (var y = 0; y < taps.y; y++) {
		for (var x = 0; x < taps.x; x++) {
			let at = origin + (vec2<f32>(vec2<i32>(x, y)) + 0.5) * covered / vec2<f32>(taps);
			sum += textureSampleLevel(source, post_sampler, at / size, 0.0);
		}
	}
	return sum / f32(taps.x * taps.y);
}

// One direction of a Gaussian with post.blur.z texels to either side of its middle, the frame's edge repeated
@fragment
fn fs_post_blur(input: FullscreenOutput) -> @location(0) vec4<f32> {
	let center = vec2<i32>(input.clip.xy);
	let size = vec2<i32>(textureDimensions(source));
	let sigma = post.blur.x;
	let radius = i32(post.blur.z);
	let step = select(vec2<i32>(1, 0), vec2<i32>(0, 1), post.blur.y > 0.5);
	var sum = vec4<f32>(0.0);
	var total = 0.0;
	for (var i = -radius; i <= radius; i++) {
		let weight = exp(-f32(i * i) / (2.0 * sigma * sigma));
		sum += textureLoad(source, clamp(center + step * i, vec2<i32>(0), size - 1), 0) * weight;
		total += weight;
	}
	return sum / total;
}

// The blurred level (`level_mid`, over the whole picture, read back bilinearly) mixed with the sharp scene by its share
// (post.blur.x), as light, back to premultiplied √x
@fragment
fn fs_post_blur_out(input: FullscreenOutput) -> @location(0) vec4<f32> {
	let sharp = textureLoad(source, vec2<i32>(input.clip.xy), 0);
	let level = textureSampleLevel(level_mid, post_sampler, input.clip.xy / vec2<f32>(textureDimensions(source)), 0.0);
	let light = mix(vec4<f32>(premultiplied_radiance(sharp), sharp.a), vec4<f32>(premultiplied_radiance(level), level.a), post.blur.x);
	let straight = select(vec3<f32>(0.0), light.rgb / light.a, light.a > 1e-5);
	return vec4<f32>(sqrt(straight) * light.a, light.a);
}

// Depth of field, read off Studio's pictures of boards 8 to 110 studs away (studio-harness 3d-light/audit-depthoffieldeffect-*
// of 2026-12-17; render::post DOF_BEND names what was measured). c is the share of a pixel's view depth that lies past the
// sharp band (FocusDistance +- InFocusRadius). Behind the band the blur widens in two straight lines, to the middle layer's
// width at c = DOF_BEND and on to the widest at DOF_WIDEST, whole from FarIntensity 0.5 and in proportion under it. Before it, the
// picture itself blurred lies over the sharp one, by (1.6 c)^2 up to all of it. x: the far blur's width as a share of the
// widest; y: the near image's share.
const DOF_BEND: f32 = 0.648;
const DOF_WIDEST: f32 = 0.92;
const DOF_NEAR_SLOPE: f32 = 1.6;

fn dof_blurs(pixel: vec2<i32>) -> vec2<f32> {
	let depth_value = textureLoad(scene_depth, pixel, 0);
	let depth = select(1e9, post.lens.x / depth_value, depth_value > 0.0);
	let far_edge = post.focus.x + post.focus.y;
	let near_edge = post.focus.x - post.focus.y;
	let behind = saturate((depth - far_edge) / max(depth, 1e-3));
	let before = select(0.0, saturate((near_edge - depth) / max(depth, 1e-3)), near_edge > 0.0);
	let middle = post.lens.z / post.lens.y;
	let width = select(mix(middle, 1.0, (behind - DOF_BEND) / (DOF_WIDEST - DOF_BEND)), middle * behind / DOF_BEND, behind < DOF_BEND);
	let near = min(DOF_NEAR_SLOPE * before, 1.0);
	return vec2<f32>(min(width * min(2.0 * post.focus.z, 1.0), 1.0), select(0.0, near * near, post.focus.w > 0.0));
}

fn premultiplied_radiance(texel: vec4<f32>) -> vec3<f32> {
	// the scene target holds premultiplied √x
	let straight = select(vec3<f32>(0.0), texel.rgb / texel.a, texel.a > 1e-5);
	return straight * straight * texel.a;
}

// The far blur is layered by how much each pixel blurs, each layer spreading by its own width (as a lens spreads every
// point by its own circle; a gather with the background's wider blur pulls the sharper foreground into a wide halo). A pixel
// behind the band shows the sharp picture, the middle and the widest layer: up to the middle layer's width the blurred
// picture's share grows as the width's square, past it the widest layer takes over in proportion. The widest layer holds
// radiance times membership and the membership; the middle one the plain radiance of every pixel, sharp ones too, and the
// membership: where it lies over the background beside an in-focus outline it carries the outline's light out by its blur
// (post-depth-grid, -halo, a place: Studio's halo outside in-focus tiles; a black tile darkens a light background alike).
// The near layer is the plain picture's blur as well, what lies behind it included, under a mask that reaches past the
// outline by as much: a near board's edge then fades to both sides of where it is. Over it all it comes last.
fn far_memberships(width: f32) -> vec3<f32> {
	// (sharp, middle, widest)
	let middle = post.lens.z / post.lens.y;
	let root = min(width / middle, 1.0);
	let wide = saturate((width - middle) / (1.0 - middle));
	return vec3<f32>(1.0 - root * root, root * root * (1.0 - wide), root * root * wide);
}

// The near image lies this far off in Studio, in shares of the widest blur (0.9 px right and 0.7 up in a view 1620 px tall),
// and is this much brighter than the sharp one
const DOF_NEAR_OFF: vec2<f32> = vec2<f32>(0.094, -0.073);
const DOF_NEAR_GAIN: f32 = 1.025;

fn level_colour(level: vec4<f32>, fallback: vec3<f32>) -> vec3<f32> {
	return select(fallback, level.rgb / level.a, level.a > 1e-4);
}

@fragment
fn fs_post_dof(input: FullscreenOutput) -> @location(0) vec4<f32> {
	let pixel = vec2<i32>(input.clip.xy);
	let sharp = premultiplied_radiance(textureLoad(source, pixel, 0));
	let blurs = dof_blurs(pixel);
	let position = input.clip.xy;
	let mid = textureSampleLevel(level_mid, post_sampler, position / (vec2<f32>(textureDimensions(level_mid)) * post.texels.x), 0.0);
	let wide = textureSampleLevel(level_wide, post_sampler, position / (vec2<f32>(textureDimensions(level_wide)) * post.texels.y), 0.0);
	let near = textureSampleLevel(level_near, post_sampler, (position - DOF_NEAR_OFF * post.lens.y) / (vec2<f32>(textureDimensions(level_near)) * post.texels.w), 0.0);
	let held = mid.a + wide.a;
	let blurred = select(sharp, mix(level_colour(wide, mid.rgb), mid.rgb, mid.a / max(held, 1e-4)), held > 1e-4);
	var color = mix(blurred, sharp, far_memberships(blurs.x).x);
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

// The scene's radiance boxed down by an integer factor (texels.z render pixels a side) with each pixel's
// membership of the layer post.blur.w names (0 middle, 1 widest, 2 near): rgb the radiance (the widest
// layer's weighted by it), a the membership
@fragment
fn fs_post_radiance(input: FullscreenOutput) -> @location(0) vec4<f32> {
	let factor = i32(post.texels.z);
	let size = vec2<i32>(textureDimensions(source));
	let origin = vec2<i32>(input.clip.xy) * factor;
	var sum = vec4<f32>(0.0);
	for (var y = 0; y < factor; y++) {
		for (var x = 0; x < factor; x++) {
			let pixel = min(origin + vec2<i32>(x, y), size - 1);
			let blurs = dof_blurs(pixel);
			let far = far_memberships(blurs.x);
			var weight = select(far.y, far.z, post.blur.w > 0.5);
			if (post.blur.w > 1.5) {
				// (fs_post_dof doubles it, so that a whole one reaches past its outline: this comes back as the share)
				weight = blurs.y * (0.5 + 0.5 * blurs.y);
			}
			let radiance = premultiplied_radiance(textureLoad(source, pixel, 0));
			sum += vec4<f32>(select(radiance, radiance * weight, post.blur.w > 0.5 && post.blur.w < 1.5), weight);
		}
	}
	return sum / f32(factor * factor);
}
