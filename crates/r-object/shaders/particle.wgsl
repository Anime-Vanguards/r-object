// Particles (notes/render.md "Particles"): CPU-built quads, textured (with flipbook frames
// cross-faded), tinted, emitting Color² · Brightness, blended over the √-space scene target (alpha
// or additive by LightEmission), like beams.

@group(0) @binding(0) var<uniform> frame: Frame;
// the sky chain the Atmosphere's fog fades into
@group(0) @binding(19) var faded_map: texture_cube<f32>;
@group(0) @binding(5) var linear_sampler: sampler;
// the view's local lights (their voxels light particles, render::voxel_lights)
@group(0) @binding(7) var<storage, read> lights: array<Light>;
// the opaque scene's depth, single-sampled (soft particles)
@group(0) @binding(8) var scene_depth: texture_depth_2d;

@group(1) @binding(0) var particle_texture: texture_2d<f32>;
@group(1) @binding(1) var particle_sampler: sampler;
// the emitter's Detail and Warp textures (white and a flat normal where it has none), repeating
@group(1) @binding(2) var detail_texture: texture_2d<f32>;
@group(1) @binding(3) var warp_texture: texture_2d<f32>;
@group(1) @binding(4) var layer_sampler: sampler;

// the view's lit particles' light (`fs_light_picture`)
@group(2) @binding(0) var light_pictures: texture_2d<f32>;

struct ParticleInput {
	@location(0) position: vec3<f32>,
	// this corner in the current flipbook frame (xy) and the next (zw)
	@location(1) uv: vec4<f32>,
	@location(2) color: vec4<f32>,
	// the depth the particle fades over
	@location(3) soft_depth: f32,
	@location(4) params: vec4<f32>,
	// x the most light emitted per channel, y the share by which the texel's colour is mixed towards
	// white (Fire's sparks), z and w the width and threshold of the texel alpha that shows (z 0: the
	// alpha as is)
	@location(5) extra: vec4<f32>,
	// the emitter's ZOffset
	@location(6) z_offset: f32,
	// what its light is read by (`carried_light`)
	@location(12) lit: vec4<f32>,
}

// A particle's layers at this corner (render::particles::LayerVertex, a buffer of their own): where it reads the detail
// (xy) and the warp (zw); the corner in its flipbook frame (xy) and the frame's size in the sheet (zw); the matrices from
// a warp vector to the move of the frame's read and of the detail's, by columns; AlphaErosion, and 1 where the detail
// and the warp draw
struct LayerInput {
	@location(7) layer_uv: vec4<f32>,
	@location(8) local: vec4<f32>,
	@location(9) warp_base: vec4<f32>,
	@location(10) warp_detail: vec4<f32>,
	@location(11) layer: vec4<f32>,
}

struct ParticleOutput {
	@builtin(position) clip: vec4<f32>,
	@location(0) uv: vec4<f32>,
	@location(1) color: vec4<f32>,
	@location(2) @interpolate(flat) soft_depth: f32,
	@location(3) @interpolate(flat) params: vec4<f32>,
	@location(4) world_position: vec3<f32>,
	@location(5) @interpolate(flat) extra: vec4<f32>,
	@location(6) lit: vec4<f32>,
	// what the fog leaves of it at its corner (fog_kept)
	@location(12) kept: f32,
}

// A particle with layers: `ParticleOutput`'s fields, then its layers' (`LayerInput`), which plain particles never carry
struct LayeredOutput {
	@builtin(position) clip: vec4<f32>,
	@location(0) uv: vec4<f32>,
	@location(1) color: vec4<f32>,
	@location(2) @interpolate(flat) soft_depth: f32,
	@location(3) @interpolate(flat) params: vec4<f32>,
	@location(4) world_position: vec3<f32>,
	@location(5) @interpolate(flat) extra: vec4<f32>,
	@location(6) lit: vec4<f32>,
	@location(7) layer_uv: vec4<f32>,
	@location(8) local: vec4<f32>,
	@location(9) @interpolate(flat) warp_base: vec4<f32>,
	@location(10) @interpolate(flat) warp_detail: vec4<f32>,
	@location(11) @interpolate(flat) layer: vec4<f32>,
	@location(12) kept: f32,
}

fn plain_output(input: LayeredOutput) -> ParticleOutput {
	return ParticleOutput(input.clip, input.uv, input.color, input.soft_depth, input.params, input.world_position, input.extra, input.lit, input.kept);
}

@vertex
fn vs_particle(input: ParticleInput) -> ParticleOutput {
	return particle_vertex(input);
}

fn particle_vertex(input: ParticleInput) -> ParticleOutput {
	var output: ParticleOutput;
	output.clip = clip_position(frame.view_proj, input.position);
	// ZOffset (a negative one alike, draw-order "zstrip") keeps the corner where it is on screen and gives it the depth of its own depth along the
	// view less the offset (what the projection stores for w - ZOffset), so the GPU clips the quad where
	// that depth reaches the near plane or passes it, between corners as it clips any triangle: a square
	// facing the camera shows once ZOffset leaves its middle 0.1 studs or more in front of the eye
	// (particle-zoffset-near: 10 studs off at ZOffset 9.88, not 9.9), and a flat or tilted one only the
	// share its corners' depths leave between those bounds (`fixtures/draw-order.luau` "zcut", "zcut2"
	// in a Roblox client: Size 3 squares lying flat with ZOffset 30 show their far part from 2.5 studs
	// short of it to 1.5 past, nothing from 2 past; Size 1.5 ones whole from 2 studs past, nothing at 1)
	if (input.z_offset != 0.0) {
		let moved = output.clip.w - input.z_offset;
		let share = frame.planes.x;
		output.clip.z = output.clip.w * (frame.camera_position.w / select(moved, -1e-6, abs(moved) < 1e-6) - share) / (1.0 - share);
	}
	output.uv = input.uv;
	output.color = input.color;
	output.soft_depth = input.soft_depth;
	output.params = input.params;
	output.world_position = input.position;
	output.extra = input.extra;
	output.lit = input.lit;
	// Lighting's fog is worked out at the four corners and carried between them, not at each pixel as over a beam:
	// a square of Size 2 seven studs off in a black fog to 10 keeps 0.178 of its light all the way up its middle and
	// 0.193 to 0.163 across it, straight, where its pixels' own distances give 0.215 to 0.223 and 0.232 to 0.198
	// (its quad reaches one Size to each side, so its corners are further off than any of what shows)
	// It is taken at the depth the particle's ZOffset gives it (z-fog); a beam's fog, and the light of both, are taken where
	// they stand. The clamp keeps a file's endless ZOffset from leaving no number of it.
	output.kept = fog_kept(frame, input.position - frame.light_cluster_view.xyz * clamp(input.z_offset, -1e9, 1e9));
	return output;
}

// A particle with layers: its corner as `vs_particle` places it, and its layers
@vertex
fn vs_particle_layered(input: ParticleInput, layers: LayerInput) -> LayeredOutput {
	let plain = particle_vertex(input);
	return LayeredOutput(plain.clip, plain.uv, plain.color, plain.soft_depth, plain.params, plain.world_position, plain.extra, plain.lit, layers.layer_uv, layers.local, layers.warp_base, layers.warp_detail, layers.layer, plain.kept);
}

// How many texels across and down the picture of its light is that a particle is drawn with: 8 at graphics quality levels 15 to 21 (a client
// takes 4 at levels 8 to 14 and 2 at 1 to 7, r-object 8 at each). render::particles::in_light::LIGHT_TEXELS
const LIGHT_TEXELS: f32 = 8.0;

// The most light a texel holds as a colour alone. A client keeps the pictures in 8 bits a channel, so a particle's light lies on whole steps of 0.0466 at the
// texels' middles, and the card puts it there: cut down to 1/4096 of the range, then on the nearest of the 255 steps (all of 130,000 values
// but 31, written into such a target by a desktop card). By that rule 456 of the 462 lights recorded a step apart come out right, 461
// with the sun's, Ambient's and OutdoorAmbient's own shares free, which then agree on the step within 0.1 % (studio-automation light-steps)
const MOST_LIGHT: f32 = 11.877;
// Brighter light lies in a client on the steps of such a colour and, in the texel's alpha, how many times it, the same for all three channels: a
// whole number of 255ths, 13 of them up to MOST_LIGHT, and of a brighter light the least that leaves its strongest channel a colour of at most 1,
// up to all 255 of them. That is 232.97 of light here, about 233 by a client's greys. The rule is the one that fits the recordings
// (recorded_effect_light_tests.rs), however a client keeps it. Between the texels the colour and the times are each mixed by themselves, as between
// the lights' voxels (common.wgsl VOXEL_FULL).
const LIGHT_TIMES: f32 = 13.0;

// The light on a particle. A client works it out as a picture of LIGHT_TEXELS across and down, each texel by the light at its own middle, and
// draws the picture over the square with its outermost texels' middles at the edges, in straight lines from one middle to the next. So a
// particle takes its light a little nearer its centre than it draws, and a big one beside small lamps shows the texels, turned with its
// Rotation and stretched with its Squash (soft-lights: grid-lamps, grid-shade).
// `lit` (render::particles::in_light::carried) holds its place in the particle's picture, in texels (xy), and which of `light_pictures` that
// is (z), its w 1. One for which there was no picture left holds where this pixel reads the light, its w 0.
fn carried_light(lit: vec4<f32>) -> vec3<f32> {
	if (lit.w < 0.5) {
		return light_there(lit.xyz);
	}
	let size = vec2<f32>(textureDimensions(light_pictures));
	let index = round(lit.z);
	let across = size.x / LIGHT_TEXELS;
	let row = floor((index + 0.5) / across);
	// (a pixel at the particle's edge has its middle past it: held to the picture, not to run into the next one)
	let texel = vec2<f32>(index - row * across, row) * LIGHT_TEXELS + clamp(lit.xy, vec2<f32>(0.5), vec2<f32>(LIGHT_TEXELS - 0.5));
	let held = textureSampleLevel(light_pictures, linear_sampler, texel / size, 0.0);
	return held.rgb * (held.a * (255.0 / LIGHT_TIMES) * MOST_LIGHT);
}

// What lights a particle that takes its light at `read_at`: as beams (shadow.wgsl `even_light`), but by the light grid alone, its voxel sun
// too, and by the local lights' voxels
fn light_there(read_at: vec3<f32>) -> vec3<f32> {
	let lit = even_light(read_at, light_grid_sun(read_at, vec3<f32>(0.0)));
	if (camera_distance(frame, read_at) < VOXEL_LIGHT_REACH) {
		return lit + voxel_lights(read_at) * VOXEL_LIGHT_PARTICLES;
	}
	return lit;
}

struct LightPicture {
	@builtin(position) clip: vec4<f32>,
	// where the square's corners take their light (render::particles::in_light::LightPicture), round from the first
	@location(0) @interpolate(flat) first: vec3<f32>,
	@location(1) @interpolate(flat) second: vec3<f32>,
	@location(2) @interpolate(flat) third: vec3<f32>,
	@location(3) @interpolate(flat) fourth: vec3<f32>,
}

// Each lit particle's picture into its LIGHT_TEXELS square of their texture, row by row
@vertex
fn vs_light_picture(@builtin(vertex_index) vertex: u32, @builtin(instance_index) index: u32, @location(0) first: vec4<f32>, @location(1) second: vec4<f32>, @location(2) third: vec4<f32>, @location(3) fourth: vec4<f32>) -> LightPicture {
	// (the first two corners' w: how many pictures it holds across and down)
	let across = u32(first.w);
	let corner = vec2<f32>(f32(vertex & 1u), f32(vertex >> 1u));
	let place = (vec2<f32>(f32(index % across), f32(index / across)) + corner) / vec2<f32>(first.w, second.w);
	return LightPicture(vec4<f32>(place.x * 2.0 - 1.0, 1.0 - place.y * 2.0, 0.0, 1.0), first.xyz, second.xyz, third.xyz, fourth.xyz);
}

// One texel of it. A client works out where only the square's corners take their light, and goes in straight lines between them over two
// triangles, which meet from the first corner to the third. So a particle hundreds of studs wide beside the camera takes it much nearer than 6
// studs to itself, its corners being far to a side (soft-lights: lamp-aside).
@fragment
fn fs_light_picture(input: LightPicture) -> @location(0) vec4<f32> {
	let at = fract(input.clip.xy / LIGHT_TEXELS);
	let across = select(input.third - input.fourth, input.second - input.first, at.x >= at.y);
	let down = select(input.fourth - input.first, input.third - input.second, at.x >= at.y);
	let light = light_there(input.first + across * at.x + down * at.y) / MOST_LIGHT;
	let times = clamp(ceil(max(light.r, max(light.g, light.b)) * LIGHT_TIMES), LIGHT_TIMES, 255.0);
	return vec4<f32>(light * (LIGHT_TIMES / times), times / 255.0);
}

// A particle at this pixel: its emitted radiance, its opacity (the particle's times its texel's) and
// the particle's own (its fade over life and the soft fade, without the texel's).
struct ParticleLight {
	radiance: vec3<f32>,
	alpha: f32,
	opacity: f32,
}

// Whether the draw's flipbook cross-fades its frames (render::particles::ParticleDraw::cross_fades): a
// draw whose particles all show one frame reads only it, which is what the cross-fade gives at 0 (Ant
// King's particles 2.25 -> 2.19 ms a view)
override CROSS_FADE: bool = true;

// The particle's texel at this pixel
fn particle_texel(input: ParticleOutput) -> vec4<f32> {
	return frame_texel(input, input.uv);
}

// The texel of the frames read at `uv` (the current frame's xy, the next's zw), cross-faded. A client weighs
// each frame's colour by its alpha as it fades between them, so the colour under a transparent frame's texels
// counts for nothing (fixtures/playback-timing.luau "crossfade", a 0.747 client: a white frame fading into a
// transparent one reads 223 / 204 / 174 / 130 at blends 0, 1/6, 1/3 and 1/2 whether black or white lies
// under the transparent one, Normal and additive alike; mixed straight, the black one read 179 / 112 / 46).
fn frame_texel(input: ParticleOutput, uv: vec4<f32>) -> vec4<f32> {
	if (CROSS_FADE) {
		let shown = textureSample(particle_texture, particle_sampler, uv.xy);
		let next = textureSample(particle_texture, particle_sampler, uv.zw);
		let blend = input.params.w;
		let alpha = mix(shown.a, next.a, blend);
		let weighted = mix(shown.rgb * shown.a, next.rgb * next.a, blend) / max(alpha, 1e-6);
		let colour = select(mix(shown.rgb, next.rgb, blend), weighted, alpha > 1e-6);
		return vec4<f32>(colour, alpha);
	}
	return textureSample(particle_texture, particle_sampler, uv.xy);
}

// The texel of a particle with layers (crate::scene::particles::Layers): the warp moves where it reads its frame,
// clamped to the frame, and where it reads the detail; AlphaErosion eats its alpha from the faintest up; a detail
// lies over the texture's colour by its own alpha, the texture keeping its alpha (any texture draws white under an
// opaque white detail)
fn layered_texel(input: LayeredOutput, plain: ParticleOutput) -> vec4<f32> {
	let vector = textureSample(warp_texture, layer_sampler, input.layer_uv.zw).rg * 2.0 - 1.0;
	let warped = input.layer.z > 0.5;
	let cell = input.local.zw;
	let moved = clamp(input.local.xy + mat2x2<f32>(input.warp_base.xy, input.warp_base.zw) * vector, vec2<f32>(0.0), vec2<f32>(1.0));
	let shift = (moved - input.local.xy) * cell;
	let uv = select(input.uv, input.uv + vec4<f32>(shift, shift), warped);
	let detail_uv = input.layer_uv.xy + select(vec2<f32>(0.0), mat2x2<f32>(input.warp_detail.xy, input.warp_detail.zw) * vector, warped);
	let detail = textureSample(detail_texture, layer_sampler, detail_uv);
	var texel = frame_texel(plain, uv);
	let erosion = input.layer.x;
	if (erosion > 0.0) {
		texel.a = select(0.0, saturate((texel.a - erosion) / (1.0 - erosion)), erosion < 1.0);
	}
	if (input.layer.y > 0.5) {
		texel = vec4<f32>(mix(texel.rgb, detail.rgb, detail.a), texel.a);
	}
	return texel;
}

// How much of the pixel the texel covers: its alpha, or a legacy effect's above a threshold of it over a
// width (`extra.w`, `extra.z`)
fn particle_coverage(input: ParticleOutput, texel: vec4<f32>) -> f32 {
	return select(texel.a, saturate((texel.a - input.extra.w) / max(input.extra.z, 1e-4)), input.extra.z > 0.0);
}

fn particle_light(input: ParticleOutput, texel: vec4<f32>) -> ParticleLight {
	// colours decode with a square, like part colours and decal textures; Fire's sparks mix their
	// texel's colour towards white first (`extra.y`: in a Roblox client their black texels give 0.24
	// of white ones' light, scene::legacy)
	let tint = mix(texel.rgb, vec3<f32>(1.0), input.extra.y);
	let albedo = input.color.rgb * input.color.rgb * tint * tint;
	// soft: opacity fades in over the particle's Size in front of the surface behind it, by view depth
	// (particle-soft: 0.13 / 0.33 / 0.68 / 1 at 0.1 / 0.25 / 0.5 / 0.75 studs for Size 0.75;
	// particle-soft-size: 0.25 and 0.5 at 0.5 and 1 for Size 2, 0.40 and 0.82 at 0.1 and 0.2 for 0.25)
	let pixel = vec2<i32>(input.clip.xy);
	let near = frame.camera_position.w;
	let share = frame.planes.x;
	let own = near / max(near_over_distance(input.clip.z, share), 1e-9);
	var gap = near / max(near_over_distance(textureLoad(scene_depth, pixel, 0), share), 1e-9) - own;
	// that surface's depth is the one at the pixel's first sample. In the scene board's flipbook scenes (animated-textures, Roblox
	// 0.751: a 64 stud particle upright over a floor, 112 studs off) its opacity reads 0.0060 +- 0.0007 over what the floor at the
	// pixels' middles gives, all the way down the fade; at the first samples it would be 0.0057 over. The pixels beside it are read
	// only where the particle fades.
	if (abs(gap) < 1.25 * input.soft_depth) {
		gap = near / max(near_over_distance(first_sample_depth(scene_depth, pixel, frame.scene_samples), share), 1e-9) - own;
	}
	// by the distance to that surface either side of it: a particle behind a SurfaceAppearance in
	// AlphaMode Transparency shows in the samples it leaves open, faded by how far behind it is
	// (particle-sa-coverage: 0.5, 1 and 2 studs behind a quad covering 2-3 of the 4 samples, the panel
	// 2.5, 2 and 1 behind them, it shows 0.18, 0.48 and 2.2 times as much as faded by the panel)
	let soft = saturate(abs(gap) / max(input.soft_depth, 1e-4));
	let alpha = saturate(input.color.a * particle_coverage(input, texel)) * soft;
	let opacity = saturate(input.color.a) * soft;
	var lit = vec3<f32>(0.0);
	if (input.params.y > 0.0) {
		lit = carried_light(input.lit);
	}
	let weight = sqrt(input.params.y);
	// capped per channel like transparent Neon once the texture's alpha is in, before Transparency: √x
	// times the texel's alpha at most √7.75 once exposed, as surfaces are (particle-bright: faint red
	// squares stop brightening at Brightness 4, x = 7.74, alpha and additive alike; in a Roblox client
	// at -2 EV they brighten to Brightness 15-25 and at +2 EV stop at Brightness 1, each EV's plateau
	// as this cap gives it; particle-sheets: an effect's soft blue sheets at Brightness 10-25 keep their
	// hue and read 0.68-0.77 of Studio's light under a plain cap, 0.90-1.02 with this one, 46-73 % of
	// their pixels within 8 against 9-35 %); the cap of a legacy effect that glows is beyond any (its
	// emitter's `extra.x`). The light of lamps (and the sun's, which is in the same picture) stops there like its own: under a black particle of
	// Transparency 0.2 one beside a lamp of Brightness 66 shows the 98 of an unlit one (recorded_effect_light_tests.rs)
	// A Smoke's light, its `extra.x` below 0, stops there before the texture's alpha is in: at 0 EV its thin puffs get no brighter from a lamp
	// of 12 on
	let cap = abs(input.extra.x) / frame.environment.z / select(max(texel.a * texel.a, 1e-4), 1.0, input.extra.x < 0.0);
	let radiance = min(albedo * (input.params.x * (1.0 - weight) + lit * weight), vec3<f32>(cap));
	return ParticleLight(radiance, alpha, opacity);
}

// Where the texel covers nothing the particle's alpha is 0 and both its outputs are exact zeros, which
// blending (One / OneMinusSrcAlpha, the legacy layer's Zero / OneMinusSrcAlpha) leaves the target as it
// was: such pixels return them before the light, the soft depth and the fog (an aura at 1650
// px, its textures' clear corners: its particles 3.28 -> 2.67 ms a view, a map's at 4K 1.45 ->
// 1.17)
@fragment
fn fs_particle(input: ParticleOutput) -> @location(0) vec4<f32> {
	return particle_shade(input, particle_texel(input));
}

// A particle with layers (render::particles::ParticleDraw::layers), shaded as `fs_particle` shades the texel its layers give
@fragment
fn fs_particle_layered(input: LayeredOutput) -> @location(0) vec4<f32> {
	let plain = plain_output(input);
	return particle_shade(plain, layered_texel(input, plain));
}

fn particle_shade(input: ParticleOutput, texel: vec4<f32>) -> vec4<f32> {
	if (particle_coverage(input, texel) == 0.0) {
		discard;
	}
	let light = particle_light(input, texel);
	// fog fades what it shows and covers alike
	let alpha = light.alpha * input.kept;
	// the background keeps 1 - min(1, opacity · (1 - LightEmission)): negative LightEmission makes a
	// particle more opaque, never darker than its own colour (particle-basic: negative-half is 129
	// over black and white)
	return vec4<f32>(layer_steps(frame, sqrt(max(light.radiance, vec3<f32>(0.0))) * alpha), saturate(alpha * (1.0 - input.params.z)));
}

// Legacy effects (notes/render.md "Legacy effects") blend in linear light: premultiplied radiance over
// a layer of their own (rgb their light, a the transmittance of what is behind), composited over the
// scene (shaders/legacy.wgsl). They take the surfaces' fog, additive light fading (not measured).
@fragment
fn fs_particle_linear(input: ParticleOutput) -> @location(0) vec4<f32> {
	let texel = particle_texel(input);
	if (particle_coverage(input, texel) == 0.0) {
		return vec4<f32>(0.0);
	}
	let light = particle_light(input, texel);
	var radiance = light.radiance;
	if (frame.atmosphere.w > 0.0) {
		radiance = atmosphere_fog(frame, faded_map, linear_sampler, input.world_position, radiance, saturate(input.params.z));
	} else if (frame.fog.z > 0.5) {
		radiance = linear_fog(frame, input.world_position, radiance, saturate(input.params.z));
	}
	return vec4<f32>(max(radiance, vec3<f32>(0.0)) * light.alpha, saturate(light.alpha * (1.0 - input.params.z)));
}

// What blends stops at a brightness of 7.76 (EXPOSED_CAP) each time it blends, the cap a single particle has, where r-object's float
// target adds on (render::Renderer's transparent draws, `TargetCap`). Over the place of what added past it, before what
// blends over that and once at the end, a triangle covering the view takes the target down to the cap (blended with
// Min): a stack of additive white squares under a black one of Transparency 0.5 reads 224 of 255 in a Roblox
// client (half the cap); at Transparency 0.2, 97.
@vertex
fn vs_target_cap(@builtin(vertex_index) index: u32) -> @builtin(position) vec4<f32> {
	let uv = vec2<f32>(f32((index << 1u) & 2u), f32(index & 2u));
	return vec4<f32>(uv * 2.0 - 1.0, 0.0, 1.0);
}

@vertex
fn vs_target_cap_quad(@location(0) ndc: vec2<f32>) -> @builtin(position) vec4<f32> {
	return vec4<f32>(ndc, 0.0, 1.0);
}

@fragment
fn fs_target_cap() -> @location(0) vec4<f32> {
	return vec4<f32>(vec3<f32>(sqrt(EXPOSED_CAP / frame.environment.z)), 1.0);
}
