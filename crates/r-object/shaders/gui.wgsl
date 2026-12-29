// SurfaceGuis and BillboardGuis (notes/render.md "GUIs"): r-interface's image of a GUI's content on a quad
// (a part's face, or facing the camera at its anchor's depth), lit by LightInfluence and blended over
// the √-space scene target; AlwaysOnTop ones are drawn over the finished image as they are.

@group(0) @binding(0) var<uniform> frame: Frame;
// the view's local lights (lights.wgsl)
@group(0) @binding(7) var<storage, read> lights: array<Light>;
// the sky chain the Atmosphere's fog fades into
@group(0) @binding(19) var faded_map: texture_cube<f32>;
@group(0) @binding(5) var linear_sampler: sampler;

@group(1) @binding(0) var gui_texture: texture_2d<f32>;
@group(1) @binding(1) var gui_sampler: sampler;

// A ViewportFrame's world (scene::guis::Viewport), straight alpha in display values: a window's as
// this view's camera draws it, the view's size, with the share of each pixel an opaque surface of it
// covers; a framed one's as its own camera draws it, the frame's proportions (mode.x 1). The frame's
// rect in the quad's uv and the image's tint (ImageColor3, its opacity in w: 0 for a GUI that shows no
// world); an ImageLabel's image from its own texture (mode.x 2) is laid in as a framed one's picture, and so is a background drawn as a
// shape (mode.x 3: tint its colour and opacity, colors[0] its stroke's opacity and colour); a framed one's UIGradient: t = plane.x · x + plane.y · y + plane.z over the frame (x, y its
// fractions), mode.y colour keypoints (t, r, g, b) and mode.z transparency ones (t, value); mode.w 1 for an image, a shape or a framed world
// whose quad is its rect and no more; corner.xy
// its UICorner's radius in the quad's uv (0: square corners), corner.z a framed one's Rotation (radians,
// clockwise) and corner.w the quad's pixels per uv across over those down
struct GuiWindow {
	rect: vec4<f32>,
	tint: vec4<f32>,
	mode: vec4<f32>,
	plane: vec4<f32>,
	colors: array<vec4<f32>, 20>,
	transparency: array<vec4<f32>, 20>,
	corner: vec4<f32>,
	// an image's coordinates at the rect's corners (mode.x 2); the background r-interface drew under a framed world (scene::guis `held`)
	// (mode.x 1: its colour, its opacity in w, 0 without one); a shape's edges in uv down (mode.x 3): a device pixel, how far its
	// stroke reaches, that stroke's outer corners' radius, and how much further the box it is drawn in goes
	image: vec4<f32>,
	// the TextStroke of the letters the image holds (colour, opacity in w: 0 without one)
	text_stroke: vec4<f32>,
	// what the objects that hold a world, an image or a shape leave of the canvas for it (left, top, right, bottom in the quad's uv)
	clip: vec4<f32>,
	// how far a turned framed world (mode.x 1) is drawn, in its rect's fractions: a device pixel past its sides (render::guis
	// FramedDraw::reach)
	reach: vec4<f32>,
	// the opacity of the CanvasGroups a framed world (mode.x 1) is in, which `tint` holds too, in x
	group: vec4<f32>,
}
@group(2) @binding(0) var window_texture: texture_2d<f32>;
@group(2) @binding(1) var window_sampler: sampler;
@group(2) @binding(2) var<uniform> gui_window: GuiWindow;
@group(2) @binding(3) var window_share: texture_2d<f32>;

struct GuiInput {
	@location(0) position: vec3<f32>,
	@location(1) uv: vec2<f32>,
	@location(2) normal: vec3<f32>,
	// x LightInfluence, y Brightness, z overlay transparency, w how its letters are read (gui_letters)
	@location(3) params: vec4<f32>,
	// the colour and opacity of a letter drawn from its distance field, or of one draw of a name over a head (fs_gui_name)
	@location(4) letter: vec4<f32>,
	// where a billboard's letter starts in the view's pixels and in its sheet, and how much of the sheet a pixel goes on by (letter_place)
	@location(5) start: vec4<f32>,
	@location(6) step: vec2<f32>,
}

struct GuiOutput {
	@builtin(position) clip: vec4<f32>,
	@location(0) uv: vec2<f32>,
	@location(1) normal: vec3<f32>,
	@location(2) @interpolate(flat) params: vec4<f32>,
	@location(3) world_position: vec3<f32>,
	@location(4) @interpolate(flat) letter: vec4<f32>,
	@location(5) @interpolate(flat) start: vec4<f32>,
	@location(6) @interpolate(flat) step: vec2<f32>,
}

// A SurfaceGui lies on its part's face: drawn a hair nearer (relative depth), it passes the depth test
// the coplanar face set
const GUI_DEPTH_BIAS: f32 = 1e-5;
// The lit colour: what a white Lambert surface facing the GUI's normal takes, times GUI_LIT_SCALE
// (fixtures/world-guis.luau in a Roblox client: frames facing the sun, under flat ambient, the sky and beside
// local lights; Studio's gui-light: a white frame facing a Brightness-1 sun reads 0.98, under Ambient 0.5 0.482
// where a part reads 0.495), no specular
const GUI_LIT_SCALE: f32 = EVEN_LIT_SCALE;
// The GUI's image at this pixel as a Roblox client draws a GUI's content in the world: as geometry rasterised with the
// scene's 4x MSAA (fixtures/world-guis.luau "sampling": a canvas of one-pixel lines seen 1 to 16 times smaller than its
// image shows each pixel at 0, 1, 2, 3 or 4 quarters of the line's colour, in √x, each line whole or missed, where mips
// averaged them to grey; magnified, frames keep an edge a pixel wide). The image's texel under each of the four sample
// positions of 4x MSAA, averaged: the coverage of its whole-pixel rects (a SurfaceGui's image is drawn at least as fine as
// the screen shows it, guis.rs `surface_scale`; a billboard's 1:1, each texel under all four)
fn gui_sample(uv: vec2<f32>) -> vec4<f32> {
	return gui_read(uv, 4u).sum * 0.25;
}

// How many samples of a pixel a GUI's edges are read at: 1, its centre, for an AlwaysOnTop one, which a client draws over the
// finished picture, past the scene's MSAA. Its edges are hard there: a pixel is in or out (0.751 client, scene board world-text
// alwaysontop-behind-pillar: no pixel of the panel's outline mixes with what is behind it).
var<private> edge_samples: u32 = 4u;
// Which of them the GUI's quad covers (a bit each). It ends at its canvas's edge when the GUI clips, and the GPU leaves out the samples
// past it: a shape's own coverage is of those the quad has, or a pixel that edge halves would show a quarter of a panel.
var<private> quad_samples: u32 = 15u;

// The share of the quad's samples that sample `i` is: 0 for one it does not cover
fn sample_share(i: u32) -> f32 {
	let held = quad_samples & ((1u << edge_samples) - 1u);
	return select(0.0, 1.0 / f32(max(countOneBits(held), 1u)), (held & (1u << i)) != 0u);
}

// Where sample `i` of `count` lies in a pixel, in sixteenths from its centre, in the order the GPU numbers the samples of 4x MSAA
// (so that bit i of a sample mask is sample i). At 2x use the diagonal pair, assuming sample zero is at the lower right.
fn sample_place(i: u32, count: u32) -> vec2<f32> {
	let samples = array<vec2<f32>, 4>(vec2<f32>(-2.0, -6.0), vec2<f32>(6.0, -2.0), vec2<f32>(-6.0, 2.0), vec2<f32>(2.0, 6.0));
	let place = select(samples[i], vec2<f32>(select(4.0, -4.0, i == 1u)), count == 2u);
	return select(place, vec2<f32>(0.0), count == 1u);
}

// The darkest a channel of a GUI's colour is drawn: a client's black is not nothing, its light is 1e-4 at Brightness 1. The picture
// shows both as 0, but not where black covers a part of a pixel (0.751 client, scene board gui frame-zindex-sibling, frame-uistroke-2
// and canvasgroup-transparency: a quarter of a white channel over black is 48 of 255 and a half 130, where none of black's light
// left 46 and 129; 0.9 of one is 40 and not 38). An AlwaysOnTop GUI, drawn past the scene's light, has its own colours.
var<private> darkest: f32 = 0.0072;

// The texels under a pixel's samples, added up, and the samples whose texel holds anything (a bit each)
struct GuiRead {
	// (none darker than `darkest`)
	sum: vec4<f32>,
	covered: u32,
}

fn gui_read(uv: vec2<f32>, count: u32) -> GuiRead {
	let size = vec2<f32>(textureDimensions(gui_texture, 0));
	let dx = dpdx(uv);
	let dy = dpdy(uv);
	let last = vec2<i32>(size) - 1;
	var read = GuiRead(vec4<f32>(0.0), 0u);
	for (var i = 0u; i < count; i++) {
		let offset = sample_place(i, count);
		let at = uv + (dx * offset.x + dy * offset.y) / 16.0;
		let texel = textureLoad(gui_texture, clamp(vec2<i32>(floor(at * size)), vec2<i32>(0), last), 0);
		read.sum += vec4<f32>(max(texel.rgb, vec3<f32>(darkest * texel.a)), texel.a);
		read.covered |= select(0u, 1u << i, texel.a > 0.0);
	}
	return read;
}

@vertex
fn vs_gui(input: GuiInput) -> GuiOutput {
	var output: GuiOutput;
	let clip = clip_position(frame.view_proj, input.position);
	output.clip = vec4<f32>(clip.xy, clip.z * (1.0 + GUI_DEPTH_BIAS), clip.w);
	output.uv = input.uv;
	output.normal = input.normal;
	output.params = input.params;
	output.world_position = input.position;
	output.letter = input.letter;
	output.start = input.start;
	output.step = input.step;
	return output;
}

// The local lights on a GUI at `world_position` facing `n` (a billboard's normal faces the camera): a white Lambert
// surface's diffuse there, per pixel as parts take them (with their shadows; their voxels far from the camera and
// under LightingStyle Soft), the view's clusters walked as mesh.wgsl `local_lights` walks them (fixtures/world-guis.luau
// "lights" in a Roblox client: frames beside a PointLight, a SpotLight and a SurfaceLight read the bare part's
// diffuse along the light's whole fade; a billboard with the light in its plane takes none of it, one before it all;
// a light behind a SurfaceGui's face none)
fn gui_local_lights(world_position: vec3<f32>, n: vec3<f32>, pixel: vec2<f32>) -> vec3<f32> {
	let reach = local_light_reach(world_position);
	let far = reach.x;
	let distant = reach.y;
	let read_at = world_position + n * 6.0;
	var field = vec4<f32>(0.0);
	if (distant <= 0.0 && (lights_from_voxels() || far > 0.0)) {
		field = voxel_field_light(read_at);
		if (field.w > 0.0 && (lights_from_voxels() || far >= 1.0)) {
			return field.rgb * VOXEL_LIGHT_SURFACES;
		}
	}
	var sum = vec3<f32>(0.0);
	var voxels = vec3<f32>(0.0);
	let count = frame.counts.x;
	let clustered = frame.light_clusters.w > 0.0;
	let words = select((count + 31u) / 32u, u32(frame.light_clusters.w), clustered);
	let first = select(0u, light_cluster(world_position, pixel) * words, clustered);
	for (var word = 0u; word < words; word++) {
		let left = count - word * 32u;
		var bits = select(select(0xffffffffu, (1u << left) - 1u, left < 32u), light_clusters[first + word], clustered);
		while (bits != 0u) {
			let i = word * 32u + firstTrailingBit(bits);
			bits &= bits - 1u;
			let share = local_light_share(i, world_position, n, far, distant, read_at);
			voxels += share.voxels;
			sum += share.radiance / PI * max(min(dot(n, share.l) + share.wrap, 1.0), 0.0);
		}
	}
	if (field.w > 0.0) {
		voxels = field.rgb;
	}
	return sum * (1.0 - far) + voxels * (VOXEL_LIGHT_SURFACES * select(far, 1.0, lights_from_voxels()));
}

fn gui_light(input: GuiOutput) -> vec3<f32> {
	let n = normalize(input.normal);
	let n_dot_l = dot(n, frame.sun_direction.xyz);
	// the sun through its shadow as parts take it, SurfaceGuis and billboards alike (fixtures/world-guis.luau "light" in
	// a Roblox client: with GlobalShadows frames on slabs facing the sun read as without them, whatever holds them
	// (opaque, invisible, half transparent, without CastShadow, a block, a 0.05 plate), a roof's shadow falls across
	// a frame as across the part beside it, and 700 studs off the light grid's sun shades both alike; Studio's edit
	// viewport lights them from its light grid instead). From behind, the light grid's voxel sun on the GUI's own side:
	// with GlobalShadows a frame on a holder turned 120 / 150 degrees from the sun keeps 0.91 / 0.82 of its back light
	// behind 0.05 studs, 0.90 / 0.78 behind 0.5, 0.85 / 0.69 behind 2 and 0.79 / 0.56 behind 6 (fixtures/world-guis.luau
	// "backlit", 0.748 at level 21), the trend of the sun through the holder's voxels; the shadow maps from behind lit it
	// whole or black in patches
	let facing = n_dot_l >= 0.0;
	let shade = select(light_grid_sun(input.world_position, n), sun_shade(input.world_position, input.world_position, n), facing) * cloud_sun(input.world_position);
	// from behind shadow.wgsl `sun_back_share`, with GlobalShadows or not, wherever the GUI is (Studio's edit viewport: 0.39
	// without them, none with them)
	let sun = frame.sun_color.rgb / PI * select(sun_back_share(n_dot_l), n_dot_l, facing) * shade;
	// OutdoorAmbient and the sky's light as far as the light grid sees the sky, as parts take them (fixtures/world-guis.luau
	// "light": frames under a roof keep 0.61 of OutdoorAmbient and 0.70 / 0.65 / 0.64 of the sky's light where the part
	// beside them keeps 0.61 and 0.68 / 0.64 / 0.63)
	let light_grid_sky_sample = light_grid_sky(input.world_position, n);
	let flat_ambient = flat_ambient_light(light_grid_sky_sample);
	let sky = light_grid_sky_light(n, even_sky_light(frame), light_grid_sky_sample) * frame.environment.x;
	return (sun + flat_ambient + sky + gui_local_lights(input.world_position, n, input.clip.xy)) * GUI_LIT_SCALE;
}

// A UIGradient's keypoints at t: the first's value before it, the last's
// after, between them mixed in squared values
fn gradient_colour(t: f32) -> vec3<f32> {
	let count = u32(gui_window.mode.y);
	var colour = gui_window.colors[0].yzw;
	for (var key = 1u; key < count; key++) {
		let a = gui_window.colors[key - 1u];
		let b = gui_window.colors[key];
		// mixed in squared values (fixtures/screen-guis.luau "vp-shape": a picture under a red to white
		// gradient reads green sqrt(t) of its white in a Roblox client, t in a plain mix)
		if (t > a.x) {
			colour = select(b.yzw, sqrt(mix(a.yzw * a.yzw, b.yzw * b.yzw, (t - a.x) / (b.x - a.x))), t < b.x && b.x > a.x);
		}
	}
	return select(vec3<f32>(1.0), colour, count > 0u);
}

// A UIGradient's t at `place` in the picture's rect, as a client takes it: the nearest of plane.w steps from 0 to 1, when it has any
fn gradient_t(place: vec2<f32>) -> f32 {
	let t = dot(gui_window.plane.xy, place) + gui_window.plane.z;
	let steps = gui_window.plane.w;
	return select(t, floor(t * steps + 0.5) / max(steps, 1.0), steps > 0.0);
}

fn gradient_opacity(t: f32) -> f32 {
	let count = u32(gui_window.mode.z);
	var value = gui_window.transparency[0].y;
	for (var key = 1u; key < count; key++) {
		let a = gui_window.transparency[key - 1u];
		let b = gui_window.transparency[key];
		if (t > a.x) {
			value = select(b.y, mix(a.y, b.y, (t - a.x) / (b.x - a.x)), t < b.x && b.x > a.x);
		}
	}
	return 1.0 - select(0.0, value, count > 0u);
}

// The share of this pixel inside the frame's rounded corners: a UICorner clips the frame's world as it
// clips its background (anti-aliased over about a pixel); 1 everywhere with square corners.
fn corner_coverage(uv: vec2<f32>) -> f32 {
	let radius = max(gui_window.corner.xy, vec2<f32>(1e-6));
	let centre = (gui_window.rect.xy + gui_window.rect.zw) * 0.5;
	let half = (gui_window.rect.zw - gui_window.rect.xy) * 0.5;
	let distance = length(max(abs(uv - centre) - (half - radius), vec2<f32>(0.0)) / radius);
	let rounded = clamp((1.0 - distance) / max(fwidth(distance), 1e-6) + 0.5, 0.0, 1.0);
	return select(1.0, rounded, gui_window.corner.x > 0.0 && gui_window.corner.y > 0.0);
}

fn inside_window(uv: vec2<f32>) -> bool {
	return all(uv >= gui_window.rect.xy) && all(uv <= gui_window.rect.zw);
}

// An ImageLabel's image from its own texture (scene::guis::Pictured) under `texel`, what the GUI draws over it, at `place` in
// the image's rect: a client reads it once, at the pixel's centre, with its mips (the level by the longer of the two steps
// from pixel to pixel), its colour not weighted by its alpha, over those of the four samples the rect covers.
fn gui_image(texel: vec4<f32>, place: vec2<f32>, rounded: f32) -> vec4<f32> {
	let dx = dpdx(place);
	let dy = dpdy(place);
	var covered = 0.0;
	for (var i = 0u; i < edge_samples; i++) {
		let offset = sample_place(i, edge_samples);
		let at = place + (dx * offset.x + dy * offset.y) / 16.0;
		covered += select(0.0, sample_share(i), gui_window.mode.w > 0.5 || (all(at >= vec2<f32>(0.0)) && all(at < vec2<f32>(1.0))));
	}
	let span = gui_window.image.zw - gui_window.image.xy;
	let read = textureSampleGrad(window_texture, window_sampler, gui_window.image.xy + place * span, dx * span, dy * span);
	let t = gradient_t(place);
	let coverage = read.a * gui_window.tint.a * gradient_opacity(t) * rounded * covered;
	let picture = read.rgb * gui_window.tint.rgb * gradient_colour(t) * coverage;
	return vec4<f32>(texel.rgb * coverage + picture * (1.0 - texel.a), coverage);
}

// How much of this pixel a framed world covers at `place` in its rect: all the quad covers where the quad is that rect (mode.w), else the
// share of the samples in it, and in the strip a device pixel wide round a turned one, whose opacity falls to nothing across it as a
// turned background's does ([`gui_shape`]; on the screen Studio's edit view, studio-public-api viewport-background/turned-edges.luau).
// `opacity`: the picture's own, which the strip doesn't rise past.
fn framed_share(place: vec2<f32>, opacity: f32) -> f32 {
	if (gui_window.mode.w > 0.5) {
		return 1.0;
	}
	let dx = dpdx(place);
	let dy = dpdy(place);
	let past = (abs(place - 0.5) - 0.5) / max(gui_window.reach.zw - 1.0, vec2<f32>(1e-9));
	let strip = clamp(1.0 - max(past.x, past.y), 0.0, 1.0 / max(opacity, 1e-6));
	var covered = 0.0;
	for (var i = 0u; i < edge_samples; i++) {
		let offset = sample_place(i, edge_samples);
		let at = place + (dx * offset.x + dy * offset.y) / 16.0;
		if (all(at >= vec2<f32>(0.0)) && all(at <= vec2<f32>(1.0))) {
			covered += sample_share(i);
		} else if (all(at >= gui_window.reach.xy) && all(at <= gui_window.reach.zw)) {
			covered += sample_share(i) * strip;
		}
	}
	return covered;
}

// The share of this pixel that lies in what the objects holding a world, an image or a shape leave for it (scene::guis::Viewport::clip)
fn clip_share(uv: vec2<f32>) -> f32 {
	let pixel = max(fwidth(uv), vec2<f32>(1e-9));
	let past_start = clamp((uv - gui_window.clip.xy) / pixel + 0.5, vec2<f32>(0.0), vec2<f32>(1.0));
	let before_end = clamp((gui_window.clip.zw - uv) / pixel + 0.5, vec2<f32>(0.0), vec2<f32>(1.0));
	return past_start.x * past_start.y * before_end.x * before_end.y;
}

// The signed distance from `p` to a box of half size `half` with corners of `radius`, centred on the origin: below 0 inside
fn box_distance(p: vec2<f32>, half: vec2<f32>, radius: f32) -> f32 {
	let q = abs(p) - half + radius;
	return length(max(q, vec2<f32>(0.0))) + min(max(q.x, q.y), 0.0) - radius;
}

// A client's soft edge at `distance` from an outline: a smoothstep over how much the distance changes across the pixel, taken
// once for each 2 x 2 block (r-interface's edges.rs `corner_edge`, measured on ScreenGuis)
fn soft_edge(distance: f32) -> f32 {
	let t = clamp(0.5 - distance / max(fwidthCoarse(distance), 1e-9), 0.0, 1.0);
	return t * t * (3.0 - 2.0 * t);
}

// A background drawn as the shape it is (scene::guis::Shaped) under `texel`, what the GUI draws over it. A client draws a GUI in the
// world as it draws one on the screen: its geometry covers the scene's samples, and what is shaded is read once, at the pixel's
// centre. A round corner is an opacity over the whole rect; a turned rect without one has a strip a device pixel wide round it,
// whose opacity falls from the rect's to nothing across it (and goes on rising inside, where a centre lies in the rect and a sample
// in the strip); a stroke is the box round the rect without the rect, its outer corners round and soft
// (0.751 client, scene board gui frame-corner-*, frame-rotation-*, frame-uistroke-* and fuzz-17 to -27).
fn gui_shape(texel: vec4<f32>, uv: vec2<f32>) -> vec4<f32> {
	let stretch = vec2<f32>(max(gui_window.corner.w, 1e-6), 1.0);
	let half = (gui_window.rect.zw - gui_window.rect.xy) * 0.5 * stretch;
	let from_centre = (uv - (gui_window.rect.xy + gui_window.rect.zw) * 0.5) * stretch;
	let c = cos(gui_window.corner.z);
	let s = sin(gui_window.corner.z);
	let p = vec2<f32>(c * from_centre.x + s * from_centre.y, c * from_centre.y - s * from_centre.x);
	let dx = dpdx(p);
	let dy = dpdy(p);
	let radius = gui_window.corner.y;
	let rounded = select(1.0, soft_edge(box_distance(p, half, radius)), radius > 0.0);
	let rim = gui_window.image.x;
	let reach = gui_window.image.y;
	let ring = soft_edge(box_distance(p, half + reach, gui_window.image.z));
	let outer = half + reach + gui_window.image.w;
	let past = abs(p) - half;
	let t = gradient_t(p / max(half * 2.0, vec2<f32>(1e-9)) + 0.5);
	let tint = vec4<f32>(gui_window.tint.rgb * gradient_colour(t), gui_window.tint.a * gradient_opacity(t));
	let strip = clamp(tint.a * (1.0 - max(past.x, past.y) / max(rim, 1e-9)), 0.0, 1.0);
	let turned = gui_window.corner.z != 0.0 && radius <= 0.0;
	var filled = 0.0;
	var stroked = 0.0;
	for (var i = 0u; i < edge_samples; i++) {
		let offset = sample_place(i, edge_samples);
		let at = p + (dx * offset.x + dy * offset.y) / 16.0;
		let share = sample_share(i);
		if (gui_window.mode.w > 0.5 || (all(at >= -half) && all(at < half))) {
			filled += share * tint.a * rounded;
		} else if (turned) {
			filled += select(0.0, share * strip, all(at >= -half - rim) && all(at < half + rim));
		} else if (reach > 0.0) {
			stroked += select(0.0, share * gui_window.colors[0].x * ring, all(at >= -outer) && all(at < outer));
		}
	}
	let coverage = filled + stroked;
	let shape = max(tint.rgb, vec3<f32>(darkest)) * filled + max(gui_window.colors[0].yzw, vec3<f32>(darkest)) * stroked;
	return vec4<f32>(texel.rgb * coverage + shape * (1.0 - texel.a), coverage);
}

// What the GUI draw shows at this pixel (premultiplied display colour, c · a), its image `texel` with
// the world of its ViewportFrame, if it shows one.
fn gui_texel(input: GuiOutput, texel_in: vec4<f32>) -> vec4<f32> {
	var texel = texel_in;
	if (gui_window.mode.x > 2.5) {
		return gui_shape(texel, input.uv) * clip_share(input.uv);
	}
	if (gui_window.mode.x > 0.5) {
		// a turned frame turns its picture about its centre with its background (r-interface turns that): read
		// the picture where this pixel was before the turn, in the canvas's pixels
		var at = input.uv;
		var turned_corners = 1.0;
		if (gui_window.corner.z != 0.0) {
			let centre = (gui_window.rect.xy + gui_window.rect.zw) * 0.5;
			let stretch = vec2<f32>(max(gui_window.corner.w, 1e-6), 1.0);
			let d = (input.uv - centre) * stretch;
			let c = cos(gui_window.corner.z);
			let s = sin(gui_window.corner.z);
			let p = vec2<f32>(c * d.x + s * d.y, -s * d.x + c * d.y);
			at = centre + p / stretch;
			turned_corners = soft_edge(box_distance(p, (gui_window.rect.zw - gui_window.rect.xy) * 0.5 * stretch, gui_window.corner.y));
		}
		let rounded = corner_coverage(at);
		// A framed ViewportFrame's picture, laid in under what the GUI draws over the frame: this draw
		// goes over the GUI's image so far, R, and `texel` is what draws over the frame, O, so it blends
		// coverage · O + (1 - O.a) · picture at alpha coverage, which leaves (1 - coverage) · R + coverage
		// · O + (1 - O.a) · picture: the picture between what is under the frame and what is over it. The
		// picture fills the frame's rect, clipped to it, tinted by ImageColor3, ImageTransparency and its
		// UIGradient as an image (r-interface's ImageLabel)
		let size = max(gui_window.rect.zw - gui_window.rect.xy, vec2<f32>(1e-6));
		let place = (at - gui_window.rect.xy) / size;
		if (gui_window.mode.x > 1.5) {
			return gui_image(texel, place, rounded) * clip_share(input.uv);
		}
		let world = textureSampleLevel(window_texture, window_sampler, clamp(place, vec2<f32>(0.0), vec2<f32>(1.0)), 0.0);
		let t = gradient_t(place);
		// (a turned one's corners as smooth as its background's were)
		let corners = select(rounded, turned_corners, gui_window.corner.z != 0.0 && gui_window.corner.y > 0.0);
		let opacity = gui_window.tint.a * gradient_opacity(t) * corners;
		let shown = opacity * framed_share(place, world.a * opacity) * clip_share(input.uv);
		let coverage = world.a * shown;
		// (over a background that is drawn already, w of `ground`, the picture is what it would be with that background in it, less what
		// of the background shows through the world)
		let ground = gui_window.image;
		let through = (1.0 - world.a) * ground.w;
		let shaded = world.rgb * (world.a + through) - ground.rgb * through;
		let picture = max(shaded, vec3<f32>(0.0)) * gui_window.tint.rgb * gradient_colour(t) * shown;
		// What a CanvasGroup holds is one layer, faded once: at the group's opacity e, `texel` holds e · O and covers e · O.a, and what is
		// under it shows where O leaves the picture free. This draw then blends over what the GUI's image shows of O already, so the
		// coverage c that leaves 1 - e · (O.a + (1 - O.a) · picture's) of what is under all is the picture's · (1 - O.a) / (1 - e · O.a):
		// nothing where O is opaque, though the group shows half of it.
		let group = max(gui_window.group.x, 1e-6);
		let over = min(texel.a / group, 1.0);
		let covers = select(coverage * (1.0 - over) / max(1.0 - group * over, 1e-6), coverage, group >= 1.0);
		return vec4<f32>(texel.rgb * covers + picture * (1.0 - over), covers);
	}
	let rounded = corner_coverage(input.uv);
	// a window's world over the GUI's own image (the frame's background) inside the frame's rect: the
	// world as seen through the face, read at this pixel of the view (a window player's camera
	// follows the player's so that its frame shows exactly that). An opaque surface replaces the
	// frame's background with its colour at its vertex alpha (mesh.wgsl fs_opaque): at alpha 0 a hole
	// through it, decals drawn over it (Studio captures of an effect's rift, crater and
	// portal: their masks' footprints show the ground under the window's orange)
	let at = input.clip.xy * frame.viewport.zw;
	let world = textureSampleLevel(window_texture, window_sampler, at, 0.0);
	let opaque = textureSampleLevel(window_share, window_sampler, at, 0.0).r;
	let inside = inside_window(input.uv);
	let opacity = select(0.0, gui_window.tint.a * rounded, inside);
	let coverage = world.a * opacity;
	let hole = opaque * (1.0 - world.a) * opacity;
	return vec4<f32>(world.rgb * gui_window.tint.rgb * coverage + texel.rgb * (1.0 - coverage - hole), coverage + texel.a * (1.0 - coverage - hole));
}

@fragment
fn fs_gui(input: GuiOutput) -> @location(0) vec4<f32> {
	let read = gui_sample(input.uv);
	return gui_in_scene(input, gui_texel(input, gui_letters(input, read, read.a == 1.0)));
}

struct GuiCovered {
	@location(0) color: vec4<f32>,
	@builtin(sample_mask) covered: u32,
}

// In a scene drawn with MSAA: over the samples its content covers, as the client's geometry is, and none of the others. Where a
// board's edge crosses a pixel, its GUI covers the samples the board does; blended over all four at half its opacity, the panel of
// an unclipped SurfaceGui (whose image has a clear margin round its canvas) darkened the sky beside the board too (56 of 255 where
// a client reads 99: the scene board's text panels, sim/refs-gui 6257e6165c0483d0d3f2ec1a, the edge at 108.49 pixels). Over one
// background the two are the same.
fn gui_covered(input: GuiOutput, count: u32, quad: u32) -> GuiCovered {
	edge_samples = count;
	quad_samples = quad;
	let read = gui_read(input.uv, count);
	// Only the window's rect can show its world through clear texels. Framed pictures
	// test their own rotated coordinates in gui_texel.
	let world = gui_window.mode.x > 2.5 || (gui_window.tint.a > 0.0 && (gui_window.mode.x > 0.5 || inside_window(input.uv)));
	let covered = select(read.covered, select(15u, 3u, count == 2u), world || read.covered == 0u);
	let texel = gui_letters(input, read.sum / f32(countOneBits(covered)), read.sum.a == f32(count));
	let color = gui_in_scene(input, gui_texel(input, texel));
	return GuiCovered(color, select(covered, select(15u, 3u, count == 2u), input.params.w > 1.5));
}

// How much of a letter shows where its distance field is `value` (half on its outline) and changes so much from pixel to pixel
fn field_share(value: f32, change: f32) -> f32 {
	let t = clamp((value - 0.5) / (1.3 * change) + 0.5, 0.0, 1.0);
	return t * t * (3.0 - 2.0 * t);
}

// Where in its sheet a letter is read at this pixel's centre. A billboard's letters are counted from the pixel they start at, not taken
// from the corners of a quad in the world, whose rounding moves an edge where the letter's distance field is almost flat
// (render::guis Placed). A quarter of a texel apart the two aren't the same place (a picture drawn elsewhere than its view says), and
// the quad's counts.
fn letter_place(input: GuiOutput) -> vec2<f32> {
	let sheet = vec2<f32>(textureDimensions(gui_texture, 0));
	let offset = (input.clip.xy - input.start.xy) * input.step;
	let apart = abs(input.start.zw + offset - input.uv) * sheet;
	// Take the filter's 1/256 texel steps within the letter first. On a sheet of uneven height the sampler can read
	// the step below even at 55.5 * 75 / 118 texels, just above the half step (ui-world/billboard-text-sizes).
	let local = floor(offset * sheet * 256.0 + 0.5) / 256.0;
	let place = (round(input.start.zw * sheet) + local) / sheet;
	return select(input.uv, place, input.step.x > 0.0 && max(apart.x, apart.y) < 0.25);
}

// A client filters a letter's texture once, at the pixel's centre, where a frame is geometry. `texel` is the image read
// as geometry, `whole` when it is opaque under every sample. On an opaque panel (params.w 1) the samples stay at the
// panel's edge, including where the filter reaches its clear margin; letters on nothing (2) have no such edge.
// Their TextStroke is four more copies of them, a texel off along both axes and in its own colour, each filtered on its own and laid
// over the ones before, the letters on top (0.751 client, scene board world-text textstroke-red-on-dark: 2.4 of 255 rms off in red,
// where the copies laid over each other before the filter were 4.0 off). Each of them is as dark as `darkest` at most, as a frame is:
// a letter's soft edge over a black stroke mixes with the light that black has.
// A billboard's letters of 34 device pixels and more hold the distance from their outline (params.w from 3): read once at the
// pixel's centre too, a smoothstep over 1.3 of what it changes across the view's block of 2 x 2 pixels. A UIStroke's outline lies
// params.w - 3 further out, and the letter's own share is left out of it (r-interface's `field_letter`, measured on billboards of
// whole pixels; the view's own pixels and blocks: scene board world-text billboard-px-at-40).
fn gui_letters(input: GuiOutput, texel: vec4<f32>, whole: bool) -> vec4<f32> {
	let centre = textureSampleLevel(gui_texture, gui_sampler, letter_place(input), 0.0);
	let change = max(fwidthCoarse(centre.a), 1e-6);
	if (input.params.w > 2.5) {
		let further = input.params.w - 3.0;
		let own = field_share(centre.a, change);
		let share = select(own, field_share(centre.a + further, change) - own, further > 0.0) * input.letter.a;
		return vec4<f32>(input.letter.rgb * share, share);
	}
	if (gui_window.text_stroke.w > 0.0) {
		let step = 1.0 / vec2<f32>(textureDimensions(gui_texture, 0));
		let copies = array<vec2<f32>, 4>(vec2<f32>(-1.0, -1.0), vec2<f32>(1.0, -1.0), vec2<f32>(-1.0, 1.0), vec2<f32>(1.0, 1.0));
		var clear = 1.0 - centre.a;
		for (var i = 0u; i < 4u; i++) {
			clear *= 1.0 - gui_window.text_stroke.w * textureSampleLevel(gui_texture, gui_sampler, input.uv + copies[i] * step, 0.0).a;
		}
		let stroke = 1.0 - centre.a - clear;
		let letter = max(centre.rgb, vec3<f32>(darkest * centre.a));
		return vec4<f32>(letter + max(gui_window.text_stroke.rgb, vec3<f32>(darkest)) * stroke, centre.a + stroke);
	}
	return select(texel, centre, input.params.w > 1.5 || (input.params.w > 0.5 && whole && centre.a == 1.0));
}

@fragment
fn fs_gui_covered(input: GuiOutput, @builtin(sample_mask) quad: u32) -> GuiCovered {
	return gui_covered(input, 4u, quad);
}

@fragment
fn fs_gui_covered_two(input: GuiOutput, @builtin(sample_mask) quad: u32) -> GuiCovered {
	return gui_covered(input, 2u, quad);
}

// A GUI's `texel` (premultiplied display colour, c · a) as it is lit, fogged and blended in the scene
fn gui_in_scene(input: GuiOutput, texel: vec4<f32>) -> vec4<f32> {
	if (texel.a <= 0.0) {
		discard;
	}
	let c = max(texel.rgb / texel.a, vec3<f32>(darkest));
	// LightInfluence mixes the unlit and the lit colour by its square root, like a beam's (gui-light:
	// the unlit share at LightInfluence 0.25 / 0.5 / 0.75 is 0.50 / 0.29 / 0.13 with no light)
	let weight = sqrt(saturate(input.params.x));
	// (an unlit colour c shows at WHITE_RADIANCE · Brightness · c², like a sky texel: gui-surface-basics, white 223 of 255 at
	// Brightness 1; gui-brightness, linear over 0.5-8 at -3 and -2 EV)
	let unlit = WHITE_RADIANCE * input.params.y * (1.0 - weight);
	var radiance = c * c * (vec3<f32>(unlit) + gui_light(input) * weight);
	if (frame.atmosphere.w > 0.0) {
		radiance = atmosphere_fog(frame, faded_map, linear_sampler, input.world_position, radiance, 0.0);
	} else if (frame.fog.z > 0.5) {
		radiance = linear_fog(frame, input.world_position, radiance, 0.0);
	}
	// at most EXPOSED_CAP once exposed, as every surface before it blends (gui-bloom-layers: a white
	// Brightness-15 frame under a black one at BackgroundTransparency 0.5 shows 224 of 255 and no halo,
	// (0.5 √7.75)², where r-object drew 255 and a halo of 129; gui-brightness-alpha ev0: a frame at 0.3 shows
	// (0.7 √7.75)² = 3.80, just under the bloom's threshold, and glows not at all)
	radiance = min(radiance, vec3<f32>(EXPOSED_CAP / frame.environment.z));
	let light = sqrt(max(radiance, vec3<f32>(0.0)));
	// a flat colour that nothing shows through is one whole step of the client's scene target, without the noise its parts have
	// (recorded_gui_greys_tests.rs); mixed with what is behind it, the mix is, which isn't known here
	if (texel.a >= 1.0) {
		return vec4<f32>(target_steps(frame, light), 1.0);
	}
	return vec4<f32>(light * texel.a, texel.a);
}

// AlwaysOnTop: over the finished image, the GUI's own colours (gui-surface-basics: alwaysontop, white
// 255 behind a wall), at 1 - params.z of its opacity (a name over a head fading out near its distance)
@fragment
fn fs_gui_overlay(input: GuiOutput) -> @location(0) vec4<f32> {
	edge_samples = 1u;
	darkest = 0.0;
	let read = gui_read(input.uv, edge_samples).sum;
	let texel = gui_letters(input, read, read.a == 1.0);
	let opacity = 1.0 - saturate(input.params.z);
	// a framed ViewportFrame's picture laid in (gui_texel); no window draws here
	if (gui_window.mode.x > 0.5) {
		return gui_texel(input, texel) * opacity;
	}
	return texel * opacity;
}

// One draw of a name over a head (guis.rs `name_quads`): its letters' coverage, read at the pixel's centre, in the draw's own
// colour at its own opacity, blended over the picture as it is, not multiplied into the colour first (0.751, scene board name-tags laid-down and
// head-ball: 0.86 and 0.84 of the pixels under the names are the client's to the byte, 0.67 and 0.66 with the colour multiplied and rounded).
// A client's opacity counts in whole 255ths, 0.53 of one and more up: the card's own step on the way into an 8-bit picture, so it is left to
// it. Rounded here, a half and more up, up to 28 pixels of a tile are a step off (fade-100-at-96 and -98, fade-50-at-46), without it 16.
@fragment
fn fs_gui_name(input: GuiOutput) -> @location(0) vec4<f32> {
	let coverage = textureSampleLevel(gui_texture, gui_sampler, input.uv, 0.0).a;
	return vec4<f32>(input.letter.rgb, coverage * input.letter.a);
}
