// The sun's shadow cascades as Studio builds them (notes/render.md "Shadows"): a cascade's depth
// from the sun turned into exponentially warped moments (EVSM: e^(c z), e^(2 c z), -e^(-c z),
// e^(-2 c z)) and blurred by separable weights, horizontally from the depth map, then vertically
// into the cascade's place in the moment atlas. Both passes draw only the texels the cascade's casters
// can reach through the blur (render::SunPlace), from targets that hold no more.

// `const SOFTWARE: bool`: whether Windows' software renderer draws (render::pipelines), which takes a product and a sum in two steps (`one_step`)

struct SunBlur {
	// x unused, y taps on each side, z the warp exponent c, w 0
	params: vec4<f32>,
	// what makes a depth of the depth pass the client's (render::SunCascade::drawn): x times, y plus, zw unused; in the lamps' passes x their steps
	depth: vec4<f32>,
	// x the cascade's side (texels), y how many 1/65536ths of a row the places its columns are read at lie apart, zw the square's texel the row target's first texel holds
	region: vec4<f32>,
	// xy the square's texel the atlas's first texel would hold (a cascade's texels are drawn from its
	// place in the atlas on), z the array's layer, w the row of the client's texture that the square's first row falls on (render::sun_blur_rows, with y above)
	place: vec4<f32>,
	// the blur's weights as the client's 32-bit numbers, which add up to 1 (render::SunCascade::kernel): four along the rows, by the distance from the middle in
	// texels, then four along the columns, by sample: the middle's, each pair's from the nearest on, and from the ninth on the second texel's share of its pair
	weights: array<vec4<f32>, 8>,
}

@group(0) @binding(0) var<uniform> blur: SunBlur;
@group(0) @binding(1) var sun_depth: texture_depth_2d;
@group(0) @binding(2) var sun_rows: texture_2d<f32>;
@group(0) @binding(3) var light_depth_array: texture_depth_2d_array;

// The steps of the client's 16-bit shadow map in each unit of `warped_moments`' depth, 65,535 from -1 to 1, and those of the 20 bits its card cuts a depth of 0 to 1 to before that
const SUN_DEPTH_STEPS: f32 = 32767.5;
const SUN_DEPTH_FINE_STEPS: f32 = 1048576.0;

// The warped moments of a depth (`blur.depth` makes it 0 at the near side of the client's map, 1 at its far side and where nothing is drawn): 1 at the far side of
// the cascade's sphere, -1 at its near side and 64 studs (render::SUN_DEPTH_AHEAD); casters nearer the sun flatten onto that
// (Studio's "pancaking").
// The client's map keeps that depth in 16 bits, -1 to 1 in 65,535 equal steps: 0.0016 studs a step in a first map of 104. It is read here, before the warp
// and the blur; the depth pass itself keeps more (studio-automation 3d-light/lane-grain-a, -c: without the steps far fewer of a close-up's pixels have the
// recorded light; steps over half or twice that range, a half later or rounded down all do worse).
// A graphics card first cuts the depth to 20 bits (1/16 of a step) and then takes the step nearest to that, so a depth goes up from 0.50 to 0.56 of a step,
// by how deep it lies, not from a half (measured on triangles drawn into a 16-bit depth map: 99.98 % of their texels; to the nearest step alone 96.5 %).
// The depth pass's own 32-bit depths have to run the client's way for that, 0 to 1 away from the sun: such a card cuts off what a depth has past its last bit, so the cut to 20
// bits comes out the same after it (18 squares drawn into both kinds of map: every texel on the same step in 16 of them, 2 in 100,000 off in the others). The other
// way round, 1 at the near side, what was cut off lifted 2 texels in 1,000 onto the next step.
// The recorded soft edges have it (lane-grain-b, notes/render.md). In whole numbers, `fine` / 16 steps less `fine` / 2^20: 32-bit floats would blur the cut.
fn warped_moments(depth: f32) -> vec4<f32> {
	// (in the client's own range `blur.depth` is 1 and 0, so nothing is rounded before the cut)
	let fine = u32(clamp(depth * blur.depth.x + blur.depth.y, 0.0, 1.0) * SUN_DEPTH_FINE_STEPS);
	let z = (f32(fine >> 4u) + floor(f32(fine & 15u) / 16.0 + 0.5 - f32(fine) / 1048576.0)) / SUN_DEPTH_STEPS - 1.0;
	let positive = exp(blur.params.z * z);
	let negative = -exp(-blur.params.z * z);
	return vec4<f32>(positive, positive * positive, negative, negative * negative);
}

// `value` as a 16-bit float holds it, what lies past its last bit cut off: the client's card stores each of the blur's two passes so, and the
// grain that leaves in a shadow's edge is in the client's pictures (render::SUN_WARP). Cut here, so that a card that rounds what it stores draws the same.
fn cut_moments(value: vec4<f32>) -> vec4<f32> {
	let cut = bitcast<vec4<f32>>(bitcast<vec4<u32>>(value) & vec4<u32>(0xffffe000u));
	// (below 2^-14 its steps are 2^-24 each)
	return select(cut, trunc(value * 16777216.0) / 16777216.0, abs(value) < vec4<f32>(6.103515625e-5));
}

// A lamp's `moments` stored so. SUN_MOMENTS_SLACK keeps 32-bit rounding in the blur's sums from taking a whole last bit off a value that all its texels share; the
// sun's sums are added as the client adds them instead (fs_sun_blur), and no lamp's shadow has been read for that.
const SUN_MOMENTS_SLACK: f32 = 5.0e-7;
fn stored_moments(moments: vec4<f32>) -> vec4<f32> {
	return cut_moments(moments * (1.0 + SUN_MOMENTS_SLACK));
}

// Two texels of a column beside each other, `one` and `two`, further from the middle, of `weight` together: the client's card reads both in one step of its
// filter, at a place `part` of the way between them (in whole 1/256ths), and gives the nearest 16-bit float (shadow.wgsl's lookup rounds the same).
// In a close-up of a shadow's edge (studio-automation 3d-light/lane-grain-b) 5 of 260 stored numbers come out a last bit wrong so, 22 with the texels read one by one.
fn column_pair(one: vec4<f32>, two: vec4<f32>, weight: f32, part: f32) -> vec4<f32> {
	let value = one * (1.0 - part) + two * part;
	let near = bitcast<vec4<f32>>((bitcast<vec4<u32>>(value) + vec4<u32>(0x1000u)) & vec4<u32>(0xffffe000u));
	return weight * select(near, round(value * 16777216.0) / 16777216.0, abs(value) < vec4<f32>(6.103515625e-5));
}

// The place between the texels `offset` and `offset` + 1 rows from row `row` of the square (`side` 1 down the map, -1 up), the second `exact` of both's weight:
// where the client's card reads them. The card takes a place down a texture to 21 bits, cut off, and then to the nearest 1/256 of a row, as in the lookup
// (shadow.wgsl `sun_row`); this pass reads a texture of 2,080 rows (render::sun_blur_rows), so the cut is 65/65536 of a row, a quarter of the filter's step, and
// pairs up the map often come out one step further out than those down it. In 1/65536ths of a row and whole numbers.
fn sun_pair_part(row: i32, side: i32, offset: i32, exact: f32) -> f32 {
	let step = i32(blur.region.y);
	let middle = 65536 * row + i32(blur.place.w * 65536.0) + 32768;
	let place = (middle + 65536 * side * offset + i32(floor(65536.0 * f32(side) * exact))) / step * step;
	return f32(side * ((place + 128) / 256 - (middle >> 8u)) - 256 * offset) / 256.0;
}

// `weight` · `value` + `sum`, rounded once, as a graphics card takes it in one step. The software renderer rounds the product too, fma() or not, and where one face fills
// a column (fs_sun_blur) that sends stored numbers a last bit down or up: there what the two roundings lose is worked out and added.
fn one_step(weight: f32, value: vec4<f32>, sum: vec4<f32>) -> vec4<f32> {
	if (!SOFTWARE) {
		return fma(vec4<f32>(weight), value, sum);
	}
	let product = as_rounded(weight * value);
	let weight_high = bitcast<f32>(bitcast<u32>(weight) & 0xfffff000u);
	let value_high = bitcast<vec4<f32>>(bitcast<vec4<u32>>(value) & vec4<u32>(0xfffff000u));
	let weight_low = weight - weight_high;
	let value_low = value - value_high;
	let product_lost = ((weight_high * value_high - product) + weight_high * value_low + weight_low * value_high) + weight_low * value_low;
	let whole = as_rounded(product + sum);
	let added = as_rounded(whole - product);
	return whole + ((product - (whole - added)) + (sum - added) + product_lost);
}

// `value` as the 32-bit number it was rounded to: Windows' shader compiler takes (a + b) - a for b, and one_step for a product and a sum again, unless it can't tell
// that the bits stay the same (blur.params.w is 0)
fn as_rounded(value: vec4<f32>) -> vec4<f32> {
	return bitcast<vec4<f32>>(bitcast<vec4<u32>>(value) ^ vec4<u32>(bitcast<u32>(blur.params.w)));
}

// The weight of the texel `offset` texels along the row
fn row_weight(offset: i32) -> f32 {
	let distance = abs(offset);
	return blur.weights[distance >> 2u][distance & 3];
}

// The columns' numbers (SunBlur::weights): the middle's weight, 1 to 4 a pair's, from 9 on its second texel's share
fn column_number(at: i32) -> f32 {
	return blur.weights[4 + (at >> 2u)][at & 3];
}

@fragment
fn fs_sun_moments(input: FullscreenOutput) -> @location(0) vec4<f32> {
	let texel = vec2<i32>(floor(input.clip.xy)) + vec2<i32>(blur.region.zw);
	let last = i32(blur.region.x) - 1;
	let taps = i32(blur.params.y);
	var sum = vec4<f32>(0.0);
	for (var offset = -taps; offset <= taps; offset++) {
		let depth = textureLoad(sun_depth, vec2<i32>(clamp(texel.x + offset, 0, last), texel.y), 0);
		sum = one_step(row_weight(offset), warped_moments(depth), sum);
	}
	return cut_moments(sum);
}

@fragment
fn fs_sun_moments_array(input: FullscreenOutput) -> @location(0) vec4<f32> {
	let texel = vec2<i32>(floor(input.clip.xy)) + vec2<i32>(blur.region.zw);
	let layer = i32(blur.place.z);
	let last = i32(blur.region.x) - 1;
	let taps = i32(blur.params.y);
	var sum = vec4<f32>(0.0);
	for (var offset = -taps; offset <= taps; offset++) {
		let depth = textureLoad(light_depth_array, vec2<i32>(clamp(texel.x + offset, 0, last), texel.y), layer, 0);
		sum = one_step(row_weight(offset), warped_moments(depth), sum);
	}
	return cut_moments(sum);
}

// The column's pair `pair` of texels (the nearest is 1) from `texel` of the square, `side` 1 down the map, -1 up, as the card's filter reads both at once
fn sun_column_sample(texel: vec2<i32>, side: i32, pair: i32) -> vec4<f32> {
	let rows = vec2<i32>(blur.region.zw);
	let last = i32(blur.region.x) - 1;
	let offset = 2 * pair - 1;
	let one = textureLoad(sun_rows, vec2<i32>(texel.x, clamp(texel.y + side * offset, 0, last)) - rows, 0);
	let two = textureLoad(sun_rows, vec2<i32>(texel.x, clamp(texel.y + side * (offset + 1), 0, last)) - rows, 0);
	return column_pair(one, two, 1.0, sun_pair_part(texel.y, side, offset, column_number(8 + pair)));
}

// Where one face fills a whole column, its samples lie evenly to both sides of the middle's, and their weighted sum should be the middle's 16-bit number itself.
// Then the rounding of the 32-bit sum decides whether the cut keeps that number or takes the one below it, and close under a caster that one bit shows as 5 to 9
// levels. The client's sum starts with the farthest pair up the map, goes on with the middle, then the other pairs from the top down, each in one fused step, and
// nothing is added before the cut. Read from the pole shadows of studio-automation 3d-light/lane-sun-map-1-s005 (a blur of 3 steps): of 1,997 stored numbers that
// lie on a bit so, this order names 40 that fall, and all 40 do; with the middle first it names 39, and 2 do. It is the best order at 5, 7 and 8 steps too
// (-2-s015, -2-soft, -1-s020); at 4, 17 and 24 (-2-s010, -1-s050, -1-s100) all orders come out alike.
@fragment
fn fs_sun_blur(input: FullscreenOutput) -> @location(0) vec4<f32> {
	// drawn into the cascade's place in the atlas, from the rows the row target holds
	let texel = vec2<i32>(floor(input.clip.xy)) + vec2<i32>(blur.place.xy);
	var pairs = 1;
	while (pairs < 4 && column_number(pairs + 1) > 0.0) {
		pairs++;
	}
	var sum = column_number(pairs) * sun_column_sample(texel, -1, pairs);
	sum = one_step(column_number(0), textureLoad(sun_rows, texel - vec2<i32>(blur.region.zw), 0), sum);
	for (var pair = pairs - 1; pair >= 1; pair--) {
		sum = one_step(column_number(pair), sun_column_sample(texel, -1, pair), sum);
	}
	for (var pair = 1; pair <= pairs; pair++) {
		sum = one_step(column_number(pair), sun_column_sample(texel, 1, pair), sum);
	}
	return cut_moments(sum);
}

// The local lights' shadow moments (lights.wgsl `point_light_shadow`): a Roblox client's shadow of a light is a variance shadow map
// of a depth warped both ways, w = -e^(-c d) and v = e^(c d), d the face's planar depth over the light's Range, from -1 at the light to 1
// (and 1 where the map holds nothing): w, w², v and v² of one depth a moment texel, in 16-bit floats, blurred by the sun's weights (render::ShadowLight `steps`)
// along rows, then along columns, the moment texels past the face's edge taken as its last ones. Reuses `SunBlur`:
//   params = (near, far, Range, layer), depth = (the blur's steps, 0, 0, 0), region = (map size, moment size, 0, 0):
// the moments lie in the depth map's middle, texel on texel
// (point_shadow_moments.wgsl's compute pass does the same in one)
const POINT_SHADOW_WARP: f32 = 5.54;

// How far each way a blur of `steps` steps reaches, in moment texels: along a map's rows (`axis` 0; render::blur_reach) and along its columns (1),
// there an even number unless it has fewer than two steps
fn point_shadow_reach(steps: f32, axis: i32) -> i32 {
	let reach = min(i32(round(2.46 * sqrt(0.5 * steps))), 8);
	return select(reach - (reach % 2) * axis, 1, steps < 2.0);
}

// The weight of a texel `offset` texels from the middle against the middle's: row 2 `steps` of Pascal's triangle, or 1/4 with fewer than
// two steps (render::SUN_BLUR_MOST). The sun's rows hold their outermost texel a little less (render::add_outermost); no lamp's shadow has been read for that.
fn point_shadow_weight(offset: i32, steps: f32) -> f32 {
	if (steps < 2.0) {
		return select(0.25, 1.0, offset == 0);
	}
	var weight = 1.0;
	for (var at = 1; at <= abs(offset); at++) {
		weight *= (steps - f32(at) + 1.0) / (steps + f32(at));
	}
	return weight;
}

fn point_shadow_warp(stored: f32) -> vec4<f32> {
	let near = blur.params.x;
	let far = blur.params.y;
	let z = select(min(far * near / (far - stored * (far - near)) / blur.params.z, 1.0), 1.0, stored >= 1.0);
	let w = -exp(-POINT_SHADOW_WARP * (2.0 * z - 1.0));
	let v = exp(POINT_SHADOW_WARP * (2.0 * z - 1.0));
	return vec4<f32>(w, w * w, v, v * v);
}

// The warped moments of the depth at moment texel `texel`
fn point_shadow_texel(texel: vec2<i32>) -> vec4<f32> {
	let margin = (i32(blur.region.x) - i32(blur.region.y)) / 2;
	return point_shadow_warp(textureLoad(light_depth_array, texel + margin, i32(blur.params.w), 0));
}

// A moment texel's row blurred (a target of the moments' size)
@fragment
fn fs_point_shadow_rows(input: FullscreenOutput) -> @location(0) vec4<f32> {
	let texel = vec2<i32>(floor(input.clip.xy));
	let last = i32(blur.region.y) - 1;
	let steps = blur.depth.x;
	let reach = point_shadow_reach(steps, 0);
	var sum = vec4<f32>(0.0);
	var norm = 0.0;
	for (var d = -reach; d <= reach; d++) {
		let weight = point_shadow_weight(d, steps);
		sum += weight * point_shadow_texel(vec2<i32>(clamp(texel.x + d, 0, last), texel.y));
		norm += weight;
	}
	return stored_moments(sum / norm);
}

// A face no caster was drawn into: the moments of what it leaves empty
@fragment
fn fs_point_shadow_empty(input: FullscreenOutput) -> @location(0) vec4<f32> {
	return stored_moments(point_shadow_warp(1.0));
}

// The rows down into a moment texel
@fragment
fn fs_point_shadow_cols(input: FullscreenOutput) -> @location(0) vec4<f32> {
	let texel = vec2<i32>(floor(input.clip.xy));
	let last = i32(blur.region.y) - 1;
	let steps = blur.depth.x;
	let reach = point_shadow_reach(steps, 1);
	var norm = 1.0;
	var sum = textureLoad(sun_rows, texel, 0);
	for (var d = 1; d <= reach; d += 2) {
		let first = point_shadow_weight(d, steps);
		let second = select(0.0, point_shadow_weight(d + 1, steps), d < reach);
		for (var side = -1; side <= 1; side += 2) {
			let one = textureLoad(sun_rows, vec2<i32>(texel.x, clamp(texel.y + side * d, 0, last)), 0);
			let two = textureLoad(sun_rows, vec2<i32>(texel.x, clamp(texel.y + side * (d + 1), 0, last)), 0);
			// (to the nearest 1/256: no lamp's shadow has been read for the places the sun's pairs lie on)
			sum += column_pair(one, two, first + second, floor(second / (first + second) * 256.0 + 0.5) / 256.0);
		}
		norm += 2.0 * (first + second);
	}
	return stored_moments(sum / norm);
}

// A live view's kept local-light shadows (render::kept_shadows): a face's depth put back under a scissor from
// its static casters' depth (`light_depth_array`, the draw's instance its layer), or cleared there (depth 1)
struct KeptDepth {
	@builtin(position) clip: vec4<f32>,
	@location(0) @interpolate(flat) layer: u32,
}

@vertex
fn vs_kept_depth(@builtin(vertex_index) index: u32, @builtin(instance_index) layer: u32) -> KeptDepth {
	let x = f32(i32(index & 1u) * 4 - 1);
	let y = f32(i32(index & 2u) * 2 - 1);
	var output: KeptDepth;
	output.clip = vec4<f32>(x, y, 1.0, 1.0);
	output.layer = layer;
	return output;
}

@fragment
fn fs_kept_depth(input: KeptDepth) -> @builtin(frag_depth) f32 {
	return textureLoad(light_depth_array, vec2<i32>(floor(input.clip.xy)), i32(input.layer), 0);
}
