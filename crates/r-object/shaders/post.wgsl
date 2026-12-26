// Image-space post effects (notes/render.md "Post effects"): DepthOfFieldEffect and BlurEffect on the
// scene's radiance, the first before the bloom and the second with the bloom and SunRaysEffect's light on it. Their blurs run at reduced resolution with few taps a pixel and are
// sampled back bilinearly, so no pass grows long on large renders.

struct PostParams {
	// x Gaussian sigma in input texels, y direction (0 horizontal, 1 vertical), z the taps to either side;
	// fs_post_blur_out: x the blurred level's share; fs_post_lit, fs_post_blur_down: x the bloom's weight, y the exposure, z the rays' share (0 or 1);
	// every pass: w 1 where the picture holds the light of a flat background under it (Background::Color): its rgb is all the light of a
	// pixel, its alpha what the scene hides of it
	blur: vec4<f32>,
	// depth of field: x FocusDistance, y InFocusRadius, z FarIntensity, w NearIntensity
	focus: vec4<f32>,
	// depth of field: x the camera's near plane (reversed-Z depth → view depth), y how far its eye is behind where it stands (an
	// orthographic one's, render::camera PULL), z the near plane over the far one (common.wgsl near_over_distance), in fs_post_dof w 1 where the
	// far blur's level is as large as the view, else 0
	lens: vec4<f32>,
	// x the blurred level's texel size in render pixels in fs_post_over; x, y what a texel of fs_post_blur_down covers and z the most √x it takes of one and holds; fs_post_far has
	// its own
	texels: vec4<f32>,
	// depth of field: x, y the tangents of half the view's angles (a pixel's view depth → its distance), z the near
	// layer's level (1, 2 or 4 view pixels a texel), w render pixels a view pixel
	view: vec4<f32>,
}

@group(0) @binding(0) var source: texture_2d<f32>;
@group(0) @binding(1) var<uniform> post: PostParams;
@group(0) @binding(2) var post_sampler: sampler;
@group(0) @binding(3) var level_mid: texture_2d<f32>;
@group(0) @binding(4) var level_near: texture_2d<f32>;
@group(0) @binding(5) var scene_depth: texture_depth_2d;

// What a half-float target keeps of a colour, rounded to the nearest. Left to the target it is cut towards zero, half a step darker
// on average with every pass: five passes took a quarter of a level of 255 off a picture a BlurEffect blurs.
fn half_stored(color: vec4<f32>) -> vec4<f32> {
	return bitcast<vec4<f32>>((bitcast<vec4<u32>>(color) + 0x1000u) & vec4<u32>(0xffffe000u));
}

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
	return half_stored(sum * 0.25);
}

// The light on the scene at `uv` that a BlurEffect blurs with it: the bloom (`level_mid`, exposed light) and SunRaysEffect's rays
// (`level_near`)
fn light_on_scene(uv: vec2<f32>) -> vec3<f32> {
	let glow = textureSampleLevel(level_mid, post_sampler, uv, 0.0).rgb * (post.blur.x / post.blur.y);
	return glow + textureSampleLevel(level_near, post_sampler, uv, 0.0).rgb * post.blur.z;
}

// The sharp picture a BlurEffect under Size 12 mixes in: the scene with that light on it, as premultiplied √x
@fragment
fn fs_post_lit(input: FullscreenOutput) -> @location(0) vec4<f32> {
	let scene = textureLoad(source, vec2<i32>(input.clip.xy), 0);
	let uv = input.clip.xy / vec2<f32>(textureDimensions(source));
	return half_stored(vec4<f32>(sqrt(scene.rgb * scene.rgb + light_on_scene(uv)), scene.a));
}

// BlurEffect's level: each texel the mean √x of the texels.x by texels.y render pixels it covers, read bilinearly where those are
// not whole, and on that mean the bloom's and the rays' light read once, at the texel's middle. Both the pixels and the sum are at
// most what the scene target holds. (With the bloom on every pixel before the mean, the texels a glowing block's edge crosses hold too
// little of its light: up to 3 levels of 255 on the blurred picture.)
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
			let texel = textureSampleLevel(source, post_sampler, at / size, 0.0);
			sum += vec4<f32>(min(texel.rgb, vec3<f32>(post.texels.z)), texel.a);
		}
	}
	let scene = sum / f32(taps.x * taps.y);
	let lit = sqrt(scene.rgb * scene.rgb + light_on_scene(input.clip.xy * covered / size));
	return half_stored(vec4<f32>(min(lit, vec3<f32>(post.texels.z)), scene.a));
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
	return half_stored(sum / total);
}

// The blurred level (`level_mid`, over the whole picture, read back bilinearly) mixed with the sharp scene by its share
// (post.blur.x), as light, back to premultiplied √x
@fragment
fn fs_post_blur_out(input: FullscreenOutput) -> @location(0) vec4<f32> {
	let sharp = textureLoad(source, vec2<i32>(input.clip.xy), 0);
	let level = textureSampleLevel(level_mid, post_sampler, input.clip.xy / vec2<f32>(textureDimensions(source)), 0.0);
	let light = mix(vec4<f32>(premultiplied_radiance(sharp), sharp.a), vec4<f32>(premultiplied_radiance(level), level.a), post.blur.x);
	if (post.blur.w > 0.5) {
		return half_stored(vec4<f32>(sqrt(light.rgb), light.a));
	}
	let straight = select(vec3<f32>(0.0), light.rgb / light.a, light.a > 1e-5);
	return half_stored(vec4<f32>(sqrt(straight) * light.a, light.a));
}

// Depth of field (render::post DOF_FAR_REACH names what was measured). Behind the sharp band (FocusDistance +- InFocusRadius) every
// pixel spreads over a disc: dof_far_size is its size, in shares of FarIntensity's largest over DOF_FAR_SLOPE squared, and up to 1
// also how much of the blurred picture shows, on a level half the view's size. Before the band the near layer (fs_dof_near_*) comes last, over it all.
const DOF_FAR_START: f32 = 0.55;
const DOF_FAR_SLOPE: f32 = 1.5;
// The far blur takes nothing to be farther off than this, studs
const DOF_FAR_LAST: f32 = 500.0;

// How far what a pixel shows is from the camera, studs; nothing drawn is far off. Before an orthographic camera Studio takes all
// that is drawn to be 1 stud deep, so that only the way from the view's axis counts (render::post FieldView)
fn dof_distance(pixel: vec2<i32>) -> f32 {
	let depth_value = textureLoad(scene_depth, pixel, 0);
	if (depth_value <= 0.0) {
		return 1e9;
	}
	let place = ((vec2<f32>(pixel) + 0.5) / vec2<f32>(textureDimensions(scene_depth)) * 2.0 - 1.0) * post.view.xy;
	let nearness = depth_value * (1.0 - post.lens.z) + post.lens.z;
	return select(post.lens.x / nearness * length(vec3<f32>(place, 1.0)), length(vec3<f32>(place * post.lens.y, 1.0)), post.lens.y > 0.0);
}

// How far behind the sharp band a pixel is, 0 at the band's far edge and towards 1 the farther off. The far blur goes by the distance from
// the camera, not the view depth
fn dof_past(pixel: vec2<i32>) -> f32 {
	return saturate(1.0 - (post.focus.x + post.focus.y + DOF_FAR_START) / clamp(dof_distance(pixel), 1e-3, DOF_FAR_LAST));
}

fn dof_far_size(past: f32) -> f32 {
	return DOF_FAR_SLOPE * DOF_FAR_SLOPE * past * past;
}

// How near a pixel is: by how much of its distance (not of its view depth: a flat board blurs less towards the view's sides) it
// falls short of the sharp band's near edge, 1 from half that edge's distance on. The distance counts from `before` studs before the camera.
fn dof_near_from(pixel: vec2<i32>, before: f32) -> f32 {
	let near_edge = post.focus.x - post.focus.y;
	if (post.focus.w <= 0.0 || near_edge <= 0.0) {
		return 0.0;
	}
	let distance = max(dof_distance(pixel) - before, 1e-3);
	return saturate((near_edge - distance) / distance);
}

// Both counts of the near layer: x how wide it spreads goes by, and y from DOF_NEAR_FROM on, the only one where it has 1 or 2 pixels a texel
const DOF_NEAR_FROM: f32 = 0.3;

fn dof_near_counts(pixel: vec2<i32>) -> vec2<f32> {
	let steady = dof_near_from(pixel, DOF_NEAR_FROM);
	if (post.view.z <= 2.0) {
		return vec2<f32>(steady);
	}
	return vec2<f32>(dof_near_from(pixel, 0.0), steady);
}

fn premultiplied_radiance(texel: vec4<f32>) -> vec3<f32> {
	if (post.blur.w > 0.5) {
		return texel.rgb * texel.rgb;
	}
	// the scene target holds premultiplied √x
	let straight = select(vec3<f32>(0.0), texel.rgb / texel.a, texel.a > 1e-5);
	return straight * straight * texel.a;
}

// √x of a view pixel (`pixel` render pixels wide), as light: the scene's own where the two are the same
fn view_root(place: vec2<i32>, pixel: i32) -> vec3<f32> {
	let last = vec2<i32>(textureDimensions(source)) - 1;
	var light = vec3<f32>(0.0);
	for (var i = 0; i < pixel * pixel; i++) {
		light += premultiplied_radiance(textureLoad(source, clamp(place * pixel + vec2<i32>(i % pixel, i / pixel), vec2<i32>(0), last), 0));
	}
	return sqrt(light / f32(pixel * pixel));
}

// The light of a coarser level's texel round `middle` (view pixels). It is read at four places, one pixel to either side and `rows` pixels above and
// below. Two columns at a time are read between, which averages √x (a bright line one pixel wide so gives half the light it has), the two pairs and
// the rows then averaged as light. The far blur's half-size level reads DOF_FAR_ROWS up and down, which weighs four rows by 1 4 4 1. The near layer's
// levels are made the same way, straight from the picture, with dof_near_rows.
const DOF_FAR_ROWS: f32 = 0.7;

fn level_light(middle: vec2<f32>, rows: f32, pixel: i32) -> vec3<f32> {
	let first = i32(ceil(middle.y - rows - 1.5));
	var light = vec4<f32>(0.0);
	for (var side = -1.0; side < 2.0; side += 2.0) {
		let across = middle.x + side - 0.5;
		let column = i32(floor(across));
		for (var row = first; f32(row) < middle.y + rows + 0.5; row++) {
			let root = mix(view_root(vec2<i32>(column, row), pixel), view_root(vec2<i32>(column + 1, row), pixel), across - floor(across));
			let away = abs(f32(row) + 0.5 - middle.y);
			light += vec4<f32>(root * root, 1.0) * (max(1.0 - abs(away - rows), 0.0) + max(1.0 - away - rows, 0.0));
		}
	}
	return light.rgb / light.a;
}

// The far blur's level: the scene's light, and at full size dof_past in the alpha (at half size fs_post_far_focus has it). post.texels: xy a texel's render pixels (the level spans the
// view, whose size may be odd), z the view pixels a texel stands for (2, or 1: the level is then as large as the view), w the
// render pixels of a view pixel.
// At half size it is level_light. At full size the light is the pixel's. Sharp pixels give theirs too
@fragment
fn fs_post_far(input: FullscreenOutput) -> @location(0) vec4<f32> {
	let texel = vec2<i32>(input.clip.xy) * i32(post.texels.z);
	let pixel = i32(post.texels.w);
	let last = vec2<i32>(textureDimensions(source)) - 1;
	if (post.texels.z < 1.5) {
		let root = view_root(texel, pixel);
		return half_stored(vec4<f32>(root * root, dof_past(clamp(texel * pixel + pixel / 2, vec2<i32>(0), last))));
	}
	return half_stored(vec4<f32>(level_light(input.clip.xy * post.texels.xy / post.texels.w, DOF_FAR_ROWS, pixel), 1.0));
}

// How far out of focus a texel of the half-size level is, read off the view's pixels round it. Across: x the least of the seven columns round it,
// which says whose light it takes (fs_post_far_corners); y the mean of the seven, drawn a quarter of the way to the least of them, by which others'
// discs take its light (fs_post_far_ring); z the mean of the four its light is made of, by which it counts after the disc; w the most of three, its
// own disc's. All are dof_past. Of its own two rows x is the first's, the second's where the first is in focus, w the farther's, and y and z lie halfway between
// the first and the farther. Where the three columns are in focus over four rows the texel doesn't count at all: x is then -1 less itself
@fragment
fn fs_post_far_focus(input: FullscreenOutput) -> @location(0) vec4<f32> {
	let texel = vec2<i32>(input.clip.xy) * i32(post.texels.z);
	let pixel = i32(post.texels.w);
	let last = vec2<i32>(textureDimensions(source)) - 1;
	var least = array<f32, 4>(1.0, 1.0, 1.0, 1.0);
	var seven = array<f32, 4>(0.0, 0.0, 0.0, 0.0);
	var four = array<f32, 4>(0.0, 0.0, 0.0, 0.0);
	var most = array<f32, 4>(0.0, 0.0, 0.0, 0.0);
	for (var row = 0; row < 4; row++) {
		// (the rows above and below its own only say whether it counts)
		let reach = select(1, 3, row == 1 || row == 2);
		for (var column = -reach; column <= reach; column++) {
			let past = dof_past(clamp((texel + vec2<i32>(column, row - 1)) * pixel + pixel / 2, vec2<i32>(0), last));
			least[row] = min(least[row], past);
			seven[row] += past / 7.0;
			four[row] += select(0.0, 0.25 * past, column > -2 && column < 3);
			most[row] = max(most[row], select(0.0, past, abs(column) < 2));
		}
	}
	let own = max(most[1], most[2]);
	let nearest = select(least[2], least[1], least[1] > DOF_FAR_FOCUS);
	let counts = max(own, max(most[0], most[3])) > DOF_FAR_FOCUS;
	let first = mix(seven[1], least[1], DOF_FAR_LEAST);
	let there = 0.5 * (first + max(first, mix(seven[2], least[2], DOF_FAR_LEAST)));
	return half_stored(vec4<f32>(select(-1.0 - nearest, nearest, counts), there, 0.5 * (four[1] + max(four[1], four[2])), own));
}

// The half-size level's texels averaged with their neighbours at the four corners, before the disc. What is in focus doesn't count
// (nothing past DOF_FAR_FOCUS is), nor does a corner farther out of focus than the texel: what lies behind a surface gives it no
// light. The upper right corner is held against the same limit by its red (of the scene's light, before the exposure, in light
// units) instead of by its own focus. Roblox does so, whatever it is for: a bright white or red surface loses a quarter of a texel at
// its left and bottom edges in every channel, a green or blue one nothing
const DOF_FAR_FOCUS: f32 = 0.05;
const DOF_FAR_BEHIND: f32 = 0.06;
const DOF_FAR_RED: f32 = 1.9375;

@fragment
fn fs_post_far_corners(input: FullscreenOutput) -> @location(0) vec4<f32> {
	let last = vec2<i32>(textureDimensions(source)) - 1;
	let place = vec2<i32>(input.clip.xy);
	let own = textureLoad(source, place, 0);
	let focus = textureLoad(level_mid, place, 0);
	let limit = max(focus.x, -1.0 - focus.x) + DOF_FAR_BEHIND;
	var sum = vec4<f32>(own.rgb, 1.0) * f32(focus.x >= 0.0);
	for (var i = 0; i < 4; i++) {
		let corner = clamp(place + vec2<i32>(2 * (i % 2) - 1, 2 * (i / 2) - 1), vec2<i32>(0), last);
		let there = textureLoad(source, corner, 0).rgb;
		let past = textureLoad(level_mid, corner, 0);
		if (select(past.x >= 0.0 && past.x <= limit, there.r / DOF_FAR_RED <= limit, i == 1)) {
			sum += vec4<f32>(there, 1.0);
		}
	}
	return half_stored(vec4<f32>(select(own.rgb, sum.rgb / max(sum.a, 1.0), sum.a > 0.0), dof_far_size(focus.z)));
}

// The half-size level's disc: the mean of the texel and 45 points on four rings around it (render::post DOF_FAR_RIM), read between texels. The outer
// radius is post.blur.x texels per unit of the texel's own size. A point counts where it lies far enough behind the band for the texel's disc to
// reach it: where the past value there (dof_past, fs_post_far_focus' y) is at least the texel's own squared times FarIntensity (post.blur.y) times
// its ring's radius. One that counts weighs less by FarIntensity times what it is nearer than the texel. So a floor a little out of focus gives the
// sky far behind it what lies close to its edge, a surface nearly as far away as the texel gives nearly all of its light, and one in focus gives a
// wide disc none.
const DOF_FAR_LEAST: f32 = 0.25;
// (from nothing this share under the limit to whole at it, so that no edge flickers. Whole at the limit itself: with the band's end near the camera
// what is far away lies at its own limit)
const DOF_FAR_RAMP: f32 = 0.005;
// the points on each ring and its radius; every other ring starts half a step on
const DOF_FAR_RINGS: array<vec2<f32>, 4> = array<vec2<f32>, 4>(vec2<f32>(5.0, 0.2803), vec2<f32>(10.0, 0.5418), vec2<f32>(13.0, 0.7906), vec2<f32>(17.0, 1.0));

@fragment
fn fs_post_far_ring(input: FullscreenOutput) -> @location(0) vec4<f32> {
	let place = vec2<i32>(input.clip.xy);
	let own = textureLoad(source, place, 0);
	let own_past = textureLoad(level_mid, place, 0).w;
	let size = dof_far_size(own_past);
	// (in focus all 45 points lie on the texel itself, and their mean is its own colour, which fs_post_far_corners has half_stored)
	if (size <= 0.0) {
		return own;
	}
	let texel = 1.0 / vec2<f32>(textureDimensions(source));
	var rings = DOF_FAR_RINGS;
	var sum = vec4<f32>(own.rgb, 1.0);
	for (var ring = 0; ring < 4; ring++) {
		let points = rings[ring].x;
		let radius = post.blur.x * size * rings[ring].y;
		let least = own_past * own_past * post.blur.y * rings[ring].y;
		for (var i = 0.5 * f32(1 - ring % 2); i < points; i += 1.0) {
			let turn = radians(360.0) * i / points;
			let at = (input.clip.xy + radius * vec2<f32>(cos(turn), sin(turn))) * texel;
			let there = textureSampleLevel(level_mid, post_sampler, at, 0.0).y;
			let counts = saturate((there - (1.0 - DOF_FAR_RAMP) * least) / max(DOF_FAR_RAMP * least, 1e-6)) * saturate(1.0 - post.blur.y * (own_past - there));
			sum += vec4<f32>(textureSampleLevel(source, post_sampler, at, 0.0).rgb, 1.0) * counts;
		}
	}
	return half_stored(vec4<f32>(sum.rgb / sum.a, own.a));
}

// The same disc on a level as large as the view, its only step: the mean of the pixel and the 45 points around it, each counting by how far out of
// focus it is there (dof_past, read between pixels as the light is). So a surface in focus gives the wall behind it less the wider the disc, but never
// nothing, and what is sharp takes nothing
@fragment
fn fs_post_far_gather(input: FullscreenOutput) -> @location(0) vec4<f32> {
	let own = textureLoad(source, vec2<i32>(input.clip.xy), 0);
	if (own.a <= 0.0) {
		return own;
	}
	let reach = post.blur.x * dof_far_size(own.a);
	let texel = 1.0 / vec2<f32>(textureDimensions(source));
	var rings = DOF_FAR_RINGS;
	var sum = vec4<f32>(own.rgb, 1.0) * own.a;
	for (var ring = 0; ring < 4; ring++) {
		let points = rings[ring].x;
		for (var i = 0.5 * f32(1 - ring % 2); i < points; i += 1.0) {
			let turn = radians(360.0) * i / points;
			let there = textureSampleLevel(source, post_sampler, (input.clip.xy + reach * rings[ring].y * vec2<f32>(cos(turn), sin(turn))) * texel, 0.0);
			sum += vec4<f32>(there.rgb, 1.0) * there.a;
		}
	}
	return half_stored(vec4<f32>(sum.rgb / sum.a, own.a));
}

// The half-size level after the disc: each texel averaged with its neighbours by 1 2 1 along the rows and down the columns, but for
// those in focus
@fragment
fn fs_post_far_smooth(input: FullscreenOutput) -> @location(0) vec4<f32> {
	let last = vec2<i32>(textureDimensions(source)) - 1;
	let place = vec2<i32>(input.clip.xy);
	var sum = vec4<f32>(0.0);
	for (var i = 0; i < 9; i++) {
		let step = vec2<i32>(i % 3 - 1, i / 3 - 1);
		let there = textureLoad(source, clamp(place + step, vec2<i32>(0), last), 0);
		sum += vec4<f32>(there.rgb, 1.0) * f32((2 - abs(step.x)) * (2 - abs(step.y))) * f32(there.a > dof_far_size(DOF_FAR_FOCUS));
	}
	let own = textureLoad(source, place, 0);
	return half_stored(vec4<f32>(select(own.rgb, sum.rgb / max(sum.a, 1.0), sum.a > 0.0), own.a));
}

// The near layer: the picture's radiance blurred, laid over the sharp one by how near each pixel is. It is drawn on a level of 1,
// 2 or 4 pixels a texel by NearIntensity (render::post near_level): a spread down the columns and along the rows as wide as NearIntensity
// says (fs_dof_near_spread), then on a coarser level a small blur of its own (fs_dof_near_blur). A spread takes the near texels, so the near
// picture reaches past its outline by as much, and the blur after it adds up what two near things on either side of a gap reach into it.
//
// Studio looks up how wide the spread is at another place than the pixel's: from the picture's top left corner so many times
// as far to the right as the level is coarse, and that squared as far down, held at the border (dof_near_reach). On a coarse
// level most of a view so goes by what stands along its bottom and right borders: a near board before a wall in focus is
// blurred little while the wall shows there, and twice as wide once a near thing covers them, wherever the board is.
// Where nothing is spread the picture is DOF_NEAR_GAIN brighter and lies DOF_NEAR_OFF of a texel to the right and up, and it hides
// the sharp one DOF_NEAR_COVER times as much as the square of how near a pixel is. On the picture's own pixels it does none of the
// three: it lies within 0.002 pixels of its place and hides by the square alone (simulator recordings: a square on a plate at eight
// distances, NearIntensity 0.03 to 0.2; 0.5 pixels to the right and up at 0.22, 0.35 and 0.5).
const DOF_NEAR_COVER: f32 = 2.5;
const DOF_NEAR_LEAST: f32 = 0.01;
const DOF_NEAR_LEAST_COARSE: f32 = 0.05;
const DOF_NEAR_GAIN: f32 = 1.028;
const DOF_NEAR_OFF: f32 = 0.25;

// The spread's reach at a render pixel, as a share of the widest
fn dof_near_reach(position: vec2<f32>) -> f32 {
	let size = vec2<i32>(textureDimensions(scene_depth));
	let level = post.view.z;
	let amount = dof_near_counts(min(vec2<i32>(position * vec2<f32>(level, level * level)), size - 1)).x;
	return amount * amount;
}

// How near a place with these `counts` is as the near layer has it, by how much of the layer is `still` there (1 less its spread's share, dof_near_reach). On the
// level of 4 what is still counts from DOF_NEAR_FROM as well, and then from DOF_NEAR_FIRST on with DOF_NEAR_RISE of its steps: six plates before a
// band from 30 studs, 0.1 to 0.6 of the way near, show 0.146, 0.240, 0.336, 0.430, 0.523 and 0.618 (simulator recording, 0.751), one 28.06 studs off
// before a band from 35 0.287 and one 8.47 off before a band from 10 0.257 (studio-automation 3d-light/audit-depthoffieldeffect-*). The rule is
// at most 0.005 off them. Where the spread is full the plain distance fits: 2.2 and 2.4 levels of 255 off in two recorded views, 2.9 and 3.0 by the rule
// for what is still.
const DOF_NEAR_FIRST: f32 = 0.047;
const DOF_NEAR_RISE: f32 = 0.913;

fn dof_near_layer(counts: vec2<f32>, still: f32) -> f32 {
	if (post.view.z <= 2.0 || counts.x <= 0.0) {
		return counts.x;
	}
	return mix(counts.x, DOF_NEAR_FIRST + DOF_NEAR_RISE * counts.y, still);
}

// The picture brought down to the near layer's level: rgb the radiance (level_light), a the greatest nearness at the four places that light is read
// at. Down the columns it is mixed between the two rows a place lies between, along the rows it is the one column's there, the left one where the
// place lies on the border of two. On the level of 4 the nearest of the two texels to either side counts as well. post.texels.xy: a texel's render
// pixels, which span the view (render::post near_size). Isolated plates with 36 edges in views 720, 721, 722 and 723 pixels tall and 644 and 647 wide
// show both: 1.6 to 2.8 levels of 255 off round them, up to 9 by whole rows and 13 to 19 by texels of exactly 4 pixels (simulator recordings, 0.751).
//
// How far up and down it is read goes by the view's shape. In views of 644 x 1189, 644 x 720, 960 x 720, 1280 x 720 and 1440 x 600 the distance that fits
// best is 1.08, 1.42, 1.62, 1.72 and 1.78 pixels on the level of 4: 2 less half the height over the width, 1.2 to 1.6 levels off in each (up to 11.6 by
// 1.42 in all of them). The level of 2 fits half of that in 644 x 404. Sideways it is 1 pixel in every one (simulator recordings, 0.751).
fn dof_near_rows(texel: f32) -> f32 {
	let view = vec2<f32>(textureDimensions(scene_depth));
	return texel * max(0.5 - 0.125 * view.y / view.x, 0.0);
}

@fragment
fn fs_dof_near_level(input: FullscreenOutput) -> @location(0) vec4<f32> {
	let level = i32(post.view.z);
	let supersample = i32(post.view.w);
	let size = vec2<i32>(textureDimensions(source));
	if (level == 1) {
		var light = vec3<f32>(0.0);
		let origin = vec2<i32>(input.clip.xy) * supersample;
		for (var y = 0; y < supersample; y++) {
			for (var x = 0; x < supersample; x++) {
				light += premultiplied_radiance(textureLoad(source, min(origin + vec2<i32>(x, y), size - 1), 0));
			}
		}
		return half_stored(vec4<f32>(light / f32(supersample * supersample), dof_near_counts(min(origin + supersample / 2, size - 1)).x));
	}
	let texel = post.texels.xy / post.view.w;
	let middle = input.clip.xy * texel;
	let rows = dof_near_rows(texel.y);
	let wide = select(0, 2, level == 4);
	let still = 1.0 - dof_near_reach(middle * post.view.w);
	var amount = 0.0;
	for (var beside = -wide; beside <= wide; beside++) {
		for (var read = 0; read < 4; read++) {
			let side = vec2<f32>(vec2<i32>(read % 2, read / 2) * 2 - 1);
			let column = i32(floor(middle.x + side.x + f32(beside) * texel.x - 0.01));
			let between = middle.y + side.y * rows - 0.5;
			var counts = array<vec2<f32>, 2>();
			for (var row = 0; row < 2; row++) {
				let place = vec2<i32>(column, i32(floor(between)) + row);
				counts[row] = dof_near_counts(clamp(place * supersample + supersample / 2, vec2<i32>(0), size - 1));
			}
			amount = max(amount, dof_near_layer(mix(counts[0], counts[1], fract(between)), still));
		}
	}
	return half_stored(vec4<f32>(level_light(middle, rows, supersample), amount));
}

// How much of the picture the near layer hides where it is this near
fn dof_near_cover(amount: f32) -> f32 {
	return saturate(select(1.0, DOF_NEAR_COVER, post.view.z > 1.0) * amount * amount);
}

// The weights of the near level's own blur from a texel's own place outwards, of the light and of how near it is: both ways on the level of 2
// pixels a texel, and along the rows and down the columns on the level of 4. Read off plates of two greys and off the cover past their edges, texel
// by texel (simulator recordings, 0.751). On the level of 4 the light's are what least squares gives, along the rows the mean of what it gives over
// 19 plates in a view 720 pixels tall and over two edges in one of 2880 x 1620 (studio-automation 3d-light/audit-depthoffieldeffect-*): the two are
// at most 0.005 apart.
const DOF_NEAR_BLUR_2 = array<vec2<f32>, 6>(vec2<f32>(10.0 / 48.0, 4.0 / 16.0), vec2<f32>(9.0 / 48.0, 3.0 / 16.0), vec2<f32>(6.0 / 48.0, 2.0 / 16.0), vec2<f32>(3.0 / 48.0, 1.0 / 16.0), vec2<f32>(1.0 / 48.0, 0.0), vec2<f32>(0.0, 0.0));
const DOF_NEAR_BLUR_4_ROWS = array<vec2<f32>, 6>(vec2<f32>(0.1672, 6.0 / 16.0), vec2<f32>(0.1595, 4.0 / 16.0), vec2<f32>(0.1329, 1.0 / 16.0), vec2<f32>(0.0843, 0.0), vec2<f32>(0.0345, 0.0), vec2<f32>(0.0052, 0.0));
const DOF_NEAR_BLUR_4_COLUMNS = array<vec2<f32>, 6>(vec2<f32>(0.2758, 6.0 / 16.0), vec2<f32>(0.2369, 4.0 / 16.0), vec2<f32>(0.1, 1.0 / 16.0), vec2<f32>(0.0252, 0.0), vec2<f32>(0.0, 0.0), vec2<f32>(0.0, 0.0));

// One direction of the near level's own blur. It mirrors at the view's borders, as the spread does
// (a recorded view with plates near its borders, worked out from its sharp picture: 1.2 levels off so, 1.4 held at the border)
@fragment
fn fs_dof_near_blur(input: FullscreenOutput) -> @location(0) vec4<f32> {
	let center = vec2<i32>(input.clip.xy);
	let last = vec2<i32>(textureDimensions(source)) - 1;
	let down = post.blur.y > 0.5;
	let step = select(vec2<i32>(1, 0), vec2<i32>(0, 1), down);
	var weights = DOF_NEAR_BLUR_2;
	if (post.view.z > 2.0) {
		weights = DOF_NEAR_BLUR_4_ROWS;
		if (down) {
			weights = DOF_NEAR_BLUR_4_COLUMNS;
		}
	}
	var sum = vec4<f32>(0.0);
	for (var i = -5; i <= 5; i++) {
		let weight = weights[abs(i)];
		let place = abs(center + step * i + select(vec2<i32>(0), vec2<i32>(1), center + step * i < vec2<i32>(0)));
		sum += textureLoad(source, min(place, 2 * last + 1 - place), 0) * weight.xxxy;
	}
	return half_stored(sum);
}

// One direction of the spread: nine even taps out to post.blur.x texels times dof_near_reach to either side, each counting by how near it is,
// DOF_NEAR_LEAST_COARSE at the least on the coarser levels. That floor and render::post DOF_NEAR_REACH are what fits three views of 644 x 720 with a
// near strip along the border best: they are 2.1, 2.6 and 2.8 levels of 255 off. Spread after the level's own blur, and counting by the square, they
// were 2.6, 5.4 and 3.8 off, a gap between two near things up to 46 too dark (simulator recordings, 0.751).
// On the picture's own pixels DOF_NEAR_LEAST is the least. There a tap between a near pixel and one in focus so counts by its share of the near
// one: just inside the right and lower edges of four plates, NearIntensity 0.07, 0.12 and 0.2, the plate's light is then 0.004 off Studio's, about
// what rounding leaves, and 0.018 by the square (simulator recordings, 0.751)
@fragment
fn fs_dof_near_spread(input: FullscreenOutput) -> @location(0) vec4<f32> {
	let size = vec2<f32>(textureDimensions(source));
	let reach = post.blur.x * dof_near_reach(input.clip.xy * post.texels.xy);
	if (reach < 0.01) {
		return textureLoad(source, vec2<i32>(input.clip.xy), 0);
	}
	let step = select(vec2<f32>(1.0, 0.0), vec2<f32>(0.0, 1.0), post.blur.y > 0.5) * reach / 4.0;
	let least = select(DOF_NEAR_LEAST_COARSE, DOF_NEAR_LEAST, post.view.z <= 1.0);
	var sum = vec4<f32>(0.0);
	var total = 0.0;
	for (var i = -4; i <= 4; i++) {
		let place = abs(input.clip.xy + step * f32(i));
		let texel = textureSampleLevel(source, post_sampler, min(place, 2.0 * size - place) / size, 0.0);
		let weight = max(texel.a, least);
		sum += texel * weight;
		total += weight;
	}
	return half_stored(sum / total);
}

// The near layer over the radiance `below`: at its outline and past it by the blurred cover, within it by the pixel's own
fn dof_near_over(below: vec3<f32>, position: vec2<f32>) -> vec3<f32> {
	let level = post.view.z;
	let still = 1.0 - dof_near_reach(position);
	let place = position / vec2<f32>(textureDimensions(scene_depth));
	let off = select(0.0, DOF_NEAR_OFF * still, level > 1.0);
	let near = textureSampleLevel(level_near, post_sampler, place - vec2<f32>(1.0, -1.0) * off / vec2<f32>(textureDimensions(level_near)), 0.0).rgb;
	var amount = dof_near_layer(dof_near_counts(vec2<i32>(position)), still);
	if (level > 1.0) {
		amount = max(amount, textureSampleLevel(level_near, post_sampler, place, 0.0).a);
	}
	let cover = dof_near_cover(amount);
	if (cover <= 0.0) {
		return below;
	}
	let gain = select(1.0, mix(1.0, DOF_NEAR_GAIN, still), level > 1.0);
	return mix(below, near * gain, cover);
}

@fragment
fn fs_post_dof(input: FullscreenOutput) -> @location(0) vec4<f32> {
	let pixel = vec2<i32>(input.clip.xy);
	let sharp = premultiplied_radiance(textureLoad(source, pixel, 0));
	let position = input.clip.xy;
	var color = sharp;
	if (post.focus.z > 0.0) {
		let far = textureSampleLevel(level_mid, post_sampler, position / vec2<f32>(textureDimensions(source)), 0.0);
		// (the level as large as the view shows by the square of how far out of focus a pixel is, whole only infinitely far)
		let past = dof_past(pixel);
		color = mix(sharp, far.rgb, select(min(dof_far_size(past), 1.0), past * past, post.lens.w > 0.0));
	}
	if (post.focus.w > 0.0) {
		color = dof_near_over(color, position);
	}
	return half_stored(vec4<f32>(sqrt(max(color, vec3<f32>(0.0))), 1.0));
}

// What blends laid over the depth of field's image: the layer `level_mid` (its texels texels.x render
// pixels, at least 1) holds it premultiplied in √x over transparent black, as the scene would have
// taken it, read back bilinearly
@fragment
fn fs_post_over(input: FullscreenOutput) -> @location(0) vec4<f32> {
	let pixel = vec2<i32>(input.clip.xy);
	let below = textureLoad(source, pixel, 0);
	let layer = textureSampleLevel(level_mid, post_sampler, input.clip.xy / (vec2<f32>(textureDimensions(level_mid)) * max(post.texels.x, 1.0)), 0.0);
	return half_stored(vec4<f32>(layer.rgb + below.rgb * (1.0 - layer.a), layer.a + below.a * (1.0 - layer.a)));
}

// What the scene covers of each pixel, as light: a picture the depth of field spreads as it spreads the scene
@fragment
fn fs_post_cover(input: FullscreenOutput) -> @location(0) vec4<f32> {
	return half_stored(vec4<f32>(vec3<f32>(sqrt(saturate(textureLoad(source, vec2<i32>(input.clip.xy), 0).a))), 1.0));
}

// The depth of field's picture with what is covered of it (`level_mid`, that spread picture) as its alpha
@fragment
fn fs_post_covered(input: FullscreenOutput) -> @location(0) vec4<f32> {
	let pixel = vec2<i32>(input.clip.xy);
	let covered = textureLoad(level_mid, pixel, 0).r;
	return half_stored(vec4<f32>(textureLoad(source, pixel, 0).rgb, saturate(covered * covered)));
}
