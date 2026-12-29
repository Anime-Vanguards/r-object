// Per-16x16-tile maximum (nearest, reversed-Z) opaque depth grid for water reflections (`mesh.wgsl` `water_scene`).
//
// Each 8x8 workgroup reads a 16x16 pixel block of `scene_depth` (2x2 pixels per thread), reduces its maximum depth in
// shared memory, and writes:
//   - tiles [8 .. 8 + w16 * h16]: exact maximum depth per 16x16 tile (`bitcast<u32>(dmax)`, 0 where empty)
//   - header [0..8]: w16, h16, w16 - min_x, h16 - min_y, max_x + 1, max_y + 1, global max_depth bits, valid (1)
//
// Non-negative IEEE-754 floats preserve order when bitcast to u32, so `atomicMax` finds the exact global maximum depth.
// The output buffer is cleared to zero with `CommandEncoder::clear_buffer` before dispatch, so empty tiles perform no
// global memory writes. Only workgroups covering the CPU-projected screen rectangle of mirrorable opaque draws run.

struct WaterDepthParams {
	// xy: first 16x16 workgroup covered by opaque draws; zw: 16x16 grid dimensions (w16, h16)
	origin_grid: vec4<u32>,
	// xy: scene_depth dimensions in pixels; zw: unused
	extent: vec4<u32>,
}

@group(0) @binding(0) var<uniform> params: WaterDepthParams;
@group(0) @binding(1) var scene_depth: texture_depth_2d;
@group(0) @binding(2) var<storage, read_write> grid: array<atomic<u32>>;

var<workgroup> smax: array<f32, 64>;

fn load_depth(x: u32, y: u32, w: u32, h: u32) -> f32 {
	if (x < w && y < h) {
		return max(textureLoad(scene_depth, vec2<i32>(i32(x), i32(y)), 0), 0.0);
	}
	return 0.0;
}

@compute @workgroup_size(8, 8, 1)
fn cs_water_depth(
	@builtin(workgroup_id) wg_id: vec3<u32>,
	@builtin(local_invocation_id) lid: vec3<u32>,
	@builtin(local_invocation_index) local_idx: u32,
) {
	let wg = wg_id.xy + params.origin_grid.xy;
	let w = params.extent.x;
	let h = params.extent.y;
	let px = wg.x * 16u + lid.x * 2u;
	let py = wg.y * 16u + lid.y * 2u;
	let d0 = max(load_depth(px, py, w, h), load_depth(px + 1u, py, w, h));
	let d1 = max(load_depth(px, py + 1u, w, h), load_depth(px + 1u, py + 1u, w, h));
	smax[local_idx] = max(d0, d1);
	workgroupBarrier();
	if (local_idx < 32u) {
		smax[local_idx] = max(smax[local_idx], smax[local_idx + 32u]);
	}
	workgroupBarrier();
	if (local_idx < 16u) {
		smax[local_idx] = max(smax[local_idx], smax[local_idx + 16u]);
	}
	workgroupBarrier();
	if (local_idx < 8u) {
		smax[local_idx] = max(smax[local_idx], smax[local_idx + 8u]);
	}
	workgroupBarrier();
	if (local_idx < 4u) {
		smax[local_idx] = max(smax[local_idx], smax[local_idx + 4u]);
	}
	workgroupBarrier();
	if (local_idx < 2u) {
		smax[local_idx] = max(smax[local_idx], smax[local_idx + 2u]);
	}
	workgroupBarrier();
	if (local_idx == 0u) {
		let w16 = params.origin_grid.z;
		let h16 = params.origin_grid.w;
		let dmax = max(smax[0u], smax[1u]);
		if (dmax > 0.0 && wg.x < w16 && wg.y < h16) {
			let bits = bitcast<u32>(dmax);
			atomicStore(&grid[8u + wg.y * w16 + wg.x], bits);
			let rx = w16 - wg.x;
			let ry = h16 - wg.y;
			if (atomicLoad(&grid[2u]) < rx) {
				atomicMax(&grid[2u], rx);
			}
			if (atomicLoad(&grid[3u]) < ry) {
				atomicMax(&grid[3u], ry);
			}
			if (atomicLoad(&grid[4u]) < wg.x + 1u) {
				atomicMax(&grid[4u], wg.x + 1u);
			}
			if (atomicLoad(&grid[5u]) < wg.y + 1u) {
				atomicMax(&grid[5u], wg.y + 1u);
			}
			if (atomicLoad(&grid[6u]) < bits) {
				atomicMax(&grid[6u], bits);
			}
		}
		if (wg_id.x == 0u && wg_id.y == 0u) {
			atomicStore(&grid[0u], w16);
			atomicStore(&grid[1u], h16);
			atomicStore(&grid[7u], 1u);
		}
	}
}
