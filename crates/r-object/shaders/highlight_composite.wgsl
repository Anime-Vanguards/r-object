// Lays a view's Highlights over its finished straight-alpha display image on the GPU, as
// `highlights::composite` does after a readback, pixel for pixel: a view kept on the GPU
// (ViewRequest::texture, r-interface play's window) is never read back. Under a ColorCorrectionEffect
// every view's Highlights are laid here, over what the correction gives before it is cut to 0-1, as Studio does:
// `past` is what the cut took off and the share of the pixel it is of (shaders/resolve.wgsl `fs_resolve_past`), and `handles` the handles
// drawn over the picture since, which hide it, each a single clear texel where there is none. The mask is the parts' Highlight ids
// at the image's size, highlights::MASK_OFFSET off its pixel grid; `styles` holds each Highlight's
// fill and band as `highlights::style_table` makes them: `blend`'s result for every opaque pixel
// value and for a clear pixel, then the colour and opacity for a see-through pixel's blend, worked
// out here as `blend` does.
@group(0) @binding(0) var image: texture_2d<f32>;
@group(0) @binding(1) var mask: texture_2d<u32>;
@group(0) @binding(2) var<storage, read> styles: array<u32>;
@group(0) @binding(3) var past: texture_2d<f32>;
@group(0) @binding(4) var handles: texture_2d<f32>;

// the u32s of one Highlight's fill or band (highlights::REGION)
const REGION: u32 = 261u;

// the Highlight owning pixel (x, y): its mask texel's id
fn owner(x: i32, y: i32, size: vec2<i32>) -> u32 {
	if x < 0 || y < 0 || x >= size.x || y >= size.y {
		return 0u;
	}
	return textureLoad(mask, vec2<i32>(x, y), 0).r;
}

// f32::round for a value >= 0 (half away from zero)
fn round_half_up(value: f32) -> f32 {
	let whole = floor(value);
	return select(whole, whole + 1.0, value - whole >= 0.5);
}

// How far past 0-255 the picture went at a pixel of opacity `alpha`, per channel, and the share of the pixel that did: as much as the
// handles over it leave of it to see.
fn beyond(xy: vec2<i32>, alpha: f32) -> vec4<f32> {
	let cut = textureLoad(past, xy, 0);
	var seen = 1.0;
	if all(textureDimensions(handles) == textureDimensions(image)) {
		seen = saturate((alpha - textureLoad(handles, xy, 0).a) / max(alpha, 1e-6));
	}
	return vec4<f32>(cut.rgb * 255.0, cut.a * seen);
}

fn channel(entry: u32, index: u32) -> f32 {
	return f32((entry >> (8u * index)) & 255u);
}

@fragment
fn fs_main(@builtin(position) pos: vec4<f32>) -> @location(0) vec4<f32> {
	let xy = vec2<i32>(pos.xy);
	let size = vec2<i32>(textureDimensions(image));
	let base = textureLoad(image, xy, 0);
	let own = owner(xy.x, xy.y, size);
	var neighbours = array<u32, 4>(owner(xy.x - 1, xy.y, size), owner(xy.x + 1, xy.y, size), owner(xy.x, xy.y + 1, size), owner(xy.x, xy.y - 1, size));
	// the outline: the mask's edge pixels and the ones just outside them
	var outline = 0u;
	if own != 0u && (neighbours[0] != own || neighbours[1] != own || neighbours[2] != own || neighbours[3] != own) {
		outline = own;
	} else {
		for (var i = 0u; i < 4u; i++) {
			if neighbours[i] != 0u && neighbours[i] != own {
				outline = neighbours[i];
				break;
			}
		}
	}
	var at = 0u;
	if outline != 0u {
		at = ((outline - 1u) * 2u + 1u) * REGION;
	} else if own != 0u {
		at = (own - 1u) * 2u * REGION;
	} else {
		return base;
	}
	let color = vec3<f32>(bitcast<f32>(styles[at + 257u]), bitcast<f32>(styles[at + 258u]), bitcast<f32>(styles[at + 259u]));
	let opacity = bitcast<f32>(styles[at + 260u]);
	if opacity <= 0.0 {
		return base;
	}
	let pixel = vec4<u32>(floor(base * 255.0 + 0.5));
	let more = beyond(xy, base.a);
	// (a tenth of a level is a sum's rounding: nothing was cut)
	let was_cut = abs(more.rgb) * more.a >= vec3<f32>(0.1);
	if pixel.a == 255u && !any(was_cut) {
		let red = styles[at + pixel.r];
		return vec4<f32>(channel(red, 0u), channel(styles[at + pixel.g], 1u), channel(styles[at + pixel.b], 2u), channel(red, 3u)) / 255.0;
	}
	if pixel.a == 0u {
		let clear = styles[at + 256u];
		return vec4<f32>(channel(clear, 0u), channel(clear, 1u), channel(clear, 2u), channel(clear, 3u)) / 255.0;
	}
	let alpha = f32(pixel.a) / 255.0;
	let total = opacity + alpha * (1.0 - opacity);
	// (in `blend`'s order of steps: another one rounds a half to the other side)
	let over = color * 255.0 * opacity + vec3<f32>(pixel.rgb) * alpha * (1.0 - opacity);
	var value = over / max(total, 1e-6);
	if any(was_cut) {
		// The share that was cut shows black or white in the picture: under the Highlight it shows what it was before, cut only now. The
		// rest of the pixel keeps its colour, so a Highlight that hides nothing changes nothing.
		let laid = color * 255.0 * opacity / max(total, 1e-6);
		let through = alpha * (1.0 - opacity) / max(total, 1e-6);
		let left = laid + select(vec3<f32>(0.0), vec3<f32>(255.0), more.rgb > vec3<f32>(0.0)) * through;
		value += select(vec3<f32>(0.0), (clamp(left + more.rgb * through, vec3<f32>(0.0), vec3<f32>(255.0)) - left) * more.a, was_cut);
	}
	if pixel.a == 255u {
		// (a channel in which nothing was cut stays `blend`'s own)
		let plain = vec3<f32>(channel(styles[at + pixel.r], 0u), channel(styles[at + pixel.g], 1u), channel(styles[at + pixel.b], 2u));
		value = select(plain, value, was_cut);
	}
	let rgb = clamp(vec3<f32>(round_half_up(value.r), round_half_up(value.g), round_half_up(value.b)), vec3<f32>(0.0), vec3<f32>(255.0));
	return vec4<f32>(rgb, clamp(round_half_up(total * 255.0), 0.0, 255.0)) / 255.0;
}
