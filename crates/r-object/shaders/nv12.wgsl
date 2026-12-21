// Finished display RGB to limited-range BT.709. Each invocation owns one packed word;
// no two invocations write different bytes of the same storage-buffer word.
struct Settings {
	width: u32,
	height: u32,
	flatten: u32,
	measure: u32,
}

struct Stats {
	sum: atomic<u32>,
	bright: atomic<u32>,
	near_white: atomic<u32>,
	pad: atomic<u32>,
}

@group(0) @binding(0) var image: texture_2d<f32>;
@group(0) @binding(1) var<storage, read_write> output: array<u32>;
@group(0) @binding(2) var<uniform> settings: Settings;
@group(0) @binding(3) var<storage, read_write> stats: Stats;

var<workgroup> wg_sum: atomic<u32>;
var<workgroup> wg_bright: atomic<u32>;
var<workgroup> wg_white: atomic<u32>;

fn rgb(position: vec2<u32>) -> vec3<f32> {
	let pixel = vec4<u32>(round(textureLoad(image, vec2<i32>(position), 0) * 255.0));
	if settings.flatten != 0u {
		// Preserve the integer alpha flattening used by the RGBA MP4 path.
		return vec3<f32>((pixel.rgb * pixel.a + vec3<u32>(127u)) / 255u);
	}
	return vec3<f32>(pixel.rgb);
}

fn luma(value: vec3<f32>) -> f32 {
	return dot(value, vec3<f32>(0.2126, 0.7152, 0.0722));
}

fn byte(value: f32) -> u32 {
	return u32(clamp(floor(value + 0.5), 0.0, 255.0));
}

fn near_white_yuv(y: u32, u: u32, v: u32) -> bool {
	if u == 128u && v == 128u {
		return y >= 214u;
	}
	let l = (f32(y) - 16.0) * (255.0 / 219.0);
	let blue = l + (f32(u) - 128.0) * (255.0 * 1.8556 / 224.0);
	let red = l + (f32(v) - 128.0) * (255.0 * 1.5748 / 224.0);
	let green = (l - 0.2126 * red - 0.0722 * blue) / 0.7152;
	return red >= 229.5 && green >= 229.5 && blue >= 229.5;
}

fn account_pixel(c: vec3<f32>, u: u32, v: u32, sum: ptr<function, u32>, bright: ptr<function, u32>, white: ptr<function, u32>) {
	let y = byte(16.0 + luma(c) * (219.0 / 255.0));
	*sum += clamp(y, 16u, 235u);
	if y >= 192u {
		*bright += 1u;
		if y >= 214u && near_white_yuv(y, u, v) {
			*white += 1u;
		}
	}
}

fn chroma(pair: u32, sum: ptr<function, u32>, bright: ptr<function, u32>, white: ptr<function, u32>) -> u32 {
	if pair >= settings.width * settings.height / 4u {
		return 0u;
	}
	let position = vec2<u32>(pair % (settings.width / 2u), pair / (settings.width / 2u)) * 2u;
	let c00 = rgb(position);
	let c10 = rgb(position + vec2<u32>(1u, 0u));
	let c01 = rgb(position + vec2<u32>(0u, 1u));
	let c11 = rgb(position + vec2<u32>(1u, 1u));
	let average = (c00 + c10 + c01 + c11) * 0.25;
	let y = luma(average);
	let u = byte(128.0 + (average.b - y) * (224.0 / (255.0 * 1.8556)));
	let v = byte(128.0 + (average.r - y) * (224.0 / (255.0 * 1.5748)));
	if settings.measure != 0u {
		account_pixel(c00, u, v, sum, bright, white);
		account_pixel(c10, u, v, sum, bright, white);
		account_pixel(c01, u, v, sum, bright, white);
		account_pixel(c11, u, v, sum, bright, white);
	}
	return u | (v << 8u);
}

@compute @workgroup_size(64)
fn convert(@builtin(global_invocation_id) invocation: vec3<u32>, @builtin(local_invocation_index) lane: u32) {
	// Both barriers stand outside any branch: the software adapter (WARP) crashes in its own code when the one
	// after the conversion is inside the `measure` branch, uniform as that branch is. Without `measure` the
	// counts stay 0, so nothing is added.
	if lane == 0u {
		atomicStore(&wg_sum, 0u);
		atomicStore(&wg_bright, 0u);
		atomicStore(&wg_white, 0u);
	}
	workgroupBarrier();
	var local_sum = 0u;
	var local_bright = 0u;
	var local_white = 0u;
	// Dispatch in rows of at most 256 workgroups, also supporting large output sizes.
	let word = invocation.x + invocation.y * 16384u;
	let pixels = settings.width * settings.height;
	if word < (pixels * 3u / 2u + 3u) / 4u {
		if word < pixels / 4u {
			var packed = 0u;
			for (var index = 0u; index < 4u; index++) {
				let pixel = word * 4u + index;
				let value = rgb(vec2<u32>(pixel % settings.width, pixel / settings.width));
				packed |= byte(16.0 + luma(value) * (219.0 / 255.0)) << (index * 8u);
			}
			output[word] = packed;
		} else {
			let pair = (word - pixels / 4u) * 2u;
			let first = chroma(pair, &local_sum, &local_bright, &local_white);
			let second = chroma(pair + 1u, &local_sum, &local_bright, &local_white);
			output[word] = first | (second << 16u);
		}
	}
	if local_sum != 0u {
		atomicAdd(&wg_sum, local_sum);
	}
	if local_bright != 0u {
		atomicAdd(&wg_bright, local_bright);
	}
	if local_white != 0u {
		atomicAdd(&wg_white, local_white);
	}
	workgroupBarrier();
	if lane == 0u {
		let s = atomicLoad(&wg_sum);
		if s != 0u {
			atomicAdd(&stats.sum, s);
		}
		let b = atomicLoad(&wg_bright);
		if b != 0u {
			atomicAdd(&stats.bright, b);
		}
		let w = atomicLoad(&wg_white);
		if w != 0u {
			atomicAdd(&stats.near_white, w);
		}
	}
}

// Single-pass 4x2 tile conversion for dimensions with width % 4 == 0 and height % 2 == 0:
// reads every pixel once (halving texture bandwidth) and reduces stats in shared memory without workgroup atomics.
var<workgroup> red_sum: array<u32, 64>;
var<workgroup> red_bright: array<u32, 64>;
var<workgroup> red_white: array<u32, 64>;

fn luma_byte(value: vec3<f32>) -> u32 {
	return byte(16.0 + luma(value) * (219.0 / 255.0));
}

fn account_y(y: u32, u: u32, v: u32, sum: ptr<function, u32>, bright: ptr<function, u32>, white: ptr<function, u32>) {
	*sum += clamp(y, 16u, 235u);
	if y >= 192u {
		*bright += 1u;
		if y >= 214u && near_white_yuv(y, u, v) {
			*white += 1u;
		}
	}
}

@compute @workgroup_size(8, 8, 1)
fn convert_4x2(@builtin(global_invocation_id) gid: vec3<u32>, @builtin(local_invocation_index) lane: u32) {
	let cols = settings.width / 4u;
	let rows = settings.height / 2u;
	var local_sum = 0u;
	var local_bright = 0u;
	var local_white = 0u;
	if gid.x < cols && gid.y < rows {
		let x = gid.x * 4u;
		let y = gid.y * 2u;
		let c00 = rgb(vec2<u32>(x, y));
		let c10 = rgb(vec2<u32>(x + 1u, y));
		let c20 = rgb(vec2<u32>(x + 2u, y));
		let c30 = rgb(vec2<u32>(x + 3u, y));
		let c01 = rgb(vec2<u32>(x, y + 1u));
		let c11 = rgb(vec2<u32>(x + 1u, y + 1u));
		let c21 = rgb(vec2<u32>(x + 2u, y + 1u));
		let c31 = rgb(vec2<u32>(x + 3u, y + 1u));
		let y00 = luma_byte(c00);
		let y10 = luma_byte(c10);
		let y20 = luma_byte(c20);
		let y30 = luma_byte(c30);
		let y01 = luma_byte(c01);
		let y11 = luma_byte(c11);
		let y21 = luma_byte(c21);
		let y31 = luma_byte(c31);
		let y_row0 = y * cols + gid.x;
		output[y_row0] = y00 | (y10 << 8u) | (y20 << 16u) | (y30 << 24u);
		output[y_row0 + cols] = y01 | (y11 << 8u) | (y21 << 16u) | (y31 << 24u);
		let avg0 = (c00 + c10 + c01 + c11) * 0.25;
		let ly0 = luma(avg0);
		let u0 = byte(128.0 + (avg0.b - ly0) * (224.0 / (255.0 * 1.8556)));
		let v0 = byte(128.0 + (avg0.r - ly0) * (224.0 / (255.0 * 1.5748)));
		let avg1 = (c20 + c30 + c21 + c31) * 0.25;
		let ly1 = luma(avg1);
		let u1 = byte(128.0 + (avg1.b - ly1) * (224.0 / (255.0 * 1.8556)));
		let v1 = byte(128.0 + (avg1.r - ly1) * (224.0 / (255.0 * 1.5748)));
		let uv_base = (settings.width * settings.height) / 4u;
		output[uv_base + gid.y * cols + gid.x] = u0 | (v0 << 8u) | (u1 << 16u) | (v1 << 24u);
		if settings.measure != 0u {
			account_y(y00, u0, v0, &local_sum, &local_bright, &local_white);
			account_y(y10, u0, v0, &local_sum, &local_bright, &local_white);
			account_y(y01, u0, v0, &local_sum, &local_bright, &local_white);
			account_y(y11, u0, v0, &local_sum, &local_bright, &local_white);
			account_y(y20, u1, v1, &local_sum, &local_bright, &local_white);
			account_y(y30, u1, v1, &local_sum, &local_bright, &local_white);
			account_y(y21, u1, v1, &local_sum, &local_bright, &local_white);
			account_y(y31, u1, v1, &local_sum, &local_bright, &local_white);
		}
	}
	red_sum[lane] = local_sum;
	red_bright[lane] = local_bright;
	red_white[lane] = local_white;
	workgroupBarrier();
	for (var stride = 32u; stride > 0u; stride >>= 1u) {
		if lane < stride {
			red_sum[lane] += red_sum[lane + stride];
			red_bright[lane] += red_bright[lane + stride];
			red_white[lane] += red_white[lane + stride];
		}
		workgroupBarrier();
	}
	if lane == 0u {
		if red_sum[0] != 0u {
			atomicAdd(&stats.sum, red_sum[0]);
		}
		if red_bright[0] != 0u {
			atomicAdd(&stats.bright, red_bright[0]);
		}
		if red_white[0] != 0u {
			atomicAdd(&stats.near_white, red_white[0]);
		}
	}
}

// Fused ResolveOpaque + 4x2 NV12 + brightness stats for mobile opaque MP4 frames:
// skips the intermediate Rgba8Unorm render pass and its 7.4 MB DRAM round-trip.
struct ResolveNv12Settings {
	width: u32,
	height: u32,
	measure: u32,
	bloom_on: u32,
	exposure: f32,
	bloom_weight: f32,
	bloom_inv_w: f32,
	bloom_inv_h: f32,
}

@group(0) @binding(4) var bloom_tex: texture_2d<f32>;
@group(0) @binding(5) var bloom_samp: sampler;
@group(0) @binding(6) var<uniform> rsettings: ResolveNv12Settings;

const TONE_A: f32 = 2.86323;
const TONE_C: f32 = 1.98625;
const TONE_D: f32 = 2.29460;
const TONE_E: f32 = -0.12587;
const TONE_SCALE: f32 = 1.0098;
const TONE_SHOULDER_X: f32 = 2.1313;
const TONE_SHOULDER_START: f32 = 0.793171;
const TONE_CEILING: f32 = 1.00999;
const TONE_SHOULDER_K: f32 = 0.32012;
const TONE_SHOULDER_POWER: f32 = 2.07968;

// Branchless degree 2/2 rational approximation to saturate(sqrt(tonemap_default(color))):
// matches exact sqrt(tonemap_default(x)) within 0.00115 (0.29 / 255) across [0, 30] with zero sqrt or branches.
fn tonemap_shown(color: v3h) -> v3h {
	let x = max(color, v3h(hf(0.0)));
	return clamp((x * (hf(1.714482) + hf(0.706589) * x)) / (hf(1.0) + x * (hf(1.642047) + hf(0.705492) * x)), v3h(hf(0.0)), v3h(hf(1.0)));
}

struct Nv12Vertex {
	@builtin(position) clip: vec4<f32>,
	@location(0) uv: vec2<f32>,
}

// Fragment-shader fused ResolveOpaque -> NV12 (R8Unorm Y + Rg8Unorm UV) for tile-based mobile GPUs:
// avoids both the intermediate Rgba8Unorm render pass and compute register spill.
@vertex
fn vs_nv12(@builtin(vertex_index) index: u32) -> Nv12Vertex {
	let x = f32((index & 1u) << 2u) - 1.0;
	let y = 1.0 - f32((index & 2u) << 1u);
	var out: Nv12Vertex;
	out.clip = vec4<f32>(x, y, 0.0, 1.0);
	out.uv = vec2<f32>(x * 0.5 + 0.5, 0.5 - y * 0.5);
	return out;
}

@fragment
fn fs_resolve_y(input: Nv12Vertex) -> @location(0) vec4<f32> {
	let p = v3h(textureSampleLevel(image, bloom_samp, input.uv, 0.0).rgb);
	var light = p * p * hf(rsettings.exposure);
	if (rsettings.bloom_on != 0u) {
		light += v3h(textureSampleLevel(bloom_tex, bloom_samp, input.uv, 0.0).rgb) * hf(rsettings.bloom_weight);
	}
	let c = tonemap_shown(light);
	let ly = dot(c, v3h(hf(0.2126), hf(0.7152), hf(0.0722)));
	let y = (hf(16.0) + ly * hf(219.0)) * hf(1.0 / 255.0);
	return vec4<f32>(f32(y), 0.0, 0.0, 1.0);
}

@fragment
fn fs_resolve_uv(input: Nv12Vertex) -> @location(0) vec4<f32> {
	let p = v3h(textureSampleLevel(image, bloom_samp, input.uv, 0.0).rgb);
	var light = p * p * hf(rsettings.exposure);
	if (rsettings.bloom_on != 0u) {
		light += v3h(textureSampleLevel(bloom_tex, bloom_samp, input.uv, 0.0).rgb) * hf(rsettings.bloom_weight);
	}
	let avg = tonemap_shown(light);
	let y = dot(avg, v3h(hf(0.2126), hf(0.7152), hf(0.0722)));
	let u = (hf(128.0) + (avg.b - y) * hf(224.0 / 1.8556)) * hf(1.0 / 255.0);
	let v = (hf(128.0) + (avg.r - y) * hf(224.0 / 1.5748)) * hf(1.0 / 255.0);
	return vec4<f32>(f32(u), f32(v), 0.0, 1.0);
}
