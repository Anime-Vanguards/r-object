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
	// the skybox's own images: x 1 when drawn from them (else the cube), y sample count, z the radiance of a texel
	// of 1, w 1 when they are the default sky's own, blended where two meet (render::SkyImages::seamless)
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
	// the stars (render::star_uniform): x how many, y their light as a share of midnight's, z a star's
	// side in the target's pixels, w 1 for twilight's stars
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

// The stars (notes/render.md "Sky elements"): StarCount stars (up to 5,000) strewn over the whole sky, 0.635 of them above the
// horizon and the rest below (fitted with STAR_DENSITY), each a square one pixel across at any field of view, its
// strength spread over the pixels it covers. Every StarCount change strews them anew in Roblox, so only their statistics
// can match: they are strewn here once and for all, a star in some of the cells of a 64 x 64 grid on
// each face of a cube, each cell's chance its solid angle times the density.
const STAR_CELLS: u32 = 64u;
const STAR_ABOVE: f32 = 0.635;
// How many stars are strewn for each of StarCount, and each one's strength: what it adds to the square root of the sky's light
// (the tone curve's input, under the exposure) where it covers a pixel whole, at midnight. It lies anywhere between STAR_LEAST
// of one of four ceilings and that ceiling, and which ceilings there are goes by the star's height: the lowest alone below the
// horizon, and from 9, 17.5 and 37 degrees up (STAR_STEPS, sines) more and more the higher ones. Read off the scene board's night scenes as our own automation tool recorded them (studio-automation,
// Studio 0.751.0.7511587, two sessions each): a star's pixels lie at whole quarters of its strength over the sky there (next to
// the fullest one 1/3, 1/2 or all of it) and its colour the same at every height, neither of which holds in the light itself.
// 3,640 stars on 12 views at midnight, what is too faint to find allowed for, and 3,730 on 11 others, each half fitted alone
// within 0.03 of these; the flat pieces hold on the half left out better than any smooth curve with a smooth fade.
const STAR_DENSITY: f32 = 0.885;
const STAR_CEILINGS = vec4<f32>(0.442, 0.694, 1.0, 1.244);
const STAR_LEAST: f32 = 0.23;
const STAR_STEPS = vec4<f32>(0.0, 0.156, 0.301, 0.602);
// (the shares of stars up to each ceiling but the last, by height)
const STAR_CEILING_SHARES = array<vec3<f32>, 5>(vec3<f32>(1.0, 1.0, 1.0), vec3<f32>(0.7, 1.0, 1.0), vec3<f32>(0.31, 1.0, 1.0), vec3<f32>(0.147, 0.356, 0.955), vec3<f32>(0.138, 0.337, 0.497));
// Twilight's stars (render::environment::STAR_NIGHT): so many of the night's, under ceilings of their own, fitted alike on nine
// recorded scenes with the sun from 7.1 degrees under the horizon to 1.4 over it and checked on seven others
const STAR_TWILIGHT: f32 = 0.79;
const STAR_TWILIGHT_CEILINGS = vec4<f32>(0.116, 0.215, 0.381, 0.612);
const STAR_TWILIGHT_LEAST: f32 = 0.59;
const STAR_TWILIGHT_SHARES = array<vec3<f32>, 5>(vec3<f32>(0.97, 0.98, 0.99), vec3<f32>(0.17, 0.17, 0.94), vec3<f32>(0.47, 0.59, 0.97), vec3<f32>(0.29, 0.57, 0.85), vec3<f32>(0.27, 0.47, 0.85));
// Their colours in those square roots, as a share of the strength, four kinds: white, blue, purple and orange, and the shares of
// stars up to each (0.40, 0.25, 0.20, 0.15, the same on both halves of the views)
const STAR_COLOURS = array<vec3<f32>, 4>(vec3<f32>(1.0, 0.944, 0.9), vec3<f32>(0.702, 0.753, 0.93), vec3<f32>(0.753, 0.423, 0.93), vec3<f32>(1.0, 0.727, 0.582));
const STAR_SHARES = array<f32, 3>(0.4, 0.65, 0.85);
// A pixel takes a quarter of a star's strength for each of these four points (pixels, y down, from its
// centre: the usual 4x multisampling pattern) the star's square covers, four quarters in all wherever
// it lies: the recorded stars' fullest pixels hold a half, three quarters or all of their strength and nothing between.
// Supersampled (a star's side over one pixel) the share over each pixel stands in.
const STAR_SAMPLES = array<vec2<f32>, 4>(vec2<f32>(-0.125, -0.375), vec2<f32>(0.375, -0.125), vec2<f32>(-0.375, 0.125), vec2<f32>(0.125, 0.375));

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

// What the stars add to the square root of the sky's radiance in the pixel at `ndc` looking along `direction` (`ddx`, `ddy` its change
// to the next pixel): each star near enough to cover part of it, in the cells under the corners of
// the square a star's side out from it
fn stars(direction: vec3<f32>, ddx: vec3<f32>, ddy: vec3<f32>, ndc: vec2<f32>) -> vec3<f32> {
	let count = sky.stars.x;
	if (count < 0.5) {
		return vec3<f32>(0.0);
	}
	let side = sky.stars.z;
	let twilight = sky.stars.w > 0.5;
	var seen = array<u32, 4>(0xffffffffu, 0xffffffffu, 0xffffffffu, 0xffffffffu);
	var added = vec3<f32>(0.0);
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
		let r0 = star_hash(cell ^ 0x5bd1e995u);
		let r1 = star_hash(r0);
		let r2 = star_hash(r1);
		let r3 = star_hash(r2);
		let r4 = star_hash(r3);
		let face = cell / (STAR_CELLS * STAR_CELLS);
		let column = cell % STAR_CELLS;
		let row = (cell / STAR_CELLS) % STAR_CELLS;
		let s = (f32(column) + star_unit(r1)) / cells * 2.0 - 1.0;
		let t = (f32(row) + star_unit(r2)) / cells * 2.0 - 1.0;
		let star = normalize(star_direction(face, s, t));
		// the cell's chance: its solid angle at the star times the stars a steradian there
		let solid = cell_angle / pow(1.0 + s * s + t * t, 1.5);
		let density = count * STAR_DENSITY * select(1.0, STAR_TWILIGHT, twilight) * select(1.0 - STAR_ABOVE, STAR_ABOVE, star.y > 0.0) / 6.2831853;
		if (star_unit(r0) >= density * solid) {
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
			for (var sample = 0u; sample < 4u; sample++) {
				let inside = abs(offset - STAR_SAMPLES[sample]) <= vec2<f32>(0.5);
				cover += select(0.0, 0.25, inside.x && inside.y);
			}
		} else {
			cover = max(1.0 - abs(offset.x), 0.0) * max(1.0 - abs(offset.y), 0.0);
		}
		if (cover <= 0.0) {
			continue;
		}
		let quantile = star_unit(r3);
		// the ceiling by the quantile, then how far up to it by what is left of the quantile
		let band = u32(dot(step(STAR_STEPS, vec4<f32>(star.y)), vec4<f32>(1.0)));
		let shares = vec4<f32>(select(STAR_CEILING_SHARES[band], STAR_TWILIGHT_SHARES[band], twilight), 1.0);
		let index = u32(dot(step(shares.xyz, vec3<f32>(quantile)), vec3<f32>(1.0)));
		var under = 0.0;
		if (index > 0u) {
			under = shares[index - 1u];
		}
		let up = (quantile - under) / max(shares[index] - under, 1e-6);
		let ceiling = select(STAR_CEILINGS, STAR_TWILIGHT_CEILINGS, twilight)[index];
		let least = select(STAR_LEAST, STAR_TWILIGHT_LEAST, twilight);
		let own = ceiling * (least + (1.0 - least) * up);
		let kind = star_unit(r4);
		var colour = STAR_COLOURS[3];
		if (kind < STAR_SHARES[0]) {
			colour = STAR_COLOURS[0];
		} else if (kind < STAR_SHARES[1]) {
			colour = STAR_COLOURS[1];
		} else if (kind < STAR_SHARES[2]) {
			colour = STAR_COLOURS[2];
		}
		added += colour * (own * cover * sqrt(star_haze(star)));
	}
	return added * sqrt(sky.stars.y);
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

// The face across the closest edge, at the same point along that edge. Dropping the major axis
// picks the next face. Its projection divides by the second-largest component, so scale it back
// by the ratio of the two components to land on the edge in both images.
fn skybox_neighbour(turned: vec3<f32>, edge: f32) -> vec3<f32> {
	let major = abs(turned);
	var across = turned;
	if (major.x >= major.y && major.x >= major.z) {
		across.x = 0.0;
	} else if (major.y >= major.z) {
		across.y = 0.0;
	} else {
		across.z = 0.0;
	}
	let face = roblox_sky(across).z;
	let uv = (roblox_sky_on(turned, face) - 0.5) * (1.0 - 2.0 * edge) + 0.5;
	return vec3<f32>(uv, face);
}

// A bilinear tap reaches the next face within half a texel of this level, before the two levels
// are mixed. Using the full-size face's half texel misses the wider seam in a wide view
// (the scene board's default-9, celestial-hidden and sky-horizon-clock9).
fn skybox_level(at: vec3<f32>, other: vec3<f32>, edge: f32, level: f32) -> vec4<f32> {
	let own = with_alpha(textureSampleLevel(sky_images, sky_sampler, at.xy, i32(at.z), level), u32(at.z));
	let weight = 0.5 - edge * f32(textureDimensions(sky_images, i32(level)).x);
	if (weight <= 0.0) {
		return own;
	}
	let neighbour = with_alpha(textureSampleLevel(sky_images, sky_sampler, other.xy, i32(other.z), level), u32(other.z));
	return mix(own, neighbour, weight);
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
	// Only the default sky's images blend across faces. A custom sky's keep their edges, even square
	// ones (lane-sky-seam-custom-square). When minifying, the coarser level's half texel spans
	// at most one footprint. Check the actual levels only in that narrow strip.
	let size = f32(textureDimensions(sky_images).x);
	let border = min(at.xy, vec2<f32>(1.0) - at.xy);
	let edge = min(border.x, border.y);
	let span2 = max(dot(du, du), dot(dv, dv));
	// A custom sky's faces are drawn apart, four samples a pixel (STAR_SAMPLES): a pixel on a seam shows each face by the
	// samples it covers, averaged in √ radiance, each face's picture taken at the pixel's middle. Our own recording of a sky
	// with another picture on every face (studio-automation, the scene board's sky/fuzz-11) shows such pixels at 0.26, 0.50
	// and 0.75 of the bright face beside a black one.
	if (sky.images.w < 0.5 && sky.images.y == 4.0 && edge * edge < span2) {
		var seen = vec4<f32>(0.0);
		for (var sample = 0u; sample < 4u; sample++) {
			let offset = STAR_SAMPLES[sample];
			let image = roblox_sky(turned + rotation * (ddx * offset.x + ddy * offset.y)).z;
			let on = roblox_sky_on(turned, image);
			let along = roblox_sky_on(turned + rotation * ddx, image) - on;
			let down = roblox_sky_on(turned + rotation * ddy, image) - on;
			let face = with_alpha(textureSampleGrad(sky_images, sky_sampler, on, i32(image), along, down), u32(image));
			seen += 0.25 * vec4<f32>(face.rgb * face.a, face.a);
		}
		texel = vec4<f32>(seen.rgb / max(seen.a, 1e-6), seen.a);
	}
	if (sky.images.w > 0.5 && (edge * size < 0.5 || edge * edge < span2)) {
		let lod = min(0.5 * log2(max(1.0, span2 * size * size)), f32(textureNumLevels(sky_images) - 1u));
		let coarse = ceil(lod);
		// A coarse mip can reach past a seam even when all four samples stay on this face
		// (fog-gradient-end60 and straight-up). Only extend the base blend where a sample
		// crosses. The four offsets come in opposite pairs, so two projections suffice.
		let reach = max(abs(du * STAR_SAMPLES[0].x + dv * STAR_SAMPLES[0].y), abs(du * STAR_SAMPLES[1].x + dv * STAR_SAMPLES[1].y));
		let covered = select(reach.y, reach.x, border.x <= border.y) >= edge;
		if ((sky.images.y != 4.0 || edge * size < 0.5 || covered) && edge * f32(textureDimensions(sky_images, i32(coarse)).x) < 0.5) {
			let other = skybox_neighbour(turned, edge);
			texel = skybox_level(at, other, edge, floor(lod));
			if (fract(lod) > 0.0) {
				texel = mix(texel, skybox_level(at, other, edge, coarse), fract(lod));
			}
		}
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
	// the stars add to the √ radiance, under the exposure (at EV -1 to 1 their strength goes by its square root)
	color = max(color, vec3<f32>(0.0));
	let starred = sqrt(color) + stars(direction, ddx, ddy, input.ndc);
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
