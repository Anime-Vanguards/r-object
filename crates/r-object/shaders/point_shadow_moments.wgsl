// Point and spot lights' shadow moments (lights.wgsl `point_light_shadow`), fused into one streaming
// compute pass over all faces in parallel using workgroup shared memory: each workgroup walks down a
// 32x64 moment tile four moment rows at a time, averaging each moment texel's depth texels' warped
// moments once into a small row buffer, blurring the row with the face's Gaussian into a 32-row ring
// buffer, and blurring finished columns of the ring straight into the output array layer. Matches
// shadow_blur.wgsl's `fs_point_shadow_rows` + `fs_point_shadow_cols` without intermediate row-target VRAM
// traffic or per-face render-pass barriers.

const POINT_SHADOW_WARP: f32 = 15.0;
const TILE_W: u32 = 32u;
const TILE_H: u32 = 64u;
const STEP_Y: u32 = 4u;
// the Gaussian's reach each way in moment texels this pass takes (render::point_light_moments draws a face
// whose reach is longer with the fragment passes), the row buffer's width TILE_W + 2 POINT_SHADOW_MAX_REACH
// and the ring's rows, at least 2 POINT_SHADOW_MAX_REACH + 1 + STEP_Y
const POINT_SHADOW_MAX_REACH: i32 = 13;
const MAX_SRC_W: u32 = 58u;
const RING_H: u32 = 32u;

struct PointShadowFace {
	// near, far, range, the Gaussian's sigma in moment texels
	params: vec4<f32>,
	// map_size, moment_size, depth_layer, out_layer
	layers: vec4<u32>,
	// xy the tile (TILE_W x TILE_H moment texels) the dispatch's first workgroup takes: a live view's kept face
	// computes again only the tiles its changed depth reaches (render::kept_shadows), each texel as the whole
	// face's dispatch computes it
	tile: vec4<u32>,
}

@group(0) @binding(0) var<storage, read> faces: array<PointShadowFace>;
@group(0) @binding(1) var light_depth_array: texture_depth_2d_array;
@group(0) @binding(2) var point_moments: texture_storage_2d_array<rgba32float, write>;

var<workgroup> row_w: array<vec4<f32>, 232>;  // STEP_Y * MAX_SRC_W (3.6 KB)
var<workgroup> ring: array<vec4<f32>, 1024>;  // RING_H * TILE_W (16 KB; both: gpu.rs POINT_MOMENTS_WORKGROUP_BYTES)

// The Gaussian's reach each way and its weight `offset` moment texels from the middle (shadow_blur.wgsl's alike)
fn point_shadow_reach(sigma: f32) -> i32 {
	return i32(ceil(2.4 * sigma));
}

fn point_shadow_gauss(offset: i32, sigma: f32) -> f32 {
	let d = f32(offset) / sigma;
	return exp(-0.5 * d * d);
}

// The warped moments (w, w², v, v²; shadow_blur.wgsl `point_shadow_warp`) averaged over the depth texels moment texel `texel` covers
fn point_shadow_texel(texel: vec2<i32>, face: PointShadowFace) -> vec4<f32> {
	let scale = i32(face.layers.x / face.layers.y);
	let last = i32(face.layers.x) - 1;
	let near = face.params.x;
	let far = face.params.y;
	let range = face.params.z;
	var sum = vec4<f32>(0.0);
	for (var y = 0; y < scale; y++) {
		for (var x = 0; x < scale; x++) {
			let at = clamp(texel * scale + vec2<i32>(x, y), vec2<i32>(0), vec2<i32>(last));
			let stored = textureLoad(light_depth_array, at, i32(face.layers.z), 0);
			let z = select(min(far * near / (far - stored * (far - near)) / range, 1.0), 1.0, stored >= 1.0);
			let w = -exp(-POINT_SHADOW_WARP * z);
			let v = exp(POINT_SHADOW_WARP * (z - 1.0));
			sum += vec4<f32>(w, w * w, v, v * v);
		}
	}
	return sum / f32(scale * scale);
}

@compute @workgroup_size(32, 4, 1)
fn cs_point_shadow_moments(
	@builtin(workgroup_id) wg_id: vec3<u32>,
	@builtin(local_invocation_id) lid: vec3<u32>,
) {
	let face = faces[wg_id.z];
	let moment_size_i = i32(face.layers.y);
	let out_layer = i32(face.layers.w);
	let sigma = max(face.params.w, 1e-3);
	let reach = min(point_shadow_reach(sigma), POINT_SHADOW_MAX_REACH);
	var norm = 0.0;
	for (var d = -reach; d <= reach; d++) {
		norm += point_shadow_gauss(d, sigma);
	}

	let mx0 = i32((wg_id.x + face.tile.x) * TILE_W);
	let my0 = i32((wg_id.y + face.tile.y) * TILE_H);
	let my_end = min(my0 + i32(TILE_H), moment_size_i);
	let x_base = mx0 - reach;
	let y_base = my0 - reach;
	let src_w = TILE_W + u32(2 * reach);
	let src_h = u32(my_end - my0 + 2 * reach);

	let mx = mx0 + i32(lid.x);
	let mx_valid = mx < moment_size_i;
	let row_off = lid.y * MAX_SRC_W;
	let steps = (src_h + STEP_Y - 1u) / STEP_Y;
	var next_my = my0;

	for (var step = 0u; step < steps; step++) {
		let sy_base = step * STEP_Y;
		let sy = sy_base + lid.y;
		if (sy < src_h) {
			let py = clamp(y_base + i32(sy), 0, moment_size_i - 1);
			for (var sx = lid.x; sx < src_w; sx += TILE_W) {
				let px = clamp(x_base + i32(sx), 0, moment_size_i - 1);
				row_w[row_off + sx] = point_shadow_texel(vec2<i32>(px, py), face);
			}
		}
		workgroupBarrier();

		if (sy < src_h && mx_valid) {
			var sum = vec4<f32>(0.0);
			for (var d = -reach; d <= reach; d++) {
				sum += point_shadow_gauss(d, sigma) * row_w[row_off + u32(i32(lid.x) + reach + d)];
			}
			ring[(sy & (RING_H - 1u)) * TILE_W + lid.x] = sum / norm;
		}
		workgroupBarrier();

		let y_hi_done = y_base + i32(min(sy_base + STEP_Y, src_h)) - 1;
		let my = next_my + i32(lid.y);
		if (my < my_end && my + reach <= y_hi_done && mx_valid) {
			var sum = vec4<f32>(0.0);
			for (var d = -reach; d <= reach; d++) {
				let s = u32(my + d - y_base);
				sum += point_shadow_gauss(d, sigma) * ring[(s & (RING_H - 1u)) * TILE_W + lid.x];
			}
			textureStore(point_moments, vec2<i32>(mx, my), out_layer, sum / norm);
		}
		for (var r = 0; r < 4; r++) {
			if (next_my < my_end && next_my + reach <= y_hi_done) {
				next_my += 1;
			}
		}
	}
}

@compute @workgroup_size(16, 8, 1)
fn cs_point_shadow_empty(@builtin(global_invocation_id) gid: vec3<u32>) {
	let face = faces[gid.z];
	if (gid.x < face.layers.y && gid.y < face.layers.y) {
		let w = -exp(-POINT_SHADOW_WARP);
		textureStore(point_moments, vec2<i32>(gid.xy), i32(face.layers.w), vec4<f32>(w, w * w, 1.0, 1.0));
	}
}
