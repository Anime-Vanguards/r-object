// Shared declarations: the per-view frame uniform, per-draw instance data, lights, colour helpers.

struct Frame {
	view_proj: mat4x4<f32>,
	inv_view_proj: mat4x4<f32>,
	shadow_view_proj: mat4x4<f32>,
	// xyz camera position, w unused
	camera_position: vec4<f32>,
	// xyz direction towards the sun, w = 1 when sun shadows are on
	sun_direction: vec4<f32>,
	// linear rgb sun radiance
	sun_color: vec4<f32>,
	// linear rgb Lighting.Ambient; w the light every surface shows at least (a ViewportFrame's world alone)
	ambient: vec4<f32>,
	// linear rgb Lighting.OutdoorAmbient
	outdoor_ambient: vec4<f32>,
	// sky light (irradiance / π, scaled as Studio lights) facing +X, -X, +Y, -Y, +Z, -Z (rgb in xyz)
	sky_cube: array<vec4<f32>, 6>,
	// x EnvironmentDiffuseScale, y EnvironmentSpecularScale, z exposure multiplier, w specular cube max mip
	environment: vec4<f32>,
	// the sun's shadow (shadow.wgsl): x and z where the shadow maps start fading into the light grid's voxel
	// sun and where they end, from the camera (mesh.wgsl sun_shade; both 0 at a graphics quality without the
	// maps), y the moments' warp exponent, w the darkening of what the bound lets through
	shadow: vec4<f32>,
	// xyz fog colour (linear), w how far apart the ends of the surface noise lie in √light, before the exposure (mesh.wgsl `grain`; 0 without)
	fog_color: vec4<f32>,
	// x fog start, y fog end, z fog enabled, w how far behind where the camera stands its eye is (an orthographic one; `camera_distance`)
	fog: vec4<f32>,
	// x light count, y the same with the lights out of the view that only its particles read (voxel_read.wgsl), z unused, w 1 under LightingStyle Soft (mesh.wgsl
	// `local_lights`: every surface takes the lights' voxels)
	counts: vec4<u32>,
	// viewport size in pixels, 1 / size
	viewport: vec4<f32>,
	// the light grid (notes/render.md "Light grid"): xyz its minimum corner, w 1 when there is one, 2
	// when it carries the sun's light too (render::lightgrid::grid_sun: the sun past the shadow maps)
	light_grid: vec4<f32>,
	// xyz 1 / its size in studs, w OutdoorAmbient's factor where the sky is open
	light_grid_scale: vec4<f32>,
	// the sun's shadow cascades (shadow.wgsl): where a point reads each one's map (render::SunCascade::lookup), its sphere (xyz
	// centre, w radius, 0 unused) and its square in the moment atlas (x column, y side, in texels), z how
	// far towards the sun from the sphere's centre the depth its moments hold is 0 and w how much further
	// away from the sun it is 1 (render::SUN_DEPTH_AHEAD, SunCascade::span)
	shadow_cascades: array<mat4x4<f32>, 4>,
	shadow_spheres: array<vec4<f32>, 4>,
	shadow_regions: array<vec4<f32>, 4>,
	// the texels of each cascade's square the atlas holds (render::SunPlace): xy the first and zw the last,
	// in the square's own columns and rows. Every texel past them is as the nearest of them (no caster
	// reaches there). shadow_regions' x is then the atlas column of the first less its own column, and
	// the atlas holds the square's row y at y less the first's
	shadow_rects: array<vec4<f32>, 4>,
	// xyz the way to the sun each cascade's map is drawn along (render::sun_from), which a point's depth in it goes by too
	shadow_axes: array<vec4<f32>, 4>,
	// the Atmosphere's fog: x extinction per stud, y the sky chain level the nearest surfaces fade
	// into, z the sharpest level Offset allows, w the level's power of the transmission (0 without an
	// Atmosphere, which replaces the fog)
	atmosphere: vec4<f32>,
	// the sky specular and the metalness fading with the view depth (mesh.wgsl `specular_fade`): x and y
	// 1 / the depths where each is gone, z the sky specular's level and w the metalness's scale at
	// depth 0
	specular_fade: vec4<f32>,
	// the sky specular's colour (mesh.wgsl `shade_surface`, render::materials SKY_SPECULAR_COLOUR): rgb, and w 1 at the hours
	// whose sky a surface mirrors dimmer than it is drawn (render::environment::CubeImage::mirrored)
	sky_specular_colour: vec4<f32>,
	// what the haze surfaces fade into adds to the sky chain's (`atmosphere_fog`): per cube face +X,
	// -X, +Y, -Y, +Z, -Z (rgb), and w of haze_shape 1 when there is any (the chain's alpha then holds
	// the haze's share, blurred level by level as its colour)
	haze_light: array<vec4<f32>, 6>,
	haze_shape: vec4<f32>,
	// the lights' voxels baked for the view (render::voxel_field, voxel_read.wgsl): xyz its first
	// voxel's index, w 1 when there is one; xyz its voxels along each axis
	voxel_field: vec4<f32>,
	voxel_field_size: vec4<f32>,
	// Terrain Clouds' dimming of the sun (render::clouds::sun_cover): x the share they take off, yz the
	// camera's X and Z; w the scene's time in seconds (mesh.wgsl `forcefield_band`)
	cloud_sun: vec4<f32>,
	// the view's lights by cluster (render::light_clusters, mesh.wgsl `light_cluster`): x the tile side
	// in pixels, y tiles across, z tiles down, w u32s a cluster (0: no clusters, every light everywhere);
	// xyz the camera's forward axis (with or without clusters), w the depth slices per unit of ln(depth)
	light_clusters: vec4<f32>,
	light_cluster_view: vec4<f32>,
	// where surfaces start taking the local lights' voxels and take them alone at the view's graphics quality
	// (render::local_light_far); both 0: LOCAL_LIGHT_FAR_START and _END
	local_light_far: vec2<f32>,
	// Render pixels per line handle pixel, before the aspect correction.
	line_scale: f32,
	scene_samples: u32,
	// the view's graphics quality shading (render::quality_shading, mesh.wgsl `shading_tier`): x and y where the
	// high-quality shading starts fading and where it has gone, from the camera (studs); z how far a part's box may
	// be from the focus and still be lit per pixel (past it the lowest shading; 0 nowhere); w which terms the lower
	// shadings leave out (render::SHADING_TERMS bits)
	quality_shading: vec4<f32>,
	// xyz the view's focus (render::view_focus), w how far a part's cluster may be from it with faces turned from the sun
	// unlit (crate::quality::Quality::back_light_radius; 0: no part; mesh.wgsl `near_sun`)
	quality_focus: vec4<f32>,
	// xyz sun_color without ColorShift_Top's tint: the light a joint's back takes (mesh.wgsl SHADING_JOINT); w how far the water's
	// ripples are from the first of their two maps to the second (mesh.wgsl `water_ripple`)
	sun_untinted: vec4<f32>,
	// where the view reads the light grid (render::light_box, shadow.wgsl `light_grid_kept`): its lowest and highest corner; the
	// lowest's w 1 when the sun's light is read only within it too
	light_box_low: vec4<f32>,
	light_box_high: vec4<f32>,
	// the light ColorShift_Bottom adds to surfaces that face away from the sun or moon
	color_shift_bottom: vec4<f32>,
	// x the camera's near plane over its far one, 0 without one (near_over_distance); yzw the display colour of a ViewportFrame's background that is
	// drawn under the frame's picture already (render::Background::Frame `under`; 0 for any other view)
	planes: vec4<f32>,
	// x world-Y ceiling above all mirrorable opaque draws (with 2-pixel margin), w 1 when active and camera lies above it (mesh.wgsl `fs_water`)
	water_mirror: vec4<f32>,
}



struct Instance {
	model: mat4x4<f32>,
	// inverse-transpose of the model's 3x3, in the upper-left; the fourth column how far the model stretches a mesh whose normals are
	// put in eight bits once more after it, 0 for the others (vertex_normal)
	normal_matrix: mat4x4<f32>,
	// linear base colour, a = opacity (1 - Transparency)
	color: vec4<f32>,
	// x roughness, y metalness, z reflectance, w emissive multiplier
	params: vec4<f32>,
	// xyz the drawn shape's size in studs (material texture coordinates), w studs per material tile
	size: vec4<f32>,
	// x shading model, y texture flags, z decal face (decals) or surface types (parts: 4 bits per
	// NormalId face, 0 none or 1 + the surface atlas group), w material texture mapping (UV_*)
	flags: vec4<u32>,
	// decal / texture tiling: x studs per tile u, y studs per tile v, z offset u, w offset v; on parts xy
	// the material texture's offset (tiles), zw the Organic pattern's noise offset (noise uv)
	// (with TEX_TERRAIN_SHIFT how its pictures lie: mesh.wgsl place_corner)
	tiling: vec4<f32>,
	// world → the part's box, normalised to -0.5..0.5 on every axis (decal projection)
	part_inverse: mat4x4<f32>,
	// x dielectric F0, y the layer of a part's detail normal map (render::detail), z 1 where the material normal map's two
	// levels mix linearly,
	// w the material normal map's strength (parts; 1 as stored)
	specular: vec4<f32>,
	// xyz emission of the material's emissive map at full mask (linear tint · strength), w the Organic
	// pattern's noise frequency (noise uv per tile)
	material: vec4<f32>,
	// material textures: x the colour map's far tiling (far tiles per tile, 0: none; negative: the normal map's), y 1 / the view
	// depth where it has taken over, z the opacity its shadow is cut by (parts: 1 -
	// Transparency, a shadow-only part's 1; mesh.wgsl fs_shadow_cutout), w the power of the view depth (up to
	// tint.w) the material normal map's strength (specular.w, at tint.w and past it) follows nearer (0: constant)
	// Unlit pieces: x line thickness, y positive for a sphere outline, negative for a line handle.
	texture: vec4<f32>,
	// rgb the colour map's tint where it overlays the part colour (SurfaceAppearance.Color in
	// AlphaMode Overlay, linear), or how TEX_TERRAIN_SHIFT moves its colours, else 1; a the view depth where the material normal map's falloff ends
	tint: vec4<f32>,
	// z a pre-2022 material's detail normal map's studs a tile (0: none) and w its strength (render::materials::DetailNormal); x the
	// roughness its highlight lit by vertex has (render::materials::vertex_roughness), y 1 where the roughness map's
	// number lies in its green (BC1, as a client keeps a material's: r_object_image::rough_level)
	lobe: vec4<f32>,
	// the box round the part's cluster, xyz low and high corners (render::cluster_boxes; mesh.wgsl `near_sun`)
	cluster_low: vec4<f32>,
	cluster_high: vec4<f32>,
}

struct Light {
	// xyz position (a surface light's face centre), w kind (0 point, 1 spot, 2 surface)
	position: vec4<f32>,
	// xyz direction the light faces, w cos(half angle)
	direction: vec4<f32>,
	// radiance (π · 1.98 · Brightness · Color^2.2), w range
	color: vec4<f32>,
	// surface lights: xyz the face's first in-plane axis, w its half extent
	right: vec4<f32>,
	// surface lights: xyz the face's second in-plane axis, w its half extent
	up: vec4<f32>,
	// x the first of the light's six shadow map layers, -1 without Shadows, y 1 with Shadows, z how
	// far behind a SurfaceLight's face its shadow is cast from, w its faces' texels a side
	shadow: vec4<f32>,
	// what its voxels give (`voxel_light`): rgb 1.98 · Brightness · Color² (Color as
	// `voxel_channel` has it), w how far they reach
	voxel_color: vec4<f32>,
	// x 1 when far surfaces take its voxels, 0 for a light placed with a playback; y what its shadow's depth
	// goes over (the longest Range of the shadowed lights at its position, a SurfaceLight's from its shadow's point);
	// z tan(half-angle) of a light whose shadow map is one aimed face; w its first layer in light_point_moments
	extra: vec4<f32>,
	// rgb 1 for each channel of its Color that a client cannot light with (below 0, or too large to decode): that channel
	// reads 0 wherever the light reaches (render::light_data, `local_light_share`)
	blackout: vec4<f32>,
}

// Studio keeps the lights' voxels within this many studs of the camera: particles reading them
// further away get none (light-particle-reach: a lattice read 474 studs away straight ahead is lit,
// 514 dark; 400 to the side and 296 ahead, lit to 491.6 and dark from 494.0)
const VOXEL_LIGHT_REACH: f32 = 493.0;

// Surfaces from these distances to the camera take their local light from the lights' voxels
// instead of per pixel, all of it from the second (mesh.wgsl `local_lights`, light-far; mirrored by
// render::LOCAL_LIGHT_FAR_END), at graphics quality 19-21; a lower level's own (frame.local_light_far)
const LOCAL_LIGHT_FAR_START: f32 = 580.0;
const LOCAL_LIGHT_FAR_END: f32 = 600.0;

// Roblox's voxels of local light (notes/render.md "Local lights"), which light particles, beams,
// trails, surfaces far from the camera and, under LightingStyle Soft, every surface: each light is
// written into 4-stud voxels (centres at 4i + 2) by a fade of its own, (1 - smoothstep(0.71 R, R, d)) /
// (1 + ((d - 0.71 R) / 4.646)²), d from the voxel's centre to the light (a SurfaceLight's face's nearest
// point), times its cone t, not t² (a voxel centred on a SpotLight takes none); every voxel is averaged
// with its 26 neighbours, rounded to a whole step (VOXEL_STEPS) and read trilinearly, per axis four
// voxels weighted (1 - t, 1, 1, t) / 3.
// Measured on white and grey floors under single PointLights of ten Ranges from 6 to 60 (studio-automation
// 3d-light/lane-voxel-fade, -fade-far, -colors, -scales-01): each of 2,072 different voxels holds exactly
// the step this gives. A constant alone may be 0.7099 to 0.7100, 0.9999 to 1.0000, 4.645 to 4.659 or 41.687 to
// 41.693 steps if the others follow it (41.69 with 4.65 misses 13 voxels). (With 0.713, 1.007 and 4.35, fitted on
// light-far's walls and light-particle-voxels' particles without the rounding, a third of them were off by half a step
// to one and a half. The rms of 0.0043 left there is near the 0.0035 the rounding alone leaves at their Brightness 2.)
const VOXEL_FADE_START: f32 = 0.71;
const VOXEL_FADE_END: f32 = 1.0;
const VOXEL_FADE_LENGTH: f32 = 4.646;
// The steps a voxel's light is rounded to, after the blur: 41.689 for a white light of Brightness 1, whose
// voxel_color is 1.98. No limit up to 1,372 of them.
const VOXEL_STEPS: f32 = 41.689 / 1.98;
// The most light a voxel holds as a colour, 255 steps (a white light of Brightness 6.1 beside it). A brighter voxel holds this much
// and how many times it, and between two voxels Roblox mixes the colour and the times each by itself, so the light half way from a
// dimmer to a brighter one is less than their mean, by a quarter of the two differences' product.
// Measured on the six floors without parts of studio-automation 3d-light/lane-voxel-lamps (a white PointLight of Brightness 9 and
// Range 16): with a colour and a factor left free for each of their voxels the factor is 1 up to 238 steps, and from 267 to 375 the
// colour stays at 244 to 268 and the factor grows with the light. Of the ends tried every 8 to 32 steps 240 to 256 fit alike. On a floor
// left out of that, 3d-light/lane-voxel-scales-01's under a light of 1,373 steps, means of 4x4 pixels of the picture are at most 0.9 of
// 255 off; with the light itself mixed 3.6. Not measured: whether a coloured light's red, green and blue share the factor, as here.
const VOXEL_FULL: f32 = 255.0 / VOXEL_STEPS;
// what of it particles, beams and trails take and surfaces: the same under every LightingStyle, whatever level or distance has them read the voxels.
// The first take as much of a lamp's as of all other light. Against 684 particles of studio-automation light-particle-voxels, 3,009 of
// light-particle-field and 252 places along its beams 0.98 fits best, 0.45, 0.39 and 0.24 levels of 255 off (rms), 99 % of them within one: with
// the voxels' steps (VOXEL_STEPS) and those of a particle's own picture (particle.wgsl MOST_LIGHT) in. It was 0.966, read before either was
// known, and left 0.88, 1.12 and 1.11.
const VOXEL_LIGHT_PARTICLES: f32 = EVEN_LIT_SCALE;
const VOXEL_LIGHT_SURFACES: f32 = VOXEL_LIGHT_SURFACES_SOFT;
// what of them surfaces take under LightingStyle Soft, near and far: all of it, whatever the environment scales, with no loss to
// the surface's reflection. A lamp of Brightness 1 gives 1.9832 of light over the albedo where voxel_color holds 1.98, one step
// 0.04757: on the floors of 3d-light/lane-voxel-colors and -scales-01, white and grey, it comes out at 1.9832 to 1.9839 below 0.3 of
// light, from 0.3 to 0.7 and above. They are seen from 291 to 367 studs, where Lighting's fog (FogEnd 100000, `linear_fog`) keeps 0.4 %
// of the light back and adds 0.0046: 1.9753 was read with that fog left in. The floors under a lamp of r-object's soft-lamp recordings,
// 30 studs off, were 0.4 to 0.5 % too dark with it.
const VOXEL_LIGHT_SURFACES_SOFT: f32 = 1.0016;

// what one voxel centred at `centre` holds of `light` (its kind passed along)
fn voxel_inject(light: Light, kind: u32, centre: vec3<f32>) -> f32 {
	var source = light.position.xyz;
	var straight = false;
	if (kind == 2u) {
		let offset = centre - light.position.xyz;
		let across = vec2<f32>(dot(offset, light.right.xyz), dot(offset, light.up.xyz));
		source += light.right.xyz * clamp(across.x, -light.right.w, light.right.w);
		source += light.up.xyz * clamp(across.y, -light.up.w, light.up.w);
		straight = abs(across.x) <= light.right.w && abs(across.y) <= light.up.w && dot(offset, light.direction.xyz) > 0.0;
	}
	let to_centre = centre - source;
	let distance = length(to_centre);
	let range = light.color.w;
	let start = VOXEL_FADE_START * range;
	let past = max(distance - start, 0.0) / VOXEL_FADE_LENGTH;
	var value = (1.0 - smoothstep(start, VOXEL_FADE_END * range, distance)) / (1.0 + past * past);
	if (kind != 0u) {
		let cos_half = light.direction.w;
		let along = dot(to_centre / max(distance, 1e-6), light.direction.xyz);
		value *= select(select(saturate((along - cos_half) / max(1.0 - cos_half, 1e-6)), 0.0, cos_half >= 1.0), voxel_straight(cos_half), straight);
	}
	return value;
}

// What a SurfaceLight's voxels hold straight ahead of its face by its Angle: none at Angle 0, where
// surfaces are lit whole (light-particle-narrow: 4-stud faces at Angle 0 / 0.5 / 1 / 1.5 / 2 / 3+
// give particles 0 / 0.42 / 0.62 / 0.88 / 0.88 / 1 of it, an 8-stud face at Angle 0 none)
fn voxel_straight(cos_half: f32) -> f32 {
	let angle = degrees(2.0 * acos(clamp(cos_half, -1.0, 1.0)));
	return sqrt(saturate(angle / 3.0));
}

// the trilinear weight of the k-th of four voxels along an axis, t of the way between the middle two
fn voxel_weight(k: i32, t: f32) -> f32 {
	return select(select(1.0, t, k == 3), 1.0 - t, k == 0);
}

// The voxels lie in chunks of 32 x 16 x 32 (as shifts)
const VOXEL_CHUNK = vec3<u32>(5u, 4u, 5u);

// Whether the whole chunk of `voxel` lies behind a SurfaceLight's face. Under LightingStyle Soft such a chunk takes nothing of the
// light, and any other takes what the blur carries past the face: by faces in the middle of a chunk the voxels up to 4 studs behind
// are lit as the blur has them (studio-automation 3d-light/lane-voxel-faces, 19 SurfaceLights of Angle 30 to 180, three of them
// turned or facing down), by faces on a chunk's border they are dark (fixtures/lighting-style.luau "faces", in a Roblox client).
fn chunk_behind_face(light: Light, voxel: vec3<i32>) -> bool {
	let direction = light.direction.xyz;
	let nearest = (voxel >> VOXEL_CHUNK) + select(vec3<i32>(0), vec3<i32>(1), direction > vec3<f32>(0.0));
	return dot(vec3<f32>(nearest << VOXEL_CHUNK) * 4.0 - light.position.xyz, direction) < 0.02;
}

// The light a local light's voxels give at `position` (scaled by the reader: VOXEL_LIGHT_*), without the rounding to steps, which is
// of all the lights' sum in a voxel (the baked field has it, voxel_field.wgsl); `faces`: the chunks
// behind a SurfaceLight's face hold none of it (LightingStyle Soft, `chunk_behind_face`)
fn voxel_light(light: Light, position: vec3<f32>, faces: bool) -> vec3<f32> {
	let kind = u32(light.position.w);
	var nearest = light.position.xyz;
	if (kind == 2u) {
		let offset = position - light.position.xyz;
		nearest += light.right.xyz * clamp(dot(offset, light.right.xyz), -light.right.w, light.right.w);
		nearest += light.up.xyz * clamp(dot(offset, light.up.xyz), -light.up.w, light.up.w);
	}
	if (distance(position, nearest) >= light.voxel_color.w) {
		return vec3<f32>(0.0);
	}
	let grid = (position - 2.0) * 0.25;
	let base = floor(grid);
	let t = grid - base;
	// under Soft (`faces`) the chunks behind a SurfaceLight's face hold none of it: of the eight blurred voxels read, bit c of
	// `kept` the c-th (x, then y, then z)
	var kept = 255u;
	if (kind == 2u && faces) {
		for (var c = 0u; c < 8u; c++) {
			let corner = vec3<i32>(i32(c & 1u), i32((c >> 1u) & 1u), i32(c >> 2u));
			if (chunk_behind_face(light, vec3<i32>(base) + corner)) {
				kept &= ~(1u << c);
			}
		}
		if (kept == 0u) {
			return vec3<f32>(0.0);
		}
	}
	var sum = 0.0;
	for (var k = 0; k < 4; k++) {
		let wk = voxel_weight(k, t.z);
		for (var j = 0; j < 4; j++) {
			let wjk = voxel_weight(j, t.y) * wk;
			for (var i = 0; i < 4; i++) {
				let centre = (base + vec3<f32>(f32(i - 1), f32(j - 1), f32(k - 1))) * 4.0 + 2.0;
				var w = voxel_weight(i, t.x) * wjk;
				if (kept != 255u) {
					w = kept_weight(kept, vec3<i32>(i, j, k), t);
				}
				sum += w * voxel_inject(light, kind, centre);
			}
		}
	}
	return light.voxel_color.rgb * (sum / 27.0);
}

// The trilinear weight of the k-th of four voxels along each axis (`at`) from the blurred voxels `kept` names
// (`voxel_light`): with all eight, voxel_weight's product
fn kept_weight(kept: u32, at: vec3<i32>, t: vec3<f32>) -> f32 {
	var w = 0.0;
	for (var c = 0u; c < 8u; c++) {
		let corner = vec3<i32>(i32(c & 1u), i32((c >> 1u) & 1u), i32(c >> 2u));
		if ((kept & (1u << c)) != 0u && all(at >= corner) && all(at <= corner + 2)) {
			let f = select(1.0 - t, t, corner == vec3<i32>(1));
			w += f.x * f.y * f.z;
		}
	}
	return w;
}

const SHADING_STANDARD: u32 = 0u;
const SHADING_NEON: u32 = 1u;
const SHADING_GLASS: u32 = 2u;
const SHADING_FORCEFIELD: u32 = 3u;
const SHADING_UNLIT: u32 = 4u;
const SHADING_JOINT: u32 = 5u;
const SHADING_ADORN: u32 = 6u;
const SHADING_FACING: u32 = 7u;
const SHADING_WATER: u32 = 8u;

const TEX_COLOR: u32 = 1u;
const TEX_NORMAL: u32 = 2u;
const TEX_METALNESS: u32 = 4u;
const TEX_ROUGHNESS: u32 = 8u;
// material textures (Plastic, Wood, ...) projected on the part's box
const TEX_MATERIAL: u32 = 16u;
// colour map alpha cuts out the surface (SurfaceAppearance AlphaMode Transparency)
const TEX_ALPHA_TRANSPARENCY: u32 = 32u;
// colour map alpha blends between the part colour and the map (AlphaMode Overlay)
const TEX_ALPHA_OVERLAY: u32 = 64u;
// colour map alpha masks where the tint applies (AlphaMode TintMask)
const TEX_ALPHA_TINTMASK: u32 = 128u;
// vertex colours multiply the base colour
const TEX_VERTEX_COLOR: u32 = 256u;
// the normal map is DXT5nm: X in alpha, Y in green, Z reconstructed
const TEX_NORMAL_DXT5NM: u32 = 512u;
// a Decal / Texture drawn over its part: the colour map is projected onto the face flags.z
const TEX_DECAL: u32 = 1024u;
// a Texture: the projection tiles (studs per tile and offsets in `tiling`)
const TEX_DECAL_TILED: u32 = 2048u;
// material textures tile with the Organic pattern
const TEX_ORGANIC: u32 = 4096u;
// the Organic pattern's levels per unit of noise (organic-variant), and its slopes' v per stud of
// |y| + |z| along the edge (organic-slopes)
const ORGANIC_LEVELS: f32 = 8.0;
const ORGANIC_SLOPE_SCALE: f32 = 0.99;
// an emissive map (mask) lights the surface
const TEX_EMISSIVE: u32 = 8192u;
// the colour map decodes with the sRGB curve (a SurfaceAppearance's, and a material's image file) instead of a square (images, and
// materials' downloaded maps, which render/texels.rs keeps as the square root of light)
const TEX_SRGB: u32 = 16384u;
// a decal mapped through the mesh's own uv (a classic head's face: its uv covers only the front)
const TEX_DECAL_MESH_UV: u32 = 32768u;
// a Texture tiling from the face's centre instead of its top-left corner (MeshParts)
const TEX_DECAL_CENTERED: u32 = 65536u;
// on a terrain (UV_TERRAIN), which has no decals: its textures in a place without the 2022 materials, whose colours its own colour
// moves (mesh.wgsl terrain_shifted)
const TEX_TERRAIN_SHIFT: u32 = TEX_DECAL_CENTERED;
// the normal map holds X and Y in red and green (BC5), Z reconstructed
const TEX_NORMAL_RG: u32 = 131072u;
// material textures are a 4 x 4 atlas of Wang cells laid out by the wang index (pre-2022)
const TEX_WANG: u32 = 262144u;
// a FileMesh's vertex colours tint the part's colour (MeshParts)
const TEX_VERTEX_TINT: u32 = 524288u;
// Part.Reflectance masked by a MaterialVariant's metalness map
const TEX_CUSTOM_METAL_MASK: u32 = 1048576u;
// the normal map is flat between bytes 127 and 128 (mesh.wgsl `normal_range`)
const TEX_PACK_NORMAL: u32 = 2097152u;
// a decal on a Ball or Cylinder: through the uv of the primitive's face it names, on that face alone
const TEX_DECAL_FACE_ONLY: u32 = 4194304u;
// a MeshPart in a ViewportFrame: its FileMesh's vertex alpha is the frame image's alpha (render::guis
// windows)
const TEX_VERTEX_ALPHA: u32 = 8388608u;
// a Glass MeshPart in the world: its FileMesh's vertex alpha scales its opacity (mesh.wgsl fs_glass, settled_glass)
const TEX_GLASS_VERTEX: u32 = 1073741824u;
// a decal on a posed skinned mesh: projected from the bind pose (`vs_decal_bind`)
const TEX_DECAL_BIND: u32 = 16777216u;
// a Decal's UVOffset / UVScale (in `tiling`: scale, offset): its image at uv * scale + offset
const TEX_DECAL_UV: u32 = 33554432u;
// a MeshPart's decal: on the faces whose normal's dominant axis in the part is its face's
const TEX_DECAL_DOMINANT: u32 = 67108864u;
// the emissive map is a SurfaceAppearance's own mask image: the mask in red (sa-emission-sweep)
const TEX_EMISSIVE_RED: u32 = 134217728u;
// the colour map's alpha is not coverage: a MeshPart's or SpecialMesh's own texture up to
// OPAQUE_TRANSPARENCY, where a Roblox client draws the stored colour under any alpha (render::TEX_ALPHA_IGNORED)
const TEX_ALPHA_IGNORED: u32 = 268435456u;
// a MeshPart's or SpecialMesh's own texture, read without anisotropy (mesh.wgsl sampled_lod)
const TEX_ISOTROPIC: u32 = 536870912u;
// ResampleMode Pixelated: every map is read at the colour map's nearest pixel
const TEX_PIXELATED: u32 = 2147483648u;

// How material textures map onto the drawn shape (instance.flags.w; notes/materials.md "Mapping")
// the mesh's own uv (SurfaceAppearance, MeshPart.TextureID)
const UV_MESH: u32 = 0u;
// primitives: the vertex uv spans its flat face (code in color.a, MATERIAL_FACE_U / V), on a Ball the cube face its
// triangle was pushed out from, evenly over the triangle
const UV_PLANAR: u32 = 1u;
// meshes and unions: projected along the dominant axis of the part-space normal
const UV_BOX: u32 = 3u;
// Terrain: each chunk and slot shares the same world-space projection
const UV_TERRAIN: u32 = 4u;
// The decal's normalized box is the mesh's object space, including the bind pose on a skinned mesh.
const UV_DECAL_LOCAL: u32 = 5u;

// material texture faces: the unit-space edges along which u and v grow across the face (box faces
// in NormalId order, the wedge's slope, the corner wedge's two slopes); render::geometry::MATERIAL_FACES
const MATERIAL_FACE_U = array<vec3<f32>, 9>(
	vec3<f32>(0.0, 0.0, -1.0), vec3<f32>(-1.0, 0.0, 0.0), vec3<f32>(1.0, 0.0, 0.0),
	vec3<f32>(0.0, 0.0, 1.0), vec3<f32>(-1.0, 0.0, 0.0), vec3<f32>(-1.0, 0.0, 0.0),
	vec3<f32>(-1.0, 0.0, 0.0), vec3<f32>(1.0, 0.0, 0.0), vec3<f32>(0.0, 0.0, 1.0),
);
const MATERIAL_FACE_V = array<vec3<f32>, 9>(
	vec3<f32>(0.0, -1.0, 0.0), vec3<f32>(0.0, 0.0, -1.0), vec3<f32>(0.0, -1.0, 0.0),
	vec3<f32>(0.0, -1.0, 0.0), vec3<f32>(0.0, 0.0, 1.0), vec3<f32>(0.0, -1.0, 0.0),
	vec3<f32>(0.0, -1.0, -1.0), vec3<f32>(0.0, -1.0, 1.0), vec3<f32>(-1.0, -1.0, 0.0),
);

// The surface property (NormalId) each material face shows: box faces their own, the wedge's slope
// Front, the corner wedge's slopes Back and Left (surfaces-shapes)
const SURFACE_FACE = array<u32, 9>(0u, 1u, 2u, 3u, 4u, 5u, 5u, 2u, 3u);
// the surface atlas: 16 tiles of 2 x 2 studs stacked vertically, four copies of each group (Studs,
// Glue / Weld, Inlet, Universal), read from the first to the last and from the first again
const SURFACE_ATLAS_TILES: f32 = 16.0;

// per Enum.NormalId: face normal, decal +u (right) and +v (down) in the part's space: render::geometry::FACE_BASIS
// on the sides, turned half round on Top and Bottom, the image's top towards +Z on both (the scene board's decal-* and
// texture-* scenes of the six faces in a 0.751 client: no pixel of a Decal's more than 22 of 255 off, of a contrast of 207 to 249)
const FACE_NORMAL = array<vec3<f32>, 6>(vec3<f32>(1.0, 0.0, 0.0), vec3<f32>(0.0, 1.0, 0.0), vec3<f32>(0.0, 0.0, 1.0), vec3<f32>(-1.0, 0.0, 0.0), vec3<f32>(0.0, -1.0, 0.0), vec3<f32>(0.0, 0.0, -1.0));
const FACE_RIGHT = array<vec3<f32>, 6>(vec3<f32>(0.0, 0.0, -1.0), vec3<f32>(-1.0, 0.0, 0.0), vec3<f32>(1.0, 0.0, 0.0), vec3<f32>(0.0, 0.0, 1.0), vec3<f32>(1.0, 0.0, 0.0), vec3<f32>(-1.0, 0.0, 0.0));
const FACE_DOWN = array<vec3<f32>, 6>(vec3<f32>(0.0, -1.0, 0.0), vec3<f32>(0.0, 0.0, -1.0), vec3<f32>(0.0, -1.0, 0.0), vec3<f32>(0.0, -1.0, 0.0), vec3<f32>(0.0, 0.0, -1.0), vec3<f32>(0.0, -1.0, 0.0));

const PI: f32 = 3.14159265359;
// what a colour texture scatters of its decode (a metal mirrors with all of it, mesh.wgsl `mirrored_colour`): an image (a Decal's, a
// Texture's, a mesh's TextureID), a material's or SurfaceAppearance's map kept as sRGB (TEX_SRGB), and a material's map in a client's own
// packing. Over the scene board's floors under Decals and Textures and
// at grazing angles (57 scenes, studio-automation sim-53d9d2c) the images ask for 0.976 / 0.977 / 0.974 per channel, and white blocks of
// the eight materials whose maps always start in a side's corner, under ambient light alone (automation/3d-surface/lane-mat-amb-s0), show
// 0.9758 +- 0.0005 of their unpacked maps' decode against SmoothPlastic. Packed as a client packs them they show 0.9735 +- 0.0005: a card
// draws a block's 5- and 6-bit colours by repeating their bits, 0.2 % lighter on average than what they were chosen for
const TEXTURE_ALBEDO_SCALE: f32 = 0.977;
const MAP_ALBEDO_SCALE: f32 = 0.977;
const MATERIAL_ALBEDO_SCALE: f32 = 0.9735;
// The most light a surface shows per channel, once exposed: what Roblox's scene target holds (render::SCENE_CAP). It counts √light in
// 1023 whole steps up to its root, 2.785 (TARGET_STEP, from the noise of lit floors and from stacks of see-through layers), 4 of its light units (render/bloom.rs
// LIGHT_UNIT, from the glow of bars far brighter than it), and such a target limits a colour before it blends it or the MSAA resolve
// averages it. So a see-through surface gives its share of 2.785 at most: under a black square of Transparency 0.2 the brightest white
// shows 97 of 255 in a Roblox client. (It was 7.84 here, read off to two digits, which gives 98.) The limit is one of exposed light: a Neon
// line's quarter-covered edge row reads about a sixteenth of it at EV -1, 0 and +1 alike, 0.40 (6.44 / 16) at EV -2 (bloom-lines), and the
// bloom sees the limited edges (bloom-phase: 2.5 and 3.5 px lines glow alike at EV 0 and -1)
const EXPOSED_CAP: f32 = 7.759;
// What white shines with at Brightness 1 (render::WHITE_RADIANCE). No other shader writes one of these numbers down again
// (scene_scale_tests.rs)
const WHITE_RADIANCE: f32 = EXPOSED_CAP / 4.0;

// What LightingStyle Soft's ambient occlusion leaves of a light as the scene stores it, its root: it acts on all the light a surface shows, the
// sun's, the sky's reflection and Neon's glow with the ambient and sky light, where Realistic's takes the last two alone; and the more light there
// is, the less of it goes, channel by channel. It is the published fit of light that bounces about in a crease (Jimenez et al., "Practical Realtime
// Strategies for Accurate Indirect Occlusion", 2016: `bounced` with its numbers). A stored value `c`, 1 at EXPOSED_CAP, stands for the surface's
// albedo, and `seen` is the square root of the share of light Realistic leaves. Nothing is fitted here: 0.10, 0.17 and 0.28 of 255 left on four
// greys behind bars, on slots in deep shade and on strips of six colours (notes/render.md)
fn soft_left(seen: f32, c: vec3<f32>) -> vec3<f32> {
	// Soft stops at half before the bounce. In the deepest slots of lane-deep-shade, the square root falls to 0.44
	// while Soft stays at 155, 179 and 228 of 255 at exposures -0.35, 0 and 0.9 on white.
	let a = max(seen, 0.5);
	let bounced = ((a * (2.0404 * c - 0.3324) - 4.7951 * c + 0.6417) * a + 2.7552 * c + 0.6903) * a;
	return max(vec3<f32>(a), bounced);
}

// The clip position of a place in the world, summed as a client sums it: x, then y, then z, then the translation, each product and its sum
// rounded once. The rounding shows where two faces lie in one plane: a million studs up, where heights go in steps of 0.0625, it decides which
// strip of a thin plate shows through the floor under it (far_plane_tests.rs `a_plate_a_million_studs_up_shows_in_the_strip_recorded`; of 480
// orders and roundings only this order, fused, gives the recorded strip). Every pass that asks which face is in front goes through here.
fn clip_position(view_proj: mat4x4<f32>, at: vec3<f32>) -> vec4<f32> {
	return one_step(at.z, view_proj[2], one_step(at.y, view_proj[1], view_proj[0] * at.x)) + view_proj[3];
}

// `weight` · `value` + `sum`, rounded once, as a graphics card takes it in one step. Windows' software renderer (`const SOFTWARE: bool`,
// render::pipelines `common`) rounds the product too, fma() or not: there what the two roundings lose is worked out and added, as
// shadow_blur.wgsl's own does.
fn one_step(weight: f32, value: vec4<f32>, sum: vec4<f32>) -> vec4<f32> {
	if (!SOFTWARE) {
		return fma(value, vec4<f32>(weight), sum);
	}
	// (0: no view and no place is near 1e30, but the compiler can't tell)
	let nothing = select(0u, 1u, abs(weight) > 1e30);
	let product = as_rounded(weight * value, nothing);
	let weight_high = bitcast<f32>(bitcast<u32>(weight) & 0xfffff000u);
	let value_high = bitcast<vec4<f32>>(bitcast<vec4<u32>>(value) & vec4<u32>(0xfffff000u));
	let weight_low = weight - weight_high;
	let value_low = value - value_high;
	let product_lost = ((weight_high * value_high - product) + weight_high * value_low + weight_low * value_high) + weight_low * value_low;
	let whole = as_rounded(product + sum, nothing);
	let added = as_rounded(whole - product, nothing);
	return whole + ((product - (whole - added)) + (sum - added) + product_lost);
}

// `value` as the 32-bit number it was rounded to: the shader compiler takes (a + b) - a for b unless it can't tell that the bits stay the same
fn as_rounded(value: vec4<f32>, nothing: u32) -> vec4<f32> {
	return bitcast<vec4<f32>>(bitcast<vec4<u32>>(value) ^ vec4<u32>(nothing));
}

// The line's cross section is in pixels. Use the same tube for colour, ids and layer counts.
fn line_position(frame: Frame, instance: Instance, position: vec3<f32>) -> vec3<f32> {
	let axis = (instance.model * vec4<f32>(0.0, 0.0, position.z, 1.0)).xyz;
	let depth = max((frame.view_proj * vec4<f32>(axis, 1.0)).w, 0.0);
	let tall = length(vec3<f32>(frame.view_proj[0].y, frame.view_proj[1].y, frame.view_proj[2].y));
	let pixel = 2.0 * depth * frame.viewport.w / tall;
	var diameter = instance.texture.x;
	if (instance.texture.y < 0.0) {
		diameter = (diameter + 2.0) * frame.line_scale * frame.viewport.y * frame.viewport.z;
	}
	return axis + (instance.model * vec4<f32>(position.xy, 0.0, 0.0)).xyz * (pixel * diameter);
}

// near / distance along the view, from the depth the buffer holds: a client's far plane (render::camera CLIENT_FAR) lies at 0 there, so
// `far_share`, near / far, is off it (frame.planes.x; 0 for a camera without a far plane). Where nothing was drawn it gives the far
// plane's: ask for `stored > 0.0` first where that matters.
fn near_over_distance(stored: f32, far_share: f32) -> f32 {
	return stored * (1.0 - far_share) + far_share;
}

// Ids and layers sample geometry at the pixel centre. Only the colour pass fades the line's edge.
fn id_layer_clip(frame: Frame, instance: Instance, position: vec3<f32>) -> vec4<f32> {
	if (instance.flags.x == SHADING_UNLIT && instance.texture.y < 0.0) {
		return clip_position(frame.view_proj, line_position(frame, instance, position));
	}
	return clip_position(frame.view_proj, (instance.model * vec4<f32>(position, 1.0)).xyz);
}

// Where a pixel's first of 4 samples lies from its middle, in pixels left and up (Direct3D's standard pattern): what is drawn over the
// opaque scene takes the depth behind it there, a ForceField's glow (mesh.wgsl `depth_gap`) and a particle's fade (particle.wgsl
// `particle_light`) as SunRaysEffect does (render::post::SUN_RAYS_COVER_STEPS).
const FIRST_SAMPLE: vec2<f32> = vec2<f32>(0.125, 0.375);

// The depth of the opaque scene at the pixel's first sample, from `depth`, which holds it at the pixels' middles: on a flat surface it
// changes evenly over the picture. At its edge one of the pixels to either side shows another surface: the one whose depth is nearer
// this one's gives the slope.
// In a view of one sample a pixel (graphics quality levels 1 to 16) that sample is the middle. Where the first of two lies (level 17) was
// not measured: the middle too. (With R_OBJECT_SCENE_DEPTH_COPY=1, off by default, `depth` holds the first samples already, and this
// goes as far again.)
fn first_sample_depth(depth: texture_depth_2d, pixel: vec2<i32>, samples: u32) -> f32 {
	let middle = textureLoad(depth, pixel, 0);
	if (samples != 4u) {
		return middle;
	}
	let last = vec2<i32>(textureDimensions(depth)) - vec2<i32>(1);
	let before = vec2<f32>(textureLoad(depth, max(pixel - vec2<i32>(1, 0), vec2<i32>(0)), 0), textureLoad(depth, max(pixel - vec2<i32>(0, 1), vec2<i32>(0)), 0)) - middle;
	let after = middle - vec2<f32>(textureLoad(depth, min(pixel + vec2<i32>(1, 0), last), 0), textureLoad(depth, min(pixel + vec2<i32>(0, 1), last), 0));
	return middle + dot(FIRST_SAMPLE, select(after, before, abs(before) <= abs(after)));
}

fn srgb_to_linear(c: vec3<f32>) -> vec3<f32> {
	let low = c / 12.92;
	let high = pow((c + 0.055) / 1.055, vec3<f32>(2.4));
	return select(high, low, c <= vec3<f32>(0.04045));
}

// The Atmosphere's fog (notes/render.md "Atmosphere"). How much of a surface `distance` studs away
// shows through: exp(-0.1 · Density⁴ · distance) (atmosphere-distance: Density 0.2-1 within 0.3 %,
// whatever the haze, glare and Offset); the rest is the sky seen through the haze, blurred: the
// sky's specular chain at a level that grows with the transmission, the nearest surfaces taking the
// widest blur and the farthest the sky right behind them (atmosphere-mips), Offset keeping the
// level from getting sharper than it allows (atmosphere-objects2).
fn atmosphere_transmission(frame: Frame, distance: f32) -> f32 {
	// (haze_shape.x: the Atmosphere's StartDistance, where its fog begins)
	return exp(-frame.atmosphere.x * max(distance - frame.haze_shape.x, 0.0));
}

fn atmosphere_fog(frame: Frame, sky: texture_cube<f32>, sky_sampler: sampler, position: vec3<f32>, color: vec3<f32>, additive: f32) -> vec3<f32> {
	let offset = position - frame.camera_position.xyz;
	let distance = camera_distance(frame, position);
	let direction = offset / max(length(offset), 1e-4);
	let transmission = atmosphere_transmission(frame, distance);
	let level = max(frame.atmosphere.y * pow(transmission, frame.atmosphere.w), frame.atmosphere.z);
	let sky_sample = textureSampleLevel(sky, sky_sampler, direction, level);
	var haze = sky_sample.rgb;
	if (frame.haze_shape.w > 0.0) {
		haze += haze_over_reflected(frame, direction) * sky_sample.a;
	}
	// additive light (beams, particles with LightEmission) fades without taking the haze's colour
	return color * transmission + haze * (1.0 - transmission) * (1.0 - additive);
}

// By the time of day's tint the sky chain holds the haze reflections show, lit by the tinted sky
// light; surfaces fade into the haze drawn, lit by the untinted light (a place at night): what that
// adds along `direction` where the haze is whole, the six faces' difference blended by the
// direction's squared components (`render::environment::AtmosphereSky::sky`), to be taken by the
// haze's share blurred as the chain's level is (a place at night: the share unblurred left a floor
// 55-70 studs off 3-4 of 255 too blue)
fn haze_over_reflected(frame: Frame, direction: vec3<f32>) -> vec3<f32> {
	let n2 = direction * direction;
	let x = select(frame.haze_light[1].xyz, frame.haze_light[0].xyz, direction.x > 0.0);
	let y = select(frame.haze_light[3].xyz, frame.haze_light[2].xyz, direction.y > 0.0);
	let z = select(frame.haze_light[5].xyz, frame.haze_light[4].xyz, direction.z > 0.0);
	return (n2.x * x + n2.y * y + n2.z * z) / max(n2.x + n2.y + n2.z, 1e-8);
}

// How far `position` is from the camera, studs: an orthographic one is drawn from an eye frame.fog.w behind where it
// stands (render::camera::PULL).
fn camera_distance(frame: Frame, position: vec3<f32>) -> f32 {
	return max(length(position - frame.camera_position.xyz) - frame.fog.w, 0.0);
}

// Lighting's fog (FogStart, FogEnd, FogColor), unless an Atmosphere with Density replaces it: with u
// the distance's share of the way from FogStart to FogEnd, the fog takes 2 (1 - 2^-u) of the colour
// (studio-automation 3d-light/lane-fog-shade: strips under a black, a white and no fog, u 0.23 to 0.61,
// rms 0.0013 in four takes. The family (1 - e^(-k u)) / (1 - e^-k) fits best at k 0.684 by what the black
// fog takes and at 0.694 by what the white one adds, and this is k = ln 2), its colour the light of a
// skybox texel (render::fog_light; frame.fog_color). Additive light fades.
fn linear_fog_share(frame: Frame, distance: f32) -> f32 {
	let u = saturate((distance - frame.fog.x) / max(frame.fog.y - frame.fog.x, 1e-3));
	return 2.0 * (1.0 - exp2(-u));
}

fn linear_fog(frame: Frame, position: vec3<f32>, color: vec3<f32>, additive: f32) -> vec3<f32> {
	let fog = linear_fog_share(frame, camera_distance(frame, position));
	return color * (1.0 - fog) + frame.fog_color.rgb * fog * (1.0 - additive);
}

// What the Atmosphere or Lighting's fog leaves of a particle, beam or trail: what it shows and covers
// in the √ target alike fade by what a surface at its distance keeps, taking nothing of the haze's or
// the fog's colour (vfx-atmosphere-fade: gray squares at LightEmission 1 and 0 and beams at
// LightEmission 1, 25 to 1,600 studs off over a dark sky: through Density 0.375 Studio keeps 0.96 /
// 0.86 / 0.49 / 0.04 of their light at 25 / 100 / 400 / 1,600 studs, the transmission 0.95 / 0.82 /
// 0.45 / 0.04, where r-object's light faded before the √ kept its square root; in a black fog to 1,600
// studs the squares at its end vanish into the sky behind them, not the fog's black;
// vfx-atmosphere-panel: before a gray panel in a red fog a LightEmission 0 square keeps its gray as it
// fades into the reddened panel; beam-misc fog 94.99 → 99.92 % within 2)
fn fog_kept(frame: Frame, position: vec3<f32>) -> f32 {
	let distance = camera_distance(frame, position);
	if (frame.atmosphere.w > 0.0) {
		return atmosphere_transmission(frame, distance);
	}
	if (frame.fog.z > 0.5) {
		return 1.0 - linear_fog_share(frame, distance);
	}
	return 1.0;
}

// Studio's sky light on a surface of albedo 1 facing n: the ambient cube's six values blended by
// the normal's squared components (sky-kernel: skies white in one image only light a ball as the
// cube of their exact cosine irradiance, rms 0.004; the 9-coefficient SH irradiance misses by 0.06,
// with a glow facing away from the image that Studio does not have)
fn sky_light(frame: Frame, n: vec3<f32>) -> vec3<f32> {
	let n2 = n * n;
	let x = select(frame.sky_cube[1].xyz, frame.sky_cube[0].xyz, n.x > 0.0);
	let y = select(frame.sky_cube[3].xyz, frame.sky_cube[2].xyz, n.y > 0.0);
	let z = select(frame.sky_cube[5].xyz, frame.sky_cube[4].xyz, n.z > 0.0);
	return (n2.x * x + n2.y * y + n2.z * z) / max(n2.x + n2.y + n2.z, 1e-8);
}

// The sky's light on what is lit the same whichever way it faces: the mean of the ambient cube's six colours (fixtures/world-guis.luau
// "sky": world GUIs facing each axis read 0.98 of the mean of what a white part facing each axis reads, under the default sky and
// skies white in one image only, where the sky's average radiance fell 1-3.6 % short in green and blue)
fn even_sky_light(frame: Frame) -> vec3<f32> {
	var sum = vec3<f32>(0.0);
	for (var axis = 0; axis < 6; axis++) {
		sum += frame.sky_cube[axis].xyz;
	}
	return sum / 6.0;
}

// World GUIs, particles, beams and trails take this much of what lights a white part (gui.wgsl GUI_LIT_SCALE)
const EVEN_LIT_SCALE: f32 = 0.98;

// What one particle, beam or trail adds lands in whole steps in Studio (particle-quantize: stacks of 50 faint additive squares add
// their light in multiples of √7.75 / 1023, at Brightness 0.25-4 alike; in a Roblox client the same
// stacks at -2, +1 and +2 EV step as finely as the exposed light. studio-automation beamstep: 340 of 341 stacks of 50 beams show the
// level of the same stack of particles beside them within one, at -2, 0 and +2 EV). r-object's target is float and unexposed: each
// one's own light is rounded so. The steps are the surfaces' (render::SCENE_STEP): 1023 of them up to 2.784 give 95.5 % of 5,231
// recorded levels of gray lit particles exactly, up to 2.7821 88.9 % (studio-automation particle-light and particle-day).
// (√EXPOSED_CAP over 1023)
const TARGET_STEP: f32 = 2.785498 / 1023.0;
// How finely a card holds a layer's light while it blends it into a target of 10 bits a channel: cut down to this share of the target's
// range, then put on the nearest of its steps. So light goes up a step from 0.562 of one on, from 0.500 on at 63 steps, from 0.562 again
// at 64, and so on: 99.99 % of 130,000 lights drawn into such a target on a graphics card. 2,099 stacks of 30 particles or beams
// recorded close around those places, at -2, 0 and +2 EV and at opacity 1 and 4 of 255, all lie on the right side with what the fog of a
// default place takes 100 studs off (0.14 %), and 831 of them on the wrong one from a half on (studio-automation beamedge, two takes)
const BLEND_STEPS: f32 = 16384.0;

// A finished colour (a GUI's) on the nearest step: 45 of the 49 recorded greys (recorded_gui_greys_tests.rs)
fn target_steps(frame: Frame, light: vec3<f32>) -> vec3<f32> {
	let step = TARGET_STEP / sqrt(frame.environment.z);
	return round(light / step) * step;
}

// The light of one particle, beam or trail
fn layer_steps(frame: Frame, light: vec3<f32>) -> vec3<f32> {
	let step = TARGET_STEP / sqrt(frame.environment.z);
	return floor(floor(light / (step * 1023.0) * BLEND_STEPS) / BLEND_STEPS * 1023.0 + 0.5) * step;
}
