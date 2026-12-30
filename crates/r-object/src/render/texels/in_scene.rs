/// The mip chain of an RGBA8 tangent-space normal map (x in red, y in green, levels 1.. replaced): each texel the
/// renormalised average of the 2 x 2 unit normals below it (z rebuilt from x and y), alpha averaged. A box filter of the
/// stored values would flatten the slopes level by level. Sizes that do not halve evenly fall back to that box filter.
pub fn normal_mips(image: &mut r_object_image::Image) {
	use r_object_image::PixelFormat;
	let (mut width, mut height) = (image.width as usize, image.height as usize);
	if image.format != PixelFormat::Rgba8 || image.levels.len() != 1 || image.depth > 1 || image.layers > 1 || image.levels[0].len() != width * height * 4 {
		r_object_image::generate_mips(image);
		return;
	}
	let mut dims = (width, height);
	while dims != (1, 1) {
		if (dims.0 > 1 && dims.0 % 2 == 1) || (dims.1 > 1 && dims.1 % 2 == 1) {
			r_object_image::generate_mips(image);
			return;
		}
		dims = ((dims.0 / 2).max(1), (dims.1 / 2).max(1));
	}
	// unit normals and alpha in floats, so levels do not drift through rounding
	let mut texels: Vec<[f32; 4]> = image.levels[0]
		.chunks_exact(4)
		.map(|p| {
			let x = p[0] as f32 / 127.5 - 1.0;
			let y = p[1] as f32 / 127.5 - 1.0;
			let z = (1.0 - x * x - y * y).max(0.0).sqrt();
			[x, y, z, p[3] as f32 / 255.0]
		})
		.collect();
	let encode = |value: f32| ((value * 0.5 + 0.5).clamp(0.0, 1.0) * 255.0 + 0.5) as u8;
	while (width, height) != (1, 1) {
		let (next_width, next_height) = ((width / 2).max(1), (height / 2).max(1));
		let (step_x, step_y) = (width / next_width, height / next_height);
		let mut next = Vec::with_capacity(next_width * next_height);
		for y in 0..next_height {
			for x in 0..next_width {
				let mut sum = [0.0f32; 4];
				for dy in 0..step_y {
					for dx in 0..step_x {
						let texel = texels[(y * step_y + dy) * width + x * step_x + dx];
						for (total, value) in sum.iter_mut().zip(texel) {
							*total += value;
						}
					}
				}
				let length = (sum[0] * sum[0] + sum[1] * sum[1] + sum[2] * sum[2]).sqrt().max(1e-6);
				let count = (step_x * step_y) as f32;
				next.push([sum[0] / length, sum[1] / length, sum[2] / length, sum[3] / count]);
			}
		}
		image.levels.push(next.iter().flat_map(|n| [encode(n[0]), encode(n[1]), encode(n[2]), (n[3].clamp(0.0, 1.0) * 255.0 + 0.5) as u8]).collect());
		texels = next;
		(width, height) = (next_width, next_height);
	}
}
