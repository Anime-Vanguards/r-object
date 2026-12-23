// The depth DepthOfFieldEffect blurs a pixel by (reversed: 0 where nothing is drawn): the farthest of the pixel's samples,
// so that a pixel an outline crosses blurs as what lies behind it (render::post DOF_FAR_REACH). Where the single-sampled
// depth is nearer than every sample, a see-through part that writes depth stands there, which the samples do not hold yet.
// The near blur goes by the nearest of them (post.wgsl dof_near_amount): a pixel a near outline crosses blurs with what is near.

// read as a float texture, as ao.wgsl's depth_samples
@group(0) @binding(0) var depth_samples: texture_multisampled_2d<f32>;
@group(0) @binding(1) var depth_single: texture_depth_2d;

@fragment
fn fs_field_depth(input: FullscreenOutput) -> @builtin(frag_depth) f32 {
	let pixel = vec2<i32>(input.clip.xy);
	var farthest = 1.0;
	var nearest = 0.0;
	for (var s = 0; s < i32(textureNumSamples(depth_samples)); s++) {
		let depth = textureLoad(depth_samples, pixel, s).x;
		farthest = min(farthest, depth);
		nearest = max(nearest, depth);
	}
	let single = textureLoad(depth_single, pixel, 0);
	return select(farthest, single, single > nearest);
}

@fragment
fn fs_field_near_depth(input: FullscreenOutput) -> @builtin(frag_depth) f32 {
	let pixel = vec2<i32>(input.clip.xy);
	var nearest = textureLoad(depth_single, pixel, 0);
	for (var s = 0; s < i32(textureNumSamples(depth_samples)); s++) {
		nearest = max(nearest, textureLoad(depth_samples, pixel, s).x);
	}
	return nearest;
}
