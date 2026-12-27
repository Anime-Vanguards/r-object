// Studio's built-in bloom (its parameters and where they come from: render/bloom.rs): the exposed scene as its target holds
// it, √x, each sample clamped before the MSAA resolve (mesh.wgsl) and clamped again here, then a chain of half-resolution
// levels down and back up. Down, a texel takes nine bilinear samples of the finer level, three an axis and all alike; the
// first level squares each of the scene's and keeps only its brightest channel's excess over the threshold. Up, each level
// adds the coarser one, blurred by (1 2 1) / 4 an axis at its own resolution and enlarged bilinearly. Every level is stored
// as Studio stores it, in R11G11B10 floats that count in light units (LIGHT_UNIT). The resolve samples the first level bilinearly
// and turns it back into light (render/mod.rs `bloom_weight`). The chain runs on the picture's
// own pixels (a supersampled render averaged down to them first); how many levels it keeps follows the bloom's Size and the
// square root of the picture's area (render/bloom.rs bloom_levels).

struct BloomParams {
	// x exposure multiplier, y threshold, z cap, w 1: the first level, from √x, keeping only the excess over the threshold
	source: vec4<f32>,
	// x, y render pixels per working pixel (fs_extract's footprint)
	footprint: vec4<f32>,
	// x, y texels of the input per texel drawn (fs_down, fs_up, fs_low_read, fs_low_down); the first level: z the bloom's Intensity; fs_up,
	// fs_low_up: z this level's
	// weight, w the coarser one's
	chain: vec4<f32>,
	// fs_extract, fs_extract_fast: a flat background's colour as the scene target holds it (√x), 0 without one
	background: vec4<f32>,
}

@group(0) @binding(0) var input: texture_2d<f32>;
@group(0) @binding(1) var<uniform> bloom: BloomParams;
// fs_up, fs_low_up: the level the coarser one is added to
@group(0) @binding(2) var addend: texture_2d<f32>;
// linear, clamped to the edge
@group(0) @binding(3) var bloom_sampler: sampler;

// what Studio's bloom textures keep of a texel: R11G11B10 floats, rounded towards zero (6 mantissa
// bits for red and green, 5 for blue), each level written once on the way down (fs_down) and once on
// the way up (fs_up), as at levels 6 to 11 (there blue / green is 0.995 to 0.998, with a second level 0.986 to 0.989). Around white sources Studio's halo has blue / green 0.97 1-3 px out and
// 0.96 24-48 px out, as this gives (bloom-size, bloom-kernel, bloom-lines)
//
// Their steps are Studio's only in Studio's unit: a step of blue is 1.6 to 3.1 % of the light, and which side of one a texel falls on
// shows as up to 2 levels of 255. Beside 41 recorded bars 520 of 1673 pixels had another blue level with the steps in this renderer's
// light and 202 with them in LIGHT_UNITs, nothing else changed; of 25 units tried from 1 to 2 only 1.9375 and the one beside it, 1.943, do.
fn stored(color: vec3<f32>) -> vec4<f32> {
	let bits = bitcast<vec3<u32>>(max(color, vec3<f32>(0.0)));
	return vec4<f32>(bitcast<vec3<f32>>(bits & vec3<u32>(0xfffe0000u, 0xfffe0000u, 0xfffc0000u)), 1.0);
}

@fragment
fn fs_extract(input_position: FullscreenOutput) -> @location(0) vec4<f32> {
	// the working pixel's footprint on the render, its pixels weighted by how much of them it covers,
	// averaged in the scene target's √x as Studio's MSAA resolve averages its samples
	let start = floor(input_position.clip.xy) * bloom.footprint.xy;
	let end = start + bloom.footprint.xy;
	let first = vec2<i32>(floor(start));
	let last = vec2<i32>(ceil(end)) - 1;
	let size = vec2<i32>(textureDimensions(input));
	var sum = vec4<f32>(0.0);
	var total = 0.0;
	for (var y = first.y; y <= last.y; y++) {
		let weight_y = min(f32(y + 1), end.y) - max(f32(y), start.y);
		for (var x = first.x; x <= last.x; x++) {
			let weight = weight_y * (min(f32(x + 1), end.x) - max(f32(x), start.x));
			sum += textureLoad(input, clamp(vec2<i32>(x, y), vec2<i32>(0), size - 1), 0) * weight;
			total += weight;
		}
	}
	let mean = sum / total;
	// the scene target holds premultiplied √x, light that covers nothing included: squared, what shows
	// over black (an opaque background's alpha is 1), so over a transparent background what glows is
	// what glows over black (notes/render.md "Transparent backgrounds")
	return vec4<f32>(exposed(own_light(mean)), 1.0);
}

// What glows of a pixel over a flat background, which shows as its own colour and glows itself nowhere: the scene's light without the
// background's where the scene leaves it bare, so the glow is the one over black there too
fn own_light(scene: vec4<f32>) -> vec3<f32> {
	return max(scene.rgb - (1.0 - saturate(scene.a)) * bloom.background.rgb, vec3<f32>(0.0));
}

// √x as the scene target holds it once exposed, clamped at the cap
fn exposed(root: vec3<f32>) -> vec3<f32> {
	return min(root * sqrt(bloom.source.x), vec3<f32>(sqrt(bloom.source.z)));
}

// Single-tap extract when supersample == 1 (no footprint averaging needed).
@fragment
fn fs_extract_fast(input_position: FullscreenOutput) -> @location(0) vec4<f32> {
	let size = vec2<i32>(textureDimensions(input));
	let at = clamp(vec2<i32>(input_position.clip.xy), vec2<i32>(0), size - 1);
	return vec4<f32>(exposed(own_light(textureLoad(input, at, 0))), 1.0);
}

// How far from its centre the outer samples of a texel lie (fs_down), in the finer level's texels: the four beside it 1.5, the four across
// the corners 2 (√2 both ways), all nine alike. Single lit pixels at Threshold 0 show each sample (simulator recordings, Studio 0.751: round 32 dots at Size 8
// 0.8 levels rms, 2.0 with all eight 1.4375 off both ways, which a bar along the picture's rows or columns cannot tell from it), and dots at Size
// 20, 40 and 80 and bars turned 7, 20 and 45 degrees agree.
const DOWN_REACH_BESIDE: f32 = 1.5;
const DOWN_REACH_ACROSS: f32 = 1.41421356;

// What a level counts in, in tone-curve input units: render/bloom.rs LIGHT_UNIT, which says where it comes from. The scene target holds at
// most 4 of them and a BloomEffect's Threshold is so many
const LIGHT_UNIT: f32 = 1.93975;

// What the first level divides a texel's excess over the threshold by is its peak and this, a thousandth of a light unit
// (LIGHT_UNIT), so of a faint area under a Threshold of 0 less glows: half at a light of 0.0019. One value fits
// everything recorded at a Threshold of 0 (simulator recordings, Roblox Studio 0.751): 250 gray tiles at an exposure of -2 in a
// picture of 1644 x 1116 are drawn within 0.26 of a level of 255 (rms; 0.34 at 0.0016, 0.33 at 0.0023, 1.31 without it and
// 0.34 at best with a threshold a little higher instead), six faint sheets in one of 644 x 404 to the level from 0.0016 to
// 0.0023, and four bright bars there. At a Threshold of 1 and up it changes nothing that shows.
const GLOW_SOFTENING: f32 = 0.001;

// What glows of a light, in LIGHT_UNITs: its brightest channel's excess over the threshold, the colour's ratios kept (an orange source's
// halo keeps the clamped colour's ratios: bloom-colors); no knee: nothing under the threshold
// glows (render/bloom.rs BLOOM_THRESHOLD), and what is faint glows less than its excess (GLOW_SOFTENING).
// Intensity goes in here, before the level is stored, not on the way up: beside a white bar under Intensity 0.4 and 3 (Studio
// 0.751) 79 and 87 % of the pixels then have Studio's blue level, 37 and 56 % with each level multiplied on the way up
fn glowing(light: vec3<f32>) -> vec3<f32> {
	let peak = max(light.r, max(light.g, light.b));
	let excess = max(peak - bloom.source.y / LIGHT_UNIT, 0.0);
	return light * (bloom.chain.z * excess / (peak + GLOW_SOFTENING));
}

@fragment
fn fs_down(input_position: FullscreenOutput) -> @location(0) vec4<f32> {
	let texel = 1.0 / vec2<f32>(textureDimensions(input));
	let center = input_position.clip.xy * bloom.chain.xy;
	let first = bloom.source.w > 0.5;
	var color = vec3<f32>(0.0);
	var lowest = vec3<f32>(bloom.source.z);
	for (var y = -1; y <= 1; y++) {
		for (var x = -1; x <= 1; x++) {
			let reach = select(DOWN_REACH_BESIDE, DOWN_REACH_ACROSS, x != 0 && y != 0);
			let position = (center + vec2<f32>(f32(x), f32(y)) * reach) * texel;
			let held = textureSampleLevel(input, bloom_sampler, position, 0.0).rgb;
			// the scene is filtered as √x, so a sample across a bright edge reads less than the mean light
			let light = select(held, held * held / LIGHT_UNIT, first);
			lowest = min(lowest, light);
			color += light;
		}
	}
	// A positive mean cannot fall below its smallest input. A few ulps lost in the
	// sums can otherwise turn a flat 5.75 into 5.625 in blue when stored() truncates it.
	color = max(color / 9.0, lowest);
	if (first) {
		color = glowing(color);
	}
	return stored(color);
}

@fragment
fn fs_up(input_position: FullscreenOutput) -> @location(0) vec4<f32> {
	// the coarser level blurred by (1 2 1) / 4 an axis and enlarged bilinearly, plus this level's own texels
	let texel = 1.0 / vec2<f32>(textureDimensions(input));
	let center = input_position.clip.xy * bloom.chain.xy;
	var sum = vec3<f32>(0.0);
	for (var y = -1; y <= 1; y++) {
		for (var x = -1; x <= 1; x++) {
			let weight = f32((2 - abs(x)) * (2 - abs(y))) / 16.0;
			sum += textureSampleLevel(input, bloom_sampler, (center + vec2<f32>(f32(x), f32(y))) * texel, 0.0).rgb * weight;
		}
	}
	return stored(sum * bloom.chain.w + textureLoad(addend, vec2<i32>(input_position.clip.xy), 0).rgb * bloom.chain.z);
}

// The glow at graphics quality levels 6 to 11 (render/bloom.rs Bloom::low): a picture an eighth of the view's size, blurred and
// enlarged bilinearly, and for a large Size or view coarser ones, each half as large.

// The most a texel of it holds, in LIGHT_UNITs
const LOW_CAP: f32 = 1.0;

// The first picture, from √x: what glows of two bilinear reads on the texel's diagonal, a quarter and three quarters of the
// way across. Roblox keeps what the texel held a frame before, between its two reads: a texel half on a light stays lit or
// dark as it was. A picture of one moment has no frame before; this takes the darker read, as after a dark scene.
@fragment
fn fs_low_read(input_position: FullscreenOutput) -> @location(0) vec4<f32> {
	let texel = 1.0 / vec2<f32>(textureDimensions(input));
	var low = vec3<f32>(LOW_CAP);
	for (var side = -1; side <= 1; side += 2) {
		let position = (input_position.clip.xy + 0.25 * f32(side)) * bloom.chain.xy * texel;
		let held = textureSampleLevel(input, bloom_sampler, position, 0.0).rgb;
		low = min(low, glowing(held * held / LIGHT_UNIT));
	}
	return stored(low);
}

// A coarser picture from the one before it, unblurred: (1 3 3 1) / 8 an axis
@fragment
fn fs_low_down(input_position: FullscreenOutput) -> @location(0) vec4<f32> {
	let texel = 1.0 / vec2<f32>(textureDimensions(input));
	let center = input_position.clip.xy * bloom.chain.xy;
	var sum = vec3<f32>(0.0);
	for (var y = -1; y <= 1; y += 2) {
		for (var x = -1; x <= 1; x += 2) {
			sum += textureSampleLevel(input, bloom_sampler, (center + 0.75 * vec2<f32>(f32(x), f32(y))) * texel, 0.0).rgb;
		}
	}
	return stored(sum / 4.0);
}

// A picture blurred by a Gaussian of one of its texels, two texels out, with the coarser ones enlarged bilinearly
@fragment
fn fs_low_up(input_position: FullscreenOutput) -> @location(0) vec4<f32> {
	let at = vec2<i32>(input_position.clip.xy);
	let size = vec2<i32>(textureDimensions(addend));
	var sum = vec3<f32>(0.0);
	var total = 0.0;
	for (var y = -2; y <= 2; y++) {
		for (var x = -2; x <= 2; x++) {
			let weight = exp(-0.5 * f32(x * x + y * y));
			sum += textureLoad(addend, clamp(at + vec2<i32>(x, y), vec2<i32>(0), size - 1), 0).rgb * weight;
			total += weight;
		}
	}
	let coarser = textureSampleLevel(input, bloom_sampler, input_position.clip.xy / vec2<f32>(size), 0.0).rgb;
	return stored(sum / total * bloom.chain.z + coarser * bloom.chain.w);
}
