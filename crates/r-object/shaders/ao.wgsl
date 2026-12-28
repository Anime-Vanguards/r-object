// Screen-space ambient occlusion in the manner of the open literature (a spiral of samples against the pixel's plane with
// a range falloff, a depth-aware blur, a joint bilateral upsampling), its figures measured on Roblox's pictures
// (render::ao). The opaque parts' depth, the farthest of a pixel's 4 samples, halved to the farthest of 2 x 2 pixels;
// the occlusion of each half-resolution pixel by a spiral of samples turned per pixel; the results blurred at half
// resolution; then each pixel's of the four round it, by their distance and depth. The surfaces' flat ambient and sky
// light take its square (mesh.wgsl kept_light).

struct AoParams {
	// xyz the camera's forward, w its near plane
	forward: vec4<f32>,
	// xyz what a unit of ndc x adds to the ray through a pixel (one stud deep), w the disk's radius
	// (half-resolution pixels)
	right: vec4<f32>,
	// xyz what a unit of ndc y adds, w the strength
	up: vec4<f32>,
	// x how much lower a sample counts than it is over the pixel's plane (studs a stud of view depth), y the reach (studs),
	// z the cosine up to which one counts nothing, w the ways each place is seen: 4 quarter turns, 2 opposite ones or 1
	params: vec4<f32>,
	// x the power on a sample's cosine over the one up to which it counts nothing; y the difference in depth that counts as none, z the fade's
	// view depth and w its width (studs)
	extra: vec4<f32>,
	// x the weight no occlusion has in the last pass (1 / stud); y and z how alike two steps in 1 / depth are over which the blur goes
	// on (`runs_on`), y in 1 / stud^2; w how much less a sample counts the less of the normal lies in its
	// slice, 0 for a view of one frame (`one_frame`)
	across: vec4<f32>,
	// x the camera's near plane over its far one, 0 without one; y the frames of a Roblox client a result stands for, 1 or 24; z the power
	// of a sample's place along the spiral in its distance; w how much more one straight up or down counts than one to the side
	planes: vec4<f32>,
}

// each pixel's surface depth (the prepass's, the farthest covered sample's with several; 0: none)
@group(0) @binding(0) var depths: texture_2d<f32>;
// the half-resolution normals (fs_ao); the surfaces' for the kept occlusion's tiles (cs_ao_changed, cs_ao_keep)
@group(0) @binding(1) var normals: texture_2d<f32>;
@group(0) @binding(2) var<uniform> ao: AoParams;
// the half-resolution results: the disk's (fs_ao_blur), or the blurred ones (fs_ao_up)
@group(0) @binding(3) var occlusion: texture_2d<f32>;
// the multisampled prepass (fs_ao_resolve); its depth read as a float texture, as Mali-G71's Vulkan driver
// fails to make any pipeline that reads a multisampled depth texture
@group(0) @binding(5) var depth_samples: texture_multisampled_2d<f32>;
@group(0) @binding(6) var normal_samples: texture_multisampled_2d<f32>;
// 1 over the half-resolution view depth (0: no surface)
@group(0) @binding(7) var half_depths: texture_2d<f32>;
@group(0) @binding(8) var nearest: sampler;

// how deep a sample's point lies at most (studs): one among pixels no surface covers
const FARTHEST: f32 = 5000.0;

// the view depth of a reversed depth above 0
fn view_depth(depth: f32) -> f32 {
	return ao.forward.w / depth;
}

// the point `depth` deep that shows at `at` (pixels) in a picture of `size`, the eye at the origin
fn point(at: vec2<f32>, size: vec2<f32>, depth: f32) -> vec3<f32> {
	return (ao.forward.xyz + ao.right.xyz * (at.x / size.x * 2.0 - 1.0) + ao.up.xyz * (1.0 - at.y / size.y * 2.0)) * depth;
}

// The planes of the depth the occlusion works on (studs): the documented Camera.NearPlaneZ, and the far one
const NEAR_PLANE: f32 = 0.1;
const FAR_PLANE: f32 = 100000.0;

// An inverse view depth as the occlusion's passes hold it: the reversed depth between those planes cut to a 16-bit float's 10
// bits, 0.05 studs apart at 50 studs and 0.35 at 540 (the stripes on the far floor of the scene board's camera/fov-1).
fn held(inverse: f32) -> f32 {
	let reversed = NEAR_PLANE * inverse - NEAR_PLANE / FAR_PLANE;
	return (bitcast<f32>(bitcast<u32>(reversed) & 0xffffe000u) + NEAR_PLANE / FAR_PLANE) / NEAR_PLANE;
}

// A view depth as the blur and the last pass hold it, in units of 1000 studs cut to a 16-bit float as well: 0.008 studs apart at 12
// studs, 0.24 at 400. A half-resolution pixel's comes from the reversed depth it holds, a pixel's own from its whole one. On a surface that
// faces the camera the two are the same at about half of all distances and a step apart at the others, which costs it some shade there:
// by calculation 2 % at 12 studs, 6 % at 36, a third at 401, none at 400.
fn stored(depth: f32) -> f32 {
	return bitcast<f32>(bitcast<u32>(depth / 1000.0) & 0xffffe000u) * 1000.0;
}

// The half-resolution depth and normal: the farthest of a half-resolution pixel's 2 x 2 pixels, with its normal
struct AoHalf {
	@location(0) depth: vec4<f32>,
	@location(1) normal: vec4<f32>,
}

// The direction of the surface that `pixel` shows, at the point p: of the two neighbours on each diagonal the step to the one nearer to
// it in depth, and the cross product of the two steps. (None where a diagonal has no surface: a pixel alone before the sky.)
fn direction(pixel: vec2<i32>, size: vec2<i32>, p: vec3<f32>) -> vec3<f32> {
	let own = textureLoad(depths, pixel, 0).x;
	var steps = array<vec3<f32>, 2>(vec3<f32>(0.0), vec3<f32>(0.0));
	for (var diagonal = 0; diagonal < 2; diagonal++) {
		let way = vec2<i32>(1, 1 - diagonal * 2);
		var least = 1e9;
		for (var side = 1; side >= -1; side -= 2) {
			let at = pixel + way * side;
			if (any(at < vec2<i32>(0)) || any(at >= size)) {
				continue;
			}
			let there = textureLoad(depths, at, 0).x;
			if (there > 0.0 && abs(there - own) < least) {
				least = abs(there - own);
				steps[diagonal] = (point(vec2<f32>(at) + 0.5, vec2<f32>(size), view_depth(there)) - p) * f32(side);
			}
		}
	}
	return cross(steps[0], steps[1]);
}

@fragment
fn fs_ao_half(input: FullscreenOutput) -> AoHalf {
	let size = vec2<i32>(textureDimensions(depths));
	// (a half-resolution pixel stands for the second and third pixel from its start, not the first two)
	let first = vec2<i32>(input.clip.xy) * 2 + 1;
	// Lower left, lower right, upper right, upper left, as a gather returns them. Reversed depth: 0 uncovered, smaller further
	var there = vec4<f32>(0.0);
	for (var i = 0; i < 4; i++) {
		there[i] = textureLoad(depths, min(first + vec2<i32>(i32(i == 1 || i == 2), i32(i < 2)), size - 1), 0).x;
	}
	let farthest = min(min(there.x, there.y), min(there.z, there.w));
	// Of equally far ones, as beside each other on a level floor, the first counts: the direction is read round it. A graphics card draws a level
	// row with one depth, the software renderer (SOFTWARE, set by render::pipelines) with depths up to a last bit apart, so there two last bits
	// still count as equal. On a card too they would move a few pixels of many pictures.
	let equally_far = farthest * select(1.0, 1.00000024, SOFTWARE);
	var chosen = first;
	for (var i = 3; i >= 0; i--) {
		if (there[i] <= equally_far) {
			chosen = min(first + vec2<i32>(i32(i == 1 || i == 2), i32(i < 2)), size - 1);
		}
	}
	var output: AoHalf;
	output.depth = vec4<f32>(0.0);
	output.normal = vec4<f32>(0.0);
	if (farthest > 0.0) {
		let depth = view_depth(farthest);
		let p = point(vec2<f32>(chosen) + 0.5, vec2<f32>(size), depth);
		let n = direction(chosen, size, p);
		output.depth.x = held(1.0 / depth);
		output.normal = vec4<f32>(n / max(length(n), 1e-20), 1.0);
	}
	return output;
}

// Results are held in 8-bit steps: a pixel's own is rounded to the nearest, so the last traces of a halo go.
fn nearest_step(a: f32) -> f32 {
	return floor(a * 255.0 + 0.5) / 255.0;
}
// Whether a result stands for a client's settled frames: then every pass rounds to the nearest (on a floor, rows between two half-resolution
// ones show it). One frame's results are cut instead, which makes up for some of what the settling darkens.
fn is_settled() -> bool {
	return ao.planes.y > 1.0;
}
fn cut(a: f32) -> f32 {
	return select(floor(a * 255.0 + 0.001) / 255.0, nearest_step(a), is_settled());
}
// The same for an average of results: one frame's, of equal results below 1, comes out a step lower too (grey walls behind bars and plates).
fn cut_average(a: f32) -> f32 {
	return select(select(floor(a * 255.0 - 0.002) / 255.0, 1.0, a > 0.99999), nearest_step(a), is_settled());
}
// The disk's result as the blur takes it: a settled one as the 16-bit floats hold it
fn unblurred(a: f32) -> f32 {
	return select(nearest_step(a), a, is_settled());
}
// a^power, a at least 0 (1: a itself, not a rounding off it)
fn raised(a: f32, power: f32) -> f32 {
	if (power == 1.0 || a <= 0.0) {
		return a;
	}
	return pow(a, power);
}

const SAMPLES: i32 = 16;
// how close to its own point a pixel samples (half-resolution pixels): never on it, where a sample has no direction
const CLOSEST: f32 = 0.005;
// the order in which 4 x 4 pixels share a sample's step along the spiral (Bayer 1973)
const ORDER: array<f32, 16> = array<f32, 16>(0.0, 8.0, 2.0, 10.0, 12.0, 4.0, 14.0, 6.0, 3.0, 11.0, 1.0, 9.0, 15.0, 7.0, 13.0, 5.0);
// the angle from one place of the spiral to the next: half a turn less the golden angle, pi (3 - sqrt 5)
const TURN: f32 = 0.7416294;
// the angle of the spiral's start
const START: f32 = 0.7058;

// The occlusion of a half-resolution pixel C with normal n: each sample's point P counts as if t studs lower than it
// is over the pixel's plane, t growing with the view depth, v = P - n t - C, c the cosine of v with n:
// A = max(0, 1 - strength mean(max(0, c - bias)^bend max(0, 1 - (|v| / reach)^2))), faded out with the view depth. The samples lie at 16
// places along a spiral, as far out as the share of the 16 to a power near 1, each seen in `turns` ways, the places shifted per pixel; a
// sample's depth is read between
// the four half-resolution pixels round it, bilinearly in 1 over the depth (as a depth buffer's values lie). One past the right
// or bottom edge lies at the last place inside, which is two half-resolution pixels before the picture ends (measured to a quarter of a
// pixel on the right; why isn't known). One past the left or top edge stays where it is, at the depth of the outermost pixel beside it: a
// surface that runs away towards that edge darkens along it.
// `turns`: 4 quarter turns, 2 opposite ways, or 1.
fn one_frame(middle: vec2<f32>, extent: vec2<f32>, origin: vec3<f32>, n: vec3<f32>, phase: f32, start: f32) -> f32 {
	let turns = i32(ao.params.w);
	let reach = 1.0 / (ao.params.y * ao.params.y);
	// the eye's ray and what stands square to it and the normal, across and down the picture
	let eye = normalize(origin);
	let square = cross(eye, n);
	let wide = normalize(ao.right.xyz);
	let tall = -normalize(ao.up.xyz);
	let eye_over = vec2<f32>(dot(eye, wide), dot(eye, tall));
	let square_over = vec2<f32>(dot(square, wide), dot(square, tall));
	var sum = 0.0;
	for (var i = 0; i < SAMPLES; i++) {
		let place = f32(i) + phase;
		let radius = raised(max(place, 0.0) / f32(SAMPLES), ao.planes.z) * ao.right.w + CLOSEST;
		let angle = TURN * place + start;
		let way = vec2<f32>(cos(angle), sin(angle));
		var share = 1.0;
		if (ao.across.w > 0.0) {
			// how much of the normal lies in the slice, the plane through the eye's ray and the sample's way over the picture
			let along = dot(way, eye_over);
			let out = dot(way, square_over);
			let within = sqrt(max(0.0, 1.0 - out * out / max(1.0 - along * along, 1e-6)));
			share = 1.0 - ao.across.w * (1.0 - within) + ao.planes.w * (way.y * way.y - 0.5);
		}
		var offset = way * radius;
		for (var turn = 0; turn < turns; turn++) {
			let at = min(middle + offset, max(extent - 2.0, vec2<f32>(0.0)));
			let read = clamp(at, vec2<f32>(0.5), extent - 0.5);
			// the corner the four pixels round it share
			let corner = floor(read - 0.5) + 1.0;
			let part = read + 0.5 - corner;
			let four = textureGather(0, half_depths, nearest, corner / extent);
			let there = 1.0 / max(mix(mix(four.w, four.z, part.x), mix(four.x, four.y, part.x), part.y), 1.0 / FARTHEST);
			let v = point(at, extent, there) - origin;
			let d2 = max(dot(v, v), 1e-12);
			sum += share * raised(max(0.0, dot(v, n) * inverseSqrt(d2) - ao.params.z), ao.extra.x) * max(0.0, 1.0 - d2 * reach);
			offset = select(vec2<f32>(-offset.y, offset.x), -offset, turns == 2);
		}
	}
	return max(0.0, 1.0 - ao.up.w * sum / f32(turns * SAMPLES));
}

// A Roblox client's shade repeats every 24 frames (recorded frame by frame): here two turns of the samples, 90 degrees apart, by twelve even
// shifts of their places, each place seen two opposite ways in a frame. The halo of a part far before a wall shows four copies of the part, a quarter
// turn apart. Two other ways to share out 24 frames draw the recordings as well (notes/render.md), without those four copies; the order of the
// frames in the cycle isn't known and changes nothing here. (`phase` holds the shifts' mean already.) A client keeps the results as 16-bit
// floats, moves them 1/32 of the way to each new frame's and cuts what is past the last bit: 1/2048 from a half up, 1/4096 below. So a kept
// result rises no more once a frame's is less than KEPT over it, and any frame's under it takes it down. It settles where the frames' whole KEPTs
// over and under it even out: where one frame in many is darker, up to KEPT below the others. KEPT is 1.13 times those 32 bits, measured: the least that
// takes 5 of 255 off beside a recorded part that one frame in 24 sees, and the hanging blocks' shade (render::ao `SETTLED`) asks for no less.
const KEPT: f32 = 1.13 * 32.0 / 2048.0;
const FRAMES: i32 = 24;
fn settled(middle: vec2<f32>, extent: vec2<f32>, origin: vec3<f32>, n: vec3<f32>, phase: f32) -> f32 {
	var frames: array<f32, FRAMES>;
	var least = 1.0;
	var most = 0.0;
	for (var i = 0; i < FRAMES; i++) {
		let a = one_frame(middle, extent, origin, n, phase + (f32(i / 2) + 0.5) / 12.0 - 0.5, START + f32(i % 2) * 1.5707963);
		frames[i] = a;
		least = min(least, a);
		most = max(most, a);
	}
	if (least >= 1.0) {
		return 1.0;
	}
	var low = least - KEPT;
	var high = most;
	for (var turn = 0; turn < 10; turn++) {
		let half = 0.5 * (low + high);
		let step = select(KEPT, 0.5 * KEPT, half < 0.5);
		var over = 0.0;
		for (var i = 0; i < FRAMES; i++) {
			over += floor((frames[i] - half) / step);
		}
		if (over >= 0.0) {
			low = half;
		} else {
			high = half;
		}
	}
	return 0.5 * (low + high);
}

@fragment
fn fs_ao(input: FullscreenOutput) -> @location(0) vec4<f32> {
	let pixel = vec2<i32>(input.clip.xy);
	let extent = vec2<f32>(textureDimensions(half_depths));
	let inverse = textureLoad(half_depths, pixel, 0).x;
	if (inverse <= 0.0) {
		return vec4<f32>(1.0);
	}
	let depth = 1.0 / inverse;
	let fade = 1.0 / (1.0 + exp(min((depth - ao.extra.z) / ao.extra.w, 80.0)));
	if (fade < 0.002) {
		return vec4<f32>(1.0);
	}
	let middle = vec2<f32>(pixel) + 0.5;
	let n = textureLoad(normals, pixel, 0).xyz;
	let origin = point(middle, extent, depth) + n * (ao.params.x * depth);
	// interleaved gradient noise (Jimenez 2014), over the picture instead of its pixels
	let noise = fract(52.9829189 * fract(dot(0.5 * middle / extent, vec2<f32>(0.06711056, 0.00583715))));
	let phase = (ORDER[(pixel.y & 3) * 4 + (pixel.x & 3)] + 0.5) / 16.0 - 0.5 + noise;
	var a = 1.0;
	if (ao.planes.y > 1.0) {
		a = settled(middle, extent, origin, n, phase);
	} else {
		a = one_frame(middle, extent, origin, n, phase, START);
	}
	// (faded once settled; whether a client fades each frame instead isn't measured, and only from about 550 to 590 studs could it show)
	return vec4<f32>(unblurred(1.0 - fade * (1.0 - a)), 0.0, 0.0, 1.0);
}

// Whether a surface runs on over two steps in 1 / depth that follow each other, `one` and `two` (1 / stud): where both are small, or
// alike in size and way
fn runs_on(one: f32, two: f32) -> bool {
	let both = one * two + ao.across.y;
	return both * both > (one * one + ao.across.y) * (two * two + ao.across.y) * ao.across.z;
}

// Five results in a row blurred to the middle one's, 1 2 2 2 1 of 8, `inverse` 1 over their depths: as far as the surface runs on to either
// side. The last one it reaches also stands for those past an edge.
fn blurred(results: array<f32, 5>, inverse: array<f32, 5>) -> f32 {
	let left = runs_on(inverse[1] - inverse[0], inverse[2] - inverse[1]);
	let middle = runs_on(inverse[2] - inverse[1], inverse[3] - inverse[2]);
	let right = runs_on(inverse[3] - inverse[2], inverse[4] - inverse[3]);
	let b = select(results[2], results[1], left || middle);
	let a = select(b, results[0], left);
	let d = select(results[2], results[3], right || middle);
	let e = select(d, results[4], right);
	return cut_average(((a + e) * 0.5 + b + results[2] + d) * 0.25);
}

// The half-resolution results blurred over the 5 x 5 round each, along the rows and then along the columns (the blur and the
// upsampling have the form of those in Microsoft's MiniEngine, AoBlurAndUpsampleCS, MIT)
@fragment
fn fs_ao_blur(input: FullscreenOutput) -> @location(0) vec4<f32> {
	let pixel = vec2<i32>(input.clip.xy);
	if (textureLoad(half_depths, pixel, 0).x <= 0.0) {
		return vec4<f32>(1.0);
	}
	let last = vec2<i32>(textureDimensions(half_depths)) - 1;
	var rows: array<f32, 5>;
	var down: array<f32, 5>;
	for (var y = 0; y < 5; y++) {
		var row: array<f32, 5>;
		var along: array<f32, 5>;
		for (var x = 0; x < 5; x++) {
			let q = clamp(pixel + vec2<i32>(x, y) - 2, vec2<i32>(0), last);
			row[x] = unblurred(textureLoad(occlusion, q, 0).x);
			let inverse = textureLoad(half_depths, q, 0).x;
			along[x] = select(0.0, 1.0 / stored(1.0 / max(inverse, 1e-9)), inverse > 0.0);
		}
		rows[y] = blurred(row, along);
		down[y] = along[2];
	}
	return vec4<f32>(blurred(rows, down), 0.0, 0.0, 1.0);
}

// A pixel's occlusion: of the four half-resolution results round it, bilinearly, each over the difference between its
// depth and the pixel's (joint bilateral upsampling, Kopf et al. 2007), so at a step in depth its own side's. No occlusion counts
// with a small weight of its own, `across.x`: what comes only from the other side of a step is the fainter the further off that is
@fragment
fn fs_ao_up(input: FullscreenOutput) -> @location(0) vec4<f32> {
	let pixel = vec2<i32>(input.clip.xy);
	let surface = textureLoad(depths, pixel, 0).x;
	if (surface <= 0.0) {
		return vec4<f32>(1.0);
	}
	let depth = stored(view_depth(surface));
	let last = vec2<i32>(textureDimensions(half_depths)) - 1;
	let texel = pixel / 2;
	let side = (pixel & vec2<i32>(1)) * 2 - 1;
	var sum = ao.across.x;
	var weights = ao.across.x;
	for (var i = 0; i < 4; i++) {
		let step = vec2<i32>(i & 1, i >> 1u);
		let q = clamp(texel + step * side, vec2<i32>(0), last);
		let there = textureLoad(half_depths, q, 0).x;
		if (there <= 0.0) {
			continue;
		}
		let near = vec2<f32>(0.75) - 0.5 * vec2<f32>(step);
		let w = near.x * near.y / (abs(stored(1.0 / there) - depth) + ao.extra.y);
		sum += w * textureLoad(occlusion, q, 0).x;
		weights += w;
	}
	return vec4<f32>(cut(sum / weights), 0.0, 0.0, 1.0);
}

// The multisampled prepass resolved to one sample per pixel: the farthest sample's depth and normal; a
// pixel with a sample no surface covers stays empty (depth 0), the background the farthest of all
struct Resolved {
	@location(0) depth: vec4<f32>,
	@location(1) normal: vec4<f32>,
}

@fragment
fn fs_ao_resolve(input: FullscreenOutput) -> Resolved {
	let pixel = vec2<i32>(input.clip.xy);
	var resolved: Resolved;
	resolved.depth = vec4<f32>(0.0);
	resolved.normal = vec4<f32>(0.0);
	// reversed depth: 0 uncovered, smaller further
	var farthest = 2.0;
	for (var s = 0; s < i32(textureNumSamples(depth_samples)); s++) {
		let d = textureLoad(depth_samples, pixel, s).x;
		if (d < farthest) {
			farthest = d;
			resolved.normal = vec4<f32>(textureLoad(normal_samples, pixel, s).xyz, 1.0);
		}
	}
	if (farthest <= 0.0) {
		resolved.normal = vec4<f32>(0.0);
		return resolved;
	}
	// (near / distance, as mesh.wgsl ao_prepass_output gives it and common.wgsl near_over_distance works it out)
	resolved.depth = vec4<f32>(farthest * (1.0 - ao.planes.x) + ao.planes.x, 0.0, 0.0, 0.0);
	return resolved;
}

// A clip's occlusion kept from frame to frame while its camera holds still (render::ao::AoHistory). A
// pixel's occlusion is a function of the AO's parameters, the surface depths within the disk's reach
// and its own normal, then of the occlusion and view depths within the blur's: where none of those
// changed, the kept occlusion is this frame's. Tiles of 16 x 16 AO pixels whose depths or normals
// changed bit for bit (`cs_ao_changed`, against the copies `cs_ao_keep` keeps) are listed with every
// tile within the blur's reach of them and the disk's reach of those (`cs_ao_tiles`); the disk and the
// blur run on those alone (`vs_ao_tile_half` places `fs_ao`'s and `fs_ao_blur`'s quads, `vs_ao_tile`
// `fs_ao_up`'s), the same arithmetic on the same values.

const HISTORY_TILE: u32 = 16u;
// where the disk's list of tiles starts in `tile_lists` (words)
const DISK_LIST: u32 = 64u;

// the last kept frame's surface depths and normals
@group(0) @binding(9) var kept_depths: texture_2d<f32>;
@group(0) @binding(10) var kept_normals: texture_2d<f32>;
// one word a tile: whether its depths or normals changed
@group(0) @binding(11) var<storage, read_write> tile_changed: array<u32>;
var<workgroup> group_changed: atomic<u32>;

@compute @workgroup_size(16, 16)
fn cs_ao_changed(@builtin(workgroup_id) group: vec3<u32>, @builtin(local_invocation_id) local: vec3<u32>, @builtin(local_invocation_index) index: u32, @builtin(num_workgroups) groups: vec3<u32>) {
	if (index == 0u) {
		atomicStore(&group_changed, 0u);
	}
	workgroupBarrier();
	let size = vec2<u32>(textureDimensions(depths));
	let pixel = group.xy * HISTORY_TILE + local.xy;
	if (all(pixel < size)) {
		let at = vec2<i32>(pixel);
		let depth = bitcast<u32>(textureLoad(depths, at, 0).x) != bitcast<u32>(textureLoad(kept_depths, at, 0).x);
		let normal = any(bitcast<vec4<u32>>(textureLoad(normals, at, 0)) != bitcast<vec4<u32>>(textureLoad(kept_normals, at, 0)));
		if (depth || normal) {
			atomicOr(&group_changed, 1u);
		}
	}
	workgroupBarrier();
	if (index == 0u) {
		tile_changed[group.y * groups.x + group.x] = atomicLoad(&group_changed);
	}
}

// this frame's depths and normals kept for the next: the changed tiles' (`keep_all` in `history.x`: all)
struct History {
	// x 1: keep every tile; y the tiles across; z the disk's reach and w the last pass's, in tiles
	params: vec4<u32>,
	// xy the AO targets' size in pixels, zw the half-resolution ones'
	size: vec4<f32>,
	// x where the last pass's list starts in `tile_lists` (a word), y the tiles
	lists: vec4<u32>,
}
@group(0) @binding(12) var<uniform> history: History;
@group(0) @binding(13) var keep_depths: texture_storage_2d<r32float, write>;
@group(0) @binding(14) var keep_normals: texture_storage_2d<rgba16float, write>;
@group(0) @binding(15) var<storage, read> changed_tiles: array<u32>;

@compute @workgroup_size(16, 16)
fn cs_ao_keep(@builtin(workgroup_id) group: vec3<u32>, @builtin(local_invocation_id) local: vec3<u32>) {
	if (history.params.x == 0u && changed_tiles[group.y * history.params.y + group.x] == 0u) {
		return;
	}
	let size = vec2<u32>(textureDimensions(depths));
	let pixel = group.xy * HISTORY_TILE + local.xy;
	if (any(pixel >= size)) {
		return;
	}
	let at = vec2<i32>(pixel);
	textureStore(keep_depths, at, textureLoad(depths, at, 0));
	textureStore(keep_normals, at, textureLoad(normals, at, 0));
}

// the indirect arguments ([0, 4) the disk's and the blur's quads, [4, 8) the last pass's) and the lists of
// tiles (x | y << 16): the disk's and the blur's from word 64, the last pass's from `history.lists.x`
@group(0) @binding(16) var<storage, read_write> tile_lists: array<atomic<u32>>;

@compute @workgroup_size(64)
fn cs_ao_tiles(@builtin(global_invocation_id) id: vec3<u32>) {
	let across = history.params.y;
	let count = history.lists.y;
	let down = count / across;
	if (id.x == 0u) {
		atomicStore(&tile_lists[0], 6u);
		atomicStore(&tile_lists[2], 0u);
		atomicStore(&tile_lists[3], 0u);
		atomicStore(&tile_lists[4], 6u);
		atomicStore(&tile_lists[6], 0u);
		atomicStore(&tile_lists[7], 0u);
	}
	if (id.x >= count) {
		return;
	}
	let tile = vec2<i32>(i32(id.x % across), i32(id.x / across));
	let disk = i32(history.params.z);
	let up = i32(history.params.w);
	// the nearest changed tile, in tiles each way (the larger of the two), up to the disk's reach
	var nearest = disk + 1;
	for (var dy = -disk; dy <= disk; dy++) {
		for (var dx = -disk; dx <= disk; dx++) {
			let other = tile + vec2<i32>(dx, dy);
			if (any(other < vec2<i32>(0)) || other.x >= i32(across) || other.y >= i32(down)) {
				continue;
			}
			if (changed_tiles[u32(other.y) * across + u32(other.x)] != 0u) {
				nearest = min(nearest, max(abs(dx), abs(dy)));
			}
		}
	}
	let packed = u32(tile.x) | (u32(tile.y) << 16u);
	if (nearest <= disk) {
		let slot = atomicAdd(&tile_lists[1], 1u);
		atomicStore(&tile_lists[DISK_LIST + slot], packed);
	}
	if (nearest <= up) {
		let slot = atomicAdd(&tile_lists[5], 1u);
		atomicStore(&tile_lists[history.lists.x + slot], packed);
	}
}

// a tile's quad (two triangles over its 16 x 16 pixels, or its 8 x 8 half-resolution ones; the target's
// edge clips the last row and column)
fn tile_quad(index: u32, tile: u32, side: u32, size: vec2<f32>) -> FullscreenOutput {
	let corner = vec2<u32>(select(0u, 1u, index == 1u || index == 4u || index == 5u), select(0u, 1u, index == 2u || index == 3u || index == 5u));
	let pixel = vec2<f32>((vec2<u32>(tile & 0xffffu, tile >> 16u) + corner) * side);
	let x = pixel.x / size.x * 2.0 - 1.0;
	let y = 1.0 - pixel.y / size.y * 2.0;
	var output: FullscreenOutput;
	output.clip = vec4<f32>(x, y, 0.0, 1.0);
	output.ndc = vec2<f32>(x, y);
	return output;
}

@vertex
fn vs_ao_tile(@builtin(vertex_index) index: u32, @location(0) tile: u32) -> FullscreenOutput {
	return tile_quad(index, tile, HISTORY_TILE, history.size.xy);
}

@vertex
fn vs_ao_tile_half(@builtin(vertex_index) index: u32, @location(0) tile: u32) -> FullscreenOutput {
	return tile_quad(index, tile, HISTORY_TILE / 2u, history.size.zw);
}
