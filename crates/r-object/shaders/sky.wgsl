// The skybox behind the scene (or the flat / transparent background), with the sun and the moon.

@group(0) @binding(0) var<uniform> frame: Frame;
@group(0) @binding(1) var sky_cube: texture_cube<f32>;
@group(0) @binding(2) var sky_sampler: sampler;

struct SkyParams {
	// x radiance multiplier, y draw sky (1) or transparent background (0), z 1 when the background is a
	// ViewportFrame's clear colour, written as it is (not premultiplied: Background::Frame), w which images have
	// see-through parts: bits 0 to 5 the skybox's, 6 the sun's, 7 the moon's (render::SkyImages::see_through)
	params: vec4<f32>,
	// background colour when the sky is off
	background: vec4<f32>,
	// the sun's direction and the tangent of half its angular size (the texture's square)
	sun: vec4<f32>,
	// the moon's
	moon: vec4<f32>,
	// x the sun's weight, y the moon's: what a texel of value 1 adds to the √ radiance (0: not drawn)
	bodies: vec4<f32>,
	// the skybox's own images: x 1 when drawn from them (else the cube), y the view's samples a pixel with or without them, z the radiance of a texel
	// of 1
	images: vec4<f32>,
	// SkyboxOrientation's rotation by columns: a direction looks along rotation · direction in them
	rotation: array<vec4<f32>, 3>,
	// the time of day's display tints above and below the horizon, w 1 when tinted
	// (render::environment::tint_at)
	tint_above: vec4<f32>,
	tint_below: vec4<f32>,
	// the Atmosphere (render::environment::AtmosphereSky): haze (τ0, b, the offset at the horizon, 1 when on), its colour,
	// its light along +X, -X, +Y, -Y, +Z, -Z, the glare, its exponents, towards the sun
	haze: vec4<f32>,
	haze_color: vec4<f32>,
	haze_light: array<vec4<f32>, 6>,
	glare: vec4<f32>,
	decay: vec4<f32>,
	glare_sun: vec4<f32>,
	// the camera's rays: its rotation and projection inverted, the eye at the origin
	// (render::camera::Camera::ray_unprojection)
	rays: mat4x4<f32>,
	// Terrain Clouds (render::clouds::uniform): x 1 when drawn, y the shape's threshold (Cover), z
	// Density, w the march's steps; Color (linear, w the detail's amplitude); the detail's scale, the
	// march's start within the layer, the coverage under which a pixel shows the sky alone, w 1 for
	// plain alpha blending; their light (render::clouds::Tuning): the sun's weight, how much a high sun
	// takes off the sky's light, the sun's even share at every depth, the sun's optical depth's scale;
	// the share of the scene's sun they are lit by, w the extinction
	clouds: vec4<f32>,
	cloud_color: vec4<f32>,
	cloud_shape_params: vec4<f32>,
	cloud_light: vec4<f32>,
	cloud_sky: vec4<f32>,
	// x blur from 0 at one ray per pixel to 1 at one per four pixels, z and w what an Atmosphere leaves: exp(-z sin(e)^-w)
	cloud_spare: vec4<f32>,
	// the stars (render::star_uniform): x how many, y the scale of their opacity, z a star's
	// side in the target's pixels, w 0 by night, 1 by twilight and 2 by day
	stars: vec4<f32>,
}
@group(0) @binding(3) var<uniform> sky: SkyParams;
@group(0) @binding(4) var sun_texture: texture_2d<f32>;
@group(0) @binding(5) var moon_texture: texture_2d<f32>;
@group(0) @binding(6) var sky_images: texture_2d_array<f32>;
@group(0) @binding(7) var cloud_shape: texture_3d<f32>;
@group(0) @binding(8) var cloud_sampler: sampler;
@group(0) @binding(9) var cloud_detail: texture_3d<f32>;
// Terrain Clouds' buffer (render::clouds::buffer_size): what `clouds` gives along each of its pixels'
// rays, at a reduced size; the march's for the blur, the blurred one for the sky
@group(0) @binding(10) var cloud_buffer: texture_2d<f32>;


// Terrain Clouds' march into their buffer: the clouds along each of its pixels' rays
@fragment
fn fs_clouds(input: FullscreenOutput) -> @location(0) vec4<f32> {
	let point = sky.rays * vec4<f32>(input.ndc, 0.5, 1.0);
	return clouds(normalize(point.xyz / point.w));
}

// The march's buffer through a 3 x 3 tent. As the rays get closer, move the weight back to the centre.
@fragment
fn fs_cloud_blur(input: FullscreenOutput) -> @location(0) vec4<f32> {
	let last = vec2<i32>(textureDimensions(cloud_buffer)) - 1;
	let at = vec2<i32>(input.clip.xy);
	let edge = sky.cloud_spare.x;
	let weights = vec3<f32>(edge, 4.0 - 2.0 * edge, edge);
	var sum = vec4<f32>(0.0);
	for (var dy = -1; dy <= 1; dy++) {
		for (var dx = -1; dx <= 1; dx++) {
			let weight = weights[dx + 1] * weights[dy + 1];
			sum += weight * textureLoad(cloud_buffer, clamp(at + vec2<i32>(dx, dy), vec2<i32>(0), last), 0);
		}
	}
	return sum / 16.0;
}

// The blurred buffer at a pixel of the view through a second 3 x 3 tent of its texels: four bilinear
// taps up to half a texel off each way
fn buffered_clouds(ndc: vec2<f32>) -> vec4<f32> {
	let half = 0.5 * sky.cloud_spare.x / vec2<f32>(textureDimensions(cloud_buffer));
	let uv = ndc * vec2<f32>(0.5, -0.5) + 0.5;
	return 0.25 * (textureSampleLevel(cloud_buffer, sky_sampler, uv - half, 0.0) + textureSampleLevel(cloud_buffer, sky_sampler, uv + half, 0.0)
		+ textureSampleLevel(cloud_buffer, sky_sampler, uv + vec2<f32>(half.x, -half.y), 0.0) + textureSampleLevel(cloud_buffer, sky_sampler, uv + vec2<f32>(-half.x, half.y), 0.0));
}

// An image's texel, or several filtered: its alpha counts only when the image has see-through parts (`image` its bit in sky.params.w)
fn with_alpha(texel: vec4<f32>, image: u32) -> vec4<f32> {
	return vec4<f32>(texel.rgb, select(1.0, texel.a, (u32(sky.params.w) & (1u << image)) != 0u));
}

// A celestial body's texture along `direction`: a square of the body's angular size facing the
// viewer, upright and mirrored left to right (sky-elements: a white square sun texture covers 10.5
// degrees each way at SunAngularSize 21; moon-black-size30 shows the moon texture's right edge on
// the left)
fn body(texture: texture_2d<f32>, image: u32, centre: vec4<f32>, direction: vec3<f32>, ddx: vec3<f32>, ddy: vec3<f32>) -> vec3<f32> {
	let facing = dot(direction, centre.xyz);
	if (facing <= 0.0 || centre.w <= 0.0) {
		return vec3<f32>(0.0);
	}
	let helper = select(vec3<f32>(0.0, 1.0, 0.0), vec3<f32>(1.0, 0.0, 0.0), abs(centre.y) > 0.999);
	let right = normalize(cross(centre.xyz, helper));
	let up = cross(right, centre.xyz);
	let uv = vec2<f32>(-dot(direction, right), -dot(direction, up)) / (facing * centre.w);
	if (any(abs(uv) > vec2<f32>(1.0))) {
		return vec3<f32>(0.0);
	}
	// Project the pixel's footprint onto the same plane, including the change in depth across
	// the pixel. Level zero alone leaves too much fine detail on small discs (the scene board's
	// moon-size-11 and sun-size-11). Take the ray derivatives before the bounds checks.
	let dx = ddx - direction * (dot(ddx, centre.xyz) / facing);
	let dy = ddy - direction * (dot(ddy, centre.xyz) / facing);
	let scale = -0.5 / (facing * centre.w);
	let du = vec2<f32>(dot(dx, right), dot(dx, up)) * scale;
	let dv = vec2<f32>(dot(dy, right), dot(dy, up)) * scale;
	// what is see-through in the image adds nothing: its colour and its alpha are filtered each on its own, then multiplied
	let texel = with_alpha(textureSampleGrad(texture, sky_sampler, uv * 0.5 + 0.5, du, dv), image);
	return texel.rgb * texel.a;
}

// The stars: StarCount of them (up to 5,000), each a square one pixel across at any field of view, its strength spread over the
// pixels it covers. Every StarCount change strews them anew in Roblox, so only their statistics can match: they are strewn here
// once and for all, a star in some of the cells of a 64 x 64 grid on each face of a cube, each cell's chance its solid angle
// times the density. Four in five are steady and lie all over the sphere, one in five flickers and lies above the horizon.
// Roblox's number in a view strays by its square root. This one field shouldn't stray too, so it is strewn evenly: the 64
// cells of a block of 8 x 8 take the 64 even steps from 0 to 1, in an order of the block's own, instead of 64 free chances.
const STAR_CELLS: u32 = 64u;
const STAR_SEED: u32 = 0x5bd1e995u;
const STAR_FLICKERS: f32 = 0.2;
// A star covers the sky behind it: its colour, full white at this square root of the light (the sky's own white), by its opacity.
const STAR_WHITE: f32 = 1.392;
// Its opacity lies under a ceiling that goes by how far it is from the horizon, up or down (the sine of the angle): one up to
// each of the three heights and one above the last. A steady star's is anywhere from STAR_LEAST of the ceiling to the ceiling,
// STAR_BEND bending the even chance towards the faint ones.
const STAR_HEIGHTS = vec3<f32>(0.15, 0.3, 0.6);
const STAR_CEILINGS = vec4<f32>(0.35, 0.52, 0.758, 0.954);
const STAR_LEAST: f32 = 0.14;
const STAR_BEND: f32 = 1.28;
// A flickering star's at one moment is STAR_FLICKER_LEAST and up to so much of the ceiling more, by night and by twilight, twice by
// chance: how strong the star is and where in its flicker the moment falls
const STAR_FLICKER_LEAST: f32 = 0.21;
const STAR_FLICKER = vec2<f32>(0.84, 0.38);
// What the steady stars keep of their opacity by night, by twilight and by day; the flickering ones are gone by day
const STAR_KEEPS = vec3<f32>(1.0, 0.25, 0.4);
// Their colours, as shares of the white: white, blue, purple and orange, and the shares of stars up to each
const STAR_COLOURS = array<vec3<f32>, 4>(vec3<f32>(1.0, 1.0, 1.0), vec3<f32>(0.7, 0.8, 1.0), vec3<f32>(0.75, 0.5, 1.0), vec3<f32>(1.0, 0.8, 0.7));
const STAR_SHARES = array<f32, 3>(0.4, 0.65, 0.85);
// Where a pixel's samples lie (pixels, y down, from its centre), the usual multisampling patterns: the one of a view without
// anti-aliasing, the two, the four; those of n samples start at n - 1. A pixel takes an even share of a star's strength for each of its
// samples the star's square covers, all of them in all wherever it lies: with four, the recorded stars' fullest pixels hold a half, three
// quarters or all of their strength and nothing between, and with one (graphics quality levels 1 to 16) every recorded star is one pixel
// with all of it. Supersampled (a star's side over one pixel) the share over each pixel stands in.
const SAMPLES = array<vec2<f32>, 7>(
	vec2<f32>(0.0, 0.0),
	vec2<f32>(0.25, 0.25), vec2<f32>(-0.25, -0.25),
	vec2<f32>(-0.125, -0.375), vec2<f32>(0.375, -0.125), vec2<f32>(-0.375, 0.125), vec2<f32>(0.125, 0.375),
);

fn star_hash(value: u32) -> u32 {
	let state = value * 747796405u + 2891336453u;
	let word = ((state >> ((state >> 28u) + 4u)) ^ state) * 277803737u;
	return (word >> 22u) ^ word;
}

fn star_unit(value: u32) -> f32 {
	return f32(value >> 8u) / 16777216.0;
}

// The cube face a direction falls on (render::environment::cube_lookup's faces) and its (s, t) there,
// -1 to 1
fn star_face(direction: vec3<f32>) -> vec3<f32> {
	let a = abs(direction);
	if (a.x >= a.y && a.x >= a.z) {
		if (direction.x > 0.0) {
			return vec3<f32>(-direction.z / a.x, -direction.y / a.x, 0.0);
		}
		return vec3<f32>(direction.z / a.x, -direction.y / a.x, 1.0);
	}
	if (a.y >= a.z) {
		if (direction.y > 0.0) {
			return vec3<f32>(direction.x / a.y, direction.z / a.y, 2.0);
		}
		return vec3<f32>(direction.x / a.y, -direction.z / a.y, 3.0);
	}
	if (direction.z > 0.0) {
		return vec3<f32>(direction.x / a.z, -direction.y / a.z, 4.0);
	}
	return vec3<f32>(-direction.x / a.z, -direction.y / a.z, 5.0);
}

// The direction of (s, t) on a face (render::environment::cube_direction)
fn star_direction(face: u32, s: f32, t: f32) -> vec3<f32> {
	switch (face) {
		case 0u: {
			return vec3<f32>(1.0, -t, -s);
		}
		case 1u: {
			return vec3<f32>(-1.0, -t, s);
		}
		case 2u: {
			return vec3<f32>(s, 1.0, t);
		}
		case 3u: {
			return vec3<f32>(s, -1.0, -t);
		}
		case 4u: {
			return vec3<f32>(s, -t, 1.0);
		}
		default: {
			return vec3<f32>(-s, -t, -1.0);
		}
	}
}

// The cell a direction falls in, numbered over the six faces
fn star_cell(direction: vec3<f32>) -> u32 {
	let at = star_face(direction);
	let cells = f32(STAR_CELLS);
	let column = u32(clamp(floor((at.x * 0.5 + 0.5) * cells), 0.0, cells - 1.0));
	let row = u32(clamp(floor((at.y * 0.5 + 0.5) * cells), 0.0, cells - 1.0));
	return (u32(at.z) * STAR_CELLS + row) * STAR_CELLS + column;
}

// What the haze leaves of a star along `direction` (its share of the sky h, through_atmosphere's):
// all of it below h 0.17, 0.49 to 0.53, 0.13 to 0.855, none above, so none below the
// horizon (Haze 0-5 at midnight over a black haze: stars at h 0.04-0.1 kept 1.0-1.1, at 0.25-0.49
// 0.45-0.5, at 0.58-0.85 0.12-0.13, at 0.86 and up none)
fn star_haze(direction: vec3<f32>) -> f32 {
	if (sky.haze.w < 0.5) {
		return 1.0;
	}
	var haze = 1.0;
	if (direction.y > 0.0) {
		haze = 1.0 - exp(-sky.haze.x * pow(direction.y + sky.haze.z, -sky.haze.y));
	}
	if (haze < 0.17) {
		return 1.0;
	}
	if (haze < 0.53) {
		return 0.49;
	}
	if (haze < 0.855) {
		return 0.13;
	}
	return 0.0;
}

// Which of the 64 even steps the cell of a face at `column` and `row` has: each cell of a block of 8 x 8 one of its own, in an
// order shuffled by the block
fn star_step(face: u32, column: u32, row: u32) -> u32 {
	let order = star_hash(((face * 8u + row / 8u) * 8u + column / 8u) ^ STAR_SEED);
	var at = ((row % 8u) * 8u + column % 8u) ^ (order & 63u);
	at = (at * ((order >> 6u) | 1u)) & 63u;
	at ^= at >> 3u;
	at = (at * ((order >> 12u) | 1u)) & 63u;
	at ^= at >> 2u;
	return (at + (order >> 18u)) & 63u;
}

// The square root of the sky's radiance `under` the stars in the pixel at `ndc` looking along `direction` (`ddx`, `ddy` its change
// to the next pixel), with each star near enough to cover part of it over it: those in the cells under the corners of
// the square a star's side out from it
fn under_stars(under: vec3<f32>, direction: vec3<f32>, ddx: vec3<f32>, ddy: vec3<f32>, ndc: vec2<f32>) -> vec3<f32> {
	let count = sky.stars.x;
	if (count < 0.5) {
		return under;
	}
	let strength = sky.stars.y;
	let side = sky.stars.z;
	let samples = clamp(u32(sky.images.y), 1u, 4u);
	let state = u32(sky.stars.w);
	var seen = array<u32, 4>(0xffffffffu, 0xffffffffu, 0xffffffffu, 0xffffffffu);
	var shown = under;
	let cells = f32(STAR_CELLS);
	let cell_angle = 4.0 / (cells * cells);
	for (var corner = 0u; corner < 4u; corner++) {
		let sx = select(-side, side, (corner & 1u) != 0u);
		let sy = select(-side, side, (corner & 2u) != 0u);
		let cell = star_cell(direction + ddx * sx + ddy * sy);
		var repeated = false;
		for (var k = 0u; k < corner; k++) {
			repeated = repeated || seen[k] == cell;
		}
		seen[corner] = cell;
		if (repeated) {
			continue;
		}
		let r1 = star_hash(cell ^ STAR_SEED);
		let r2 = star_hash(r1);
		let r3 = star_hash(r2);
		let r4 = star_hash(r3);
		let face = cell / (STAR_CELLS * STAR_CELLS);
		let column = cell % STAR_CELLS;
		let row = (cell / STAR_CELLS) % STAR_CELLS;
		let drawn = (f32(star_step(face, column, row)) + star_unit(r3)) / 64.0;
		let s = (f32(column) + star_unit(r1)) / cells * 2.0 - 1.0;
		let t = (f32(row) + star_unit(r2)) / cells * 2.0 - 1.0;
		let star = normalize(star_direction(face, s, t));
		// the cell's chances of a steady star and of a flickering one: its solid angle at the star times the stars a steradian there
		let solid = cell_angle / pow(1.0 + s * s + t * t, 1.5);
		let steady = count * (1.0 - STAR_FLICKERS) / 12.5663706 * solid;
		let flickering = count * STAR_FLICKERS / 6.2831853 * solid;
		let flickers = drawn >= steady;
		if (flickers && (star.y <= 0.0 || state == 2u || drawn >= steady + flickering)) {
			continue;
		}
		// where it lands, in pixels from this one's centre, against the square it covers
		let clip = frame.view_proj * vec4<f32>(star, 0.0);
		if (clip.w <= 0.0) {
			continue;
		}
		let offset = (clip.xy / clip.w - ndc) * vec2<f32>(0.5, -0.5) * frame.viewport.xy / side;
		var cover = 0.0;
		if (side <= 1.0) {
			for (var sample = 0u; sample < samples; sample++) {
				let inside = abs(offset - SAMPLES[samples - 1u + sample]) <= vec2<f32>(0.5);
				cover += select(0.0, 1.0 / f32(samples), inside.x && inside.y);
			}
		} else {
			cover = max(1.0 - abs(offset.x), 0.0) * max(1.0 - abs(offset.y), 0.0);
		}
		if (cover <= 0.0) {
			continue;
		}
		let ceiling = STAR_CEILINGS[u32(dot(step(STAR_HEIGHTS, vec3<f32>(abs(star.y))), vec3<f32>(1.0)))];
		// (where it fell within the cell's chance is an even chance again, and as evenly spread)
		let chance = select(drawn / steady, (drawn - steady) / flickering, flickers);
		var opacity = ceiling * (STAR_LEAST + (1.0 - STAR_LEAST) * pow(chance, STAR_BEND)) * STAR_KEEPS[state];
		if (flickers) {
			opacity = STAR_FLICKER_LEAST + STAR_FLICKER[state] * ceiling * chance * star_unit(star_hash(r4));
		}
		let kind = star_unit(r4);
		var colour = STAR_COLOURS[3];
		if (kind < STAR_SHARES[0]) {
			colour = STAR_COLOURS[0];
		} else if (kind < STAR_SHARES[1]) {
			colour = STAR_COLOURS[1];
		} else if (kind < STAR_SHARES[2]) {
			colour = STAR_COLOURS[2];
		}
		shown = mix(shown, colour * STAR_WHITE, min(opacity, 1.0) * cover * strength * sqrt(star_haze(star)));
	}
	return shown;
}

// Roblox's skybox layout (render::environment::roblox_sky_direction): (u, v, image), images Bk, Dn,
// Ft, Lf, Rt, Up = 0..5
fn roblox_sky(direction: vec3<f32>) -> vec3<f32> {
	let a = abs(direction);
	var at: vec3<f32>;
	if (a.x >= a.y && a.x >= a.z) {
		if (direction.x > 0.0) {
			at = vec3<f32>(direction.z / a.x, -direction.y / a.x, 3.0);
		} else {
			at = vec3<f32>(-direction.z / a.x, -direction.y / a.x, 4.0);
		}
	} else if (a.y >= a.z) {
		if (direction.y > 0.0) {
			at = vec3<f32>(-direction.z / a.y, -direction.x / a.y, 5.0);
		} else {
			at = vec3<f32>(-direction.z / a.y, direction.x / a.y, 1.0);
		}
	} else if (direction.z > 0.0) {
		at = vec3<f32>(-direction.x / a.z, -direction.y / a.z, 0.0);
	} else {
		at = vec3<f32>(direction.x / a.z, -direction.y / a.z, 2.0);
	}
	return vec3<f32>(at.xy * 0.5 + 0.5, at.z);
}

// `direction`'s (u, v) on the given image of the layout, as `roblox_sky` maps the directions it
// assigns to that image
fn roblox_sky_on(direction: vec3<f32>, image: f32) -> vec2<f32> {
	var at: vec2<f32>;
	switch (i32(image)) {
		case 3: {
			at = vec2<f32>(direction.z, -direction.y) / direction.x;
		}
		case 4: {
			at = vec2<f32>(direction.z, direction.y) / direction.x;
		}
		case 5: {
			at = vec2<f32>(-direction.z, -direction.x) / direction.y;
		}
		case 1: {
			at = vec2<f32>(direction.z, -direction.x) / direction.y;
		}
		case 0: {
			at = vec2<f32>(-direction.x, -direction.y) / direction.z;
		}
		default: {
			at = vec2<f32>(-direction.x, direction.y) / direction.z;
		}
	}
	return at * 0.5 + 0.5;
}

// How much of the tint from below the horizon the sky has a third of the way up the cube's sides (render::environment::SKY_THIRD)
const SKY_THIRD: f32 = 0.471;

// The time of day's radiance tint along `direction` (render::environment::tint_at)
fn tint_at(direction: vec3<f32>) -> vec3<f32> {
	let side = max(abs(direction.x), abs(direction.z));
	var blend = select(1.0, 0.0, direction.y > 0.0);
	if (side > 0.0) {
		let height = direction.y / side;
		blend = select(mix(1.0, SKY_THIRD, saturate(1.5 * height + 0.5)), SKY_THIRD * 1.5 * (1.0 - min(height, 1.0)), height > 1.0 / 3.0);
	}
	let shown = mix(sky.tint_above.rgb, sky.tint_below.rgb, blend);
	return shown * shown;
}

// The skybox seen through the Atmosphere (render::environment::AtmosphereSky::sky)
fn through_atmosphere(direction: vec3<f32>, skybox: vec3<f32>) -> vec3<f32> {
	var haze = 1.0;
	if (direction.y > 0.0) {
		haze = 1.0 - exp(-sky.haze.x * pow(direction.y + sky.haze.z, -sky.haze.y));
	}
	if (haze <= 0.0) {
		return skybox;
	}
	let n2 = direction * direction;
	let light_x = select(sky.haze_light[1].rgb, sky.haze_light[0].rgb, direction.x > 0.0);
	let light_y = select(sky.haze_light[3].rgb, sky.haze_light[2].rgb, direction.y > 0.0);
	let light_z = select(sky.haze_light[5].rgb, sky.haze_light[4].rgb, direction.z > 0.0);
	let light = (light_x * n2.x + light_y * n2.y + light_z * n2.z) / max(n2.x + n2.y + n2.z, 1e-8);
	let lobe = max(0.5 + 0.5 * dot(direction, sky.glare_sun.xyz), 1e-6);
	let glare = sky.glare.rgb * pow(vec3<f32>(lobe), sky.decay.rgb);
	return skybox * (1.0 - haze) + sky.haze_color.rgb * light * haze + glare * (haze * haze);
}

// The skybox drawn from its own images, as the cube would hold it with all their detail. Each
// pixel's mip from its own footprint on the image it samples, as a GPU picks it: the direction's
// screen derivatives `ddx` and `ddy` projected onto that image (continuous across the images' seams,
// where the (u, v)'s own derivatives jump). A view at an angle to the images minifies them in parts
// and Studio blends in coarser mips there (a skybox survey: 99.26 → 99.44 % of pixels within 2
// of 255 against one level for the whole view)
// An image's alpha multiplies what is drawn, the haze of an Atmosphere over it too, so where it is clear the sky is black:
// its colour and its alpha are filtered each on its own (render::recorded_sky_alpha_tests)
fn skybox(direction: vec3<f32>, ddx: vec3<f32>, ddy: vec3<f32>) -> vec3<f32> {
	let rotation = mat3x3<f32>(sky.rotation[0].xyz, sky.rotation[1].xyz, sky.rotation[2].xyz);
	let turned = rotation * direction;
	let at = roblox_sky(turned);
	let du = roblox_sky_on(turned + rotation * ddx, at.z) - at.xy;
	let dv = roblox_sky_on(turned + rotation * ddy, at.z) - at.xy;
	var texel = with_alpha(textureSampleGrad(sky_images, sky_sampler, at.xy, i32(at.z), du, dv), u32(at.z));
	let border = min(at.xy, vec2<f32>(1.0) - at.xy);
	let edge = min(border.x, border.y);
	let span2 = max(dot(du, du), dot(dv, dv));
	// The faces are drawn apart, four samples a pixel (SAMPLES): a pixel on a seam shows each face by the samples it
	// covers, averaged in √ radiance, each face's picture taken at the pixel's middle. Our own recording of a sky with another
	// picture on every face (studio-automation, the scene board's sky/fuzz-11) shows such pixels at 0.26, 0.50 and 0.75 of the
	// bright face beside a black one. Roblox's own sky is drawn the same: no level of its images reaches across a seam
	// (studio-automation, 17 of the board's sky scenes: of the 96 seam pixels that a blend across the faces would change by over
	// 2 of 255, 95 are within 2 of this and 10 within 2 of the blend).
	if (sky.images.y == 4.0 && edge * edge < span2) {
		var seen = vec4<f32>(0.0);
		for (var sample = 0u; sample < 4u; sample++) {
			let offset = SAMPLES[3u + sample];
			let image = roblox_sky(turned + rotation * (ddx * offset.x + ddy * offset.y)).z;
			let on = roblox_sky_on(turned, image);
			let along = roblox_sky_on(turned + rotation * ddx, image) - on;
			let down = roblox_sky_on(turned + rotation * ddy, image) - on;
			let face = with_alpha(textureSampleGrad(sky_images, sky_sampler, on, i32(image), along, down), u32(image));
			seen += 0.25 * vec4<f32>(face.rgb * face.a, face.a);
		}
		texel = vec4<f32>(seen.rgb / max(seen.a, 1e-6), seen.a);
	}
	var radiance = texel.rgb * texel.rgb * sky.images.z;
	if (sky.tint_above.w > 0.5) {
		radiance *= tint_at(direction);
	}
	if (sky.haze.w > 0.5) {
		radiance = through_atmosphere(direction, radiance);
	}
	return radiance * (texel.a * texel.a);
}

@fragment
fn fs_sky(input: FullscreenOutput) -> @location(0) vec4<f32> {
	// the scene target holds √x (mesh.wgsl)
	if (sky.params.z > 0.5) {
		return vec4<f32>(sqrt(sky.background.rgb), sky.background.a);
	}
	if (sky.params.y < 0.5) {
		return vec4<f32>(sqrt(sky.background.rgb) * sky.background.a, sky.background.a);
	}
	// reversed infinite projection: depth 0.5 is a finite point on the pixel's ray
	let point = sky.rays * vec4<f32>(input.ndc, 0.5, 1.0);
	let direction = normalize(point.xyz / point.w);
	let ddx = dpdx(direction);
	let ddy = dpdy(direction);
	var cloud = vec4<f32>(0.0);
	if (sky.clouds.x > 0.5) {
		cloud = buffered_clouds(input.ndc);
	}
	var color: vec3<f32>;
	if (sky.images.x > 0.5) {
		color = skybox(direction, ddx, ddy);
	} else {
		color = textureSampleLevel(sky_cube, sky_sampler, direction, 0.0).rgb;
	}
	// the stars cover the √ radiance, under the exposure (at EV -1 to 1 their strength goes by its square root)
	let starred = under_stars(sqrt(max(color, vec3<f32>(0.0))), direction, ddx, ddy, input.ndc);
	color = starred * starred;
	// the sun and the moon add to the √ radiance (sky-sun: over skyboxes of gray 0 to 255 the sun's
	// centre is (√sky + 1.11)², its texture's value times the weight, at any exposure), the clouds over
	// them (the skybox and its haze behind: clouds stay white over an Atmosphere)
	var shown = sqrt(max(color * sky.params.x, vec3<f32>(0.0)));
	shown += body(sun_texture, 6u, sky.sun, direction, ddx, ddy) * sky.bodies.x;
	shown += body(moon_texture, 7u, sky.moon, direction, ddx, ddy) * sky.bodies.y;
	// an Atmosphere fades the clouds by their elevation
	// (render::clouds::atmosphere_fade; notes/render.md "Clouds")
	if (sky.clouds.x > 0.5 && sky.cloud_spare.z > 0.0) {
		cloud *= exp(-sky.cloud_spare.z * pow(max(direction.y, 0.0175), -sky.cloud_spare.w));
	}
	return vec4<f32>(over_clouds(shown, cloud), 1.0);
}

// fs_sky for the mobile path when stars, clouds and an Atmosphere's haze are off. It reads the sky images' top
// level where fs_sky picks a level for the pixel's footprint: an approximation, bounded by render::mobile_tests.
@fragment
fn fs_sky_simple(input: FullscreenOutput) -> @location(0) vec4<f32> {
	if (sky.params.z > 0.5) {
		return vec4<f32>(sqrt(sky.background.rgb), sky.background.a);
	}
	if (sky.params.y < 0.5) {
		return vec4<f32>(sqrt(sky.background.rgb) * sky.background.a, sky.background.a);
	}
	let point = sky.rays * vec4<f32>(input.ndc, 0.5, 1.0);
	let direction = normalize(point.xyz / point.w);
	let ddx = dpdx(direction);
	let ddy = dpdy(direction);
	var color: vec3<f32>;
	if (sky.images.x > 0.5) {
		let rotation = mat3x3<f32>(sky.rotation[0].xyz, sky.rotation[1].xyz, sky.rotation[2].xyz);
		let turned = rotation * direction;
		let at = roblox_sky(turned);
		let texel = with_alpha(textureSampleLevel(sky_images, sky_sampler, at.xy, i32(at.z), 0.0), u32(at.z));
		let shown = texel.rgb * texel.a;
		color = shown * shown * sky.images.z;
		if (sky.tint_above.w > 0.5) {
			color *= tint_at(direction);
		}
	} else {
		color = textureSampleLevel(sky_cube, sky_sampler, direction, 0.0).rgb;
	}
	var shown = sqrt(max(color * sky.params.x, vec3<f32>(0.0)));
	shown += body(sun_texture, 6u, sky.sun, direction, ddx, ddy) * sky.bodies.x;
	shown += body(moon_texture, 7u, sky.moon, direction, ddx, ddy) * sky.bodies.y;
	return vec4<f32>(shown, 1.0);
}
