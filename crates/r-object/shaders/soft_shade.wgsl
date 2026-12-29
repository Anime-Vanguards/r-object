// LightingStyle Soft's ambient occlusion, laid on the opaque picture once it is whole (render::Renderer::render_view "soft shade"). The scene
// target holds the root of the light; the pass multiplies it by what the occlusion leaves (common.wgsl `soft_left`). How much that is goes by the
// light, and a Roblox client takes that light not from the pixel but from a copy of the unshaded picture at half its size: each texel the mean of
// 2 x 2 pixels as the scene stores them, read bilinearly. So the last pixels before something dark take more of the shade and those before something
// bright less. Nothing is fitted: on four greys behind black bars (studio-public-api 3d-surface/ao-greys-*) the first pixel beside a bar comes out
// 0.29 of 255 off (rms), those after it 0.23; by the pixel's own light 5.7, by a copy of the light instead of its root 1.9, by one whose texels
// start a pixel later 1.4. The occlusion itself is read a little beside the pixel (OCCLUSION_PLACE).

@group(0) @binding(0) var<uniform> frame: Frame;
@group(0) @binding(1) var occlusion: texture_2d<f32>;
@group(0) @binding(2) var unshaded: texture_2d<f32>;
@group(0) @binding(3) var smooth_sampler: sampler;
@group(0) @binding(4) var depth_single: texture_depth_2d;
// read as a float texture, as ao.wgsl's depth_samples
@group(0) @binding(5) var depth_samples: texture_multisampled_2d<f32>;

// Where the pass reads the occlusion, in pixels to the right and down from the pixel's middle, bilinearly: a client's Soft picture has the shade
// that much further up and to the left than its Realistic picture of the same scene. Measured by the shade beside the four greys' bars (across) and
// at a block's foot (down; studio-public-api 3d-surface/ao-foot-*): 0.23 and 0.13 of 255 off, with no offset 0.31 and 0.19, with twice this one
// 0.29 and 0.19. The light above is read with no such offset
const OCCLUSION_PLACE: f32 = 0.125;

// A texel of the half-size copy, 1 where the scene stores the most it can. `side`: the render's pixels along one of the picture's
fn half_texel(texel: vec2<f32>, side: u32) -> vec3<f32> {
	let stored = sqrt(frame.environment.z / EXPOSED_CAP);
	var sum = vec3<f32>(0.0);
	for (var i = 0u; i < side * side; i++) {
		// (read at the corner that 2 x 2 pixels share, which is their mean)
		let corner = (texel * f32(side) + vec2<f32>(f32(i % side), f32(i / side))) * 2.0 + 1.0;
		sum += min(textureSampleLevel(unshaded, smooth_sampler, corner * frame.viewport.zw, 0.0).rgb * stored, vec3<f32>(1.0));
	}
	return sum / f32(side * side);
}

// `depth`: the pixel's reversed depth, for the fog
fn soft_shade(clip: vec2<f32>, depth: f32) -> vec4<f32> {
	let side = max((frame.counts.w >> 8u) & 255u, 1u);
	let seen = textureSampleLevel(occlusion, smooth_sampler, (clip + OCCLUSION_PLACE * f32(side)) * frame.viewport.zw, 0.0).r;
	if (seen >= 1.0) {
		discard;
	}
	let at = clip / (2.0 * f32(side)) - 0.5;
	let first = floor(at);
	let part = at - first;
	let above = mix(half_texel(first, side), half_texel(first + vec2<f32>(1.0, 0.0), side), part.x);
	let below = mix(half_texel(first + vec2<f32>(0.0, 1.0), side), half_texel(first + 1.0, side), part.x);
	let left = soft_left(seen, mix(above, below, part.y));
	var kept = frame.outdoor_ambient.w;
	// the shade lies on the fog before the surface too and fades by what the fog leaves at the pixel's depth along the camera's axis
	// (mesh.wgsl `fogged`, where it is measured)
	if (frame.fog.z > 0.5) {
		let ndc = clip * frame.viewport.zw * vec2<f32>(2.0, -2.0) + vec2<f32>(-1.0, 1.0);
		let place = frame.inv_view_proj * vec4<f32>(ndc, max(depth, 1e-9), 1.0);
		let forward = normalize(vec3<f32>(frame.view_proj[0].w, frame.view_proj[1].w, frame.view_proj[2].w));
		let along = max(dot(place.xyz / place.w - frame.camera_position.xyz, forward) - frame.fog.w, 0.0);
		kept *= 1.0 - linear_fog_share(frame, along);
	}
	return vec4<f32>(sqrt(mix(vec3<f32>(1.0), left * left, kept)), 1.0);
}

@fragment
fn fs_soft_shade(input: FullscreenOutput) -> @location(0) vec4<f32> {
	return soft_shade(input.clip.xy, textureLoad(depth_single, vec2<i32>(input.clip.xy), 0));
}

@fragment
fn fs_soft_shade_samples(input: FullscreenOutput) -> @location(0) vec4<f32> {
	return soft_shade(input.clip.xy, textureLoad(depth_samples, vec2<i32>(input.clip.xy), 0).x);
}
