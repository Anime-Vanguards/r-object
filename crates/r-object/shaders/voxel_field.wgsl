// The local lights' voxels baked for a view (render::voxel_field, notes/render.md "Local lights"):
// each voxel of the field holds Σ over the lights of voxel_color · its 27 neighbours' fade / 27, the
// blurred voxel `voxel_light` reads four of along each axis. Read trilinearly between two of them
// (voxel_read.wgsl) it gives what `voxel_light`'s 64 voxels give, but for the rounding and the light between voxels brighter
// than VOXEL_FULL, in one filtered sample a pixel whatever the lights. Under LightingStyle Soft the chunks behind a SurfaceLight's face hold
// none of it (`chunk_behind_face`), and a shadowed light's neighbours each keep their share of it past the parts round it
// (render::voxel_field::visibility) before the blur.

struct FieldInfo {
	// the first voxel's index (voxel i's centre at 4i + 2 studs), w bit 1 with the lights' visibility, bit 2
	// LightingStyle Soft (the chunks behind a SurfaceLight's face hold none of it)
	origin: vec4<i32>,
	// voxels along x, y and z, w the lights
	size: vec4<u32>,
}

// a light's visibility: its box's first voxel, w its first byte in `visibility` (-1: it keeps all of it); its
// voxels along x, y and z
struct Seen {
	origin: vec4<i32>,
	size: vec4<i32>,
}

@group(0) @binding(0) var<uniform> info: FieldInfo;
@group(0) @binding(1) var<storage, read> lights: array<Light>;
@group(0) @binding(2) var field: texture_storage_3d<rgba16float, write>;
@group(0) @binding(3) var<storage, read> seen: array<Seen>;
@group(0) @binding(4) var<storage, read> visibility: array<u32>;

// what of its light the voxel `voxel` keeps (its box `box`)
fn kept(box: Seen, voxel: vec3<i32>) -> f32 {
	let at = voxel - box.origin.xyz;
	if (any(at < vec3<i32>(0)) || any(at >= box.size.xyz)) {
		return 1.0;
	}
	let byte = u32(box.origin.w + at.x + box.size.x * (at.z + box.size.z * at.y));
	return f32((visibility[byte / 4u] >> ((byte % 4u) * 8u)) & 255u) / 255.0;
}

// What of its light the blur of `voxel` takes the neighbour `at` cells from it to keep (the light itself is the neighbour's
// own); `home`: the light's chunk. Roblox keeps the voxels in chunks of 32 x 16 x 32: past a side of its chunk that faces the
// light's own a voxel takes the neighbour's share, past any other side the share it has itself in the neighbour's place along that
// axis, and past more than one side at once the mean of what it takes past each of them alone: past all three first that of the two
// beside it, then of that and the one above or below. (studio-automation
// 3d-light/lane-voxel-spread, lamps just above a border and 4-stud blocks there, across X, Y, and X and Z: the light lost on the floor
// off by 0.0028 to 0.0035 of the lamp's, as away from the borders. lane-voxel-room-lamp, a room round the corner of eight chunks with
// its lamp below the border along Z: 13 voxels' light in two colours off by 0.31 of a step; with the neighbour's share past every upper
// side and the light starting past the border 1.40. Of 64 of that room's voxels in three colours the one round the corner of the eight
// chunks came out a step short with a third for each side: it asks for 0.48 to 0.74 for the one below, and no other voxel changes.
// r-object's soft-lamp recordings, a block on a floor at a border across all three: 38 patches of its faces within about 1 %; with its own
// share past every side, their feet were 4 to 9 % too dark. The block's face that the corner's voxel lights: 0.04 of 255 off, with thirds 0.38.)
fn kept_near(box: Seen, voxel: vec3<i32>, at: vec3<i32>, home: vec3<i32>) -> f32 {
	let own = voxel >> VOXEL_CHUNK;
	let other = (voxel + at) >> VOXEL_CHUNK;
	let crossed = own != other;
	let past = select(vec3<i32>(0), at, abs(other - home) < abs(own - home));
	let sides = i32(crossed.x) + i32(crossed.y) + i32(crossed.z);
	if (sides < 2) {
		return kept(box, voxel + select(at, past, crossed));
	}
	let inside = voxel + select(at, vec3<i32>(0), crossed);
	var beside = 0.0;
	if (crossed.x) {
		beside += kept(box, inside + vec3<i32>(past.x, 0, 0));
	}
	if (crossed.z) {
		beside += kept(box, inside + vec3<i32>(0, 0, past.z));
	}
	if (!crossed.y) {
		return beside * 0.5;
	}
	return (beside / f32(sides - 1) + kept(box, inside + vec3<i32>(0, past.y, 0))) * 0.5;
}

@compute @workgroup_size(64)
fn bake(@builtin(global_invocation_id) id: vec3<u32>) {
	let index = id.x;
	let size = info.size.xyz;
	if (index >= size.x * size.y * size.z) {
		return;
	}
	let voxel = info.origin.xyz + vec3<i32>(vec3<u32>(index % size.x, (index / size.x) % size.y, index / (size.x * size.y)));
	let centre = vec3<f32>(voxel) * 4.0 + 2.0;
	var light_sum = vec3<f32>(0.0);
	for (var l = 0u; l < info.size.w; l++) {
		let light = lights[l];
		let kind = u32(light.position.w);
		var nearest = light.position.xyz;
		if (kind == 2u) {
			let offset = centre - light.position.xyz;
			if ((info.origin.w & 2) != 0 && chunk_behind_face(light, voxel)) {
				continue;
			}
			nearest += light.right.xyz * clamp(dot(offset, light.right.xyz), -light.right.w, light.right.w);
			nearest += light.up.xyz * clamp(dot(offset, light.up.xyz), -light.up.w, light.up.w);
		}
		// past its reach (R + 8√3) every neighbour's centre is past R: none holds any
		if (distance(centre, nearest) >= light.voxel_color.w) {
			continue;
		}
		var box = Seen(vec4<i32>(0, 0, 0, -1), vec4<i32>(0));
		if ((info.origin.w & 1) != 0) {
			box = seen[l];
		}
		let home = vec3<i32>(floor(light.position.xyz * 0.25)) >> VOXEL_CHUNK;
		var sum = 0.0;
		for (var k = -1; k <= 1; k++) {
			for (var j = -1; j <= 1; j++) {
				for (var i = -1; i <= 1; i++) {
					let value = voxel_inject(light, kind, centre + vec3<f32>(f32(i), f32(j), f32(k)) * 4.0);
					if (box.origin.w >= 0 && value > 0.0) {
						sum += value * kept_near(box, voxel, vec3<i32>(i, j, k), home);
					} else {
						sum += value;
					}
				}
			}
		}
		light_sum += light.voxel_color.rgb * (sum / 27.0);
	}
	light_sum = floor(light_sum * VOXEL_STEPS + 0.5) / VOXEL_STEPS;
	// a colour of at most VOXEL_FULL and, of a brighter voxel, how many times it (voxel_read.wgsl mixes the two apart)
	let times = max(max(light_sum.r, max(light_sum.g, light_sum.b)) / VOXEL_FULL, 1.0);
	textureStore(field, voxel - info.origin.xyz, vec4<f32>(light_sum / times, times));
}
