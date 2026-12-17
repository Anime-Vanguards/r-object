//! A stand-in for r-interface in tests: it fills Frames with their BackgroundColor3 and draws nothing else, so that what r-object
//! itself does with a SurfaceGui or BillboardGui (where it is, how large, how lit, over or under what) shows in a picture on a
//! machine without r-interface. What GUI objects look like is r-interface's to test.

use std::path::Path;
use std::sync::Arc;

use anyhow::{Context, Result};
use rbx_dom_weak::WeakDom;
use rbx_dom_weak::types::{Color3, Ref, UDim, UDim2, Variant};

use super::r_interface::{InProcess, draw_in_process};

struct PlainFrames;

/// Has the GUIs of this process drawn as plain Frames.
pub(super) fn draw() {
	draw_in_process(Arc::new(PlainFrames));
}

/// Left, top, right and bottom, in pixels.
type Rect = [f64; 4];

struct Sheet {
	width: usize,
	rows: Vec<u8>,
	scale: f64,
	/// How far past its canvas the GUI being drawn reaches, in GUI pixels (left, top, right, bottom); r-object makes room for it
	reach: [f64; 4],
}

impl Sheet {
	/// Fills the pixels whose middles are in `rect` and `clip`.
	fn fill(&mut self, rect: Rect, clip: Rect, color: Color3) {
		let height = self.rows.len() / 4 / self.width;
		let first = |low: f64, size: usize| ((low - 0.5).ceil().max(0.0) as usize).min(size);
		let [left, top] = [first(rect[0].max(clip[0]), self.width), first(rect[1].max(clip[1]), height)];
		let [right, bottom] = [first(rect[2].min(clip[2]), self.width), first(rect[3].min(clip[3]), height)];
		for y in top..bottom {
			for x in left..right {
				let at = (y * self.width + x) * 4;
				self.rows[at..at + 4].copy_from_slice(&[color.r, color.g, color.b, 1.0].map(|channel| (channel * 255.0).round() as u8));
			}
		}
	}

	/// Draws what `parent`, at `within`, holds, on a canvas at `canvas`.
	fn children(&mut self, dom: &WeakDom, parent: Ref, within: Rect, clip: Rect, canvas: Rect) {
		for &child in dom.get_by_ref(parent).map_or(&[][..], |parent| parent.children()) {
			let Some(frame) = dom.get_by_ref(child).filter(|child| child.class == "Frame") else {
				continue;
			};
			let udim2 = |name: &str| match frame.properties.get(&name.into()) {
				Some(Variant::UDim2(value)) => *value,
				_ => UDim2::new(UDim::new(0.0, 0), UDim::new(0.0, 0)),
			};
			let along = |of: UDim, size: f64| f64::from(of.scale) * size + f64::from(of.offset) * self.scale;
			let (position, size) = (udim2("Position"), udim2("Size"));
			let (width, height) = (within[2] - within[0], within[3] - within[1]);
			let (left, top) = (within[0] + along(position.x, width), within[1] + along(position.y, height));
			let rect = [left, top, left + along(size.x, width), top + along(size.y, height)];
			let seen = !matches!(frame.properties.get(&"BackgroundTransparency".into()), Some(Variant::Float32(transparency)) if *transparency >= 1.0);
			if seen {
				let color = match frame.properties.get(&"BackgroundColor3".into()) {
					Some(Variant::Color3(color)) => *color,
					Some(Variant::Color3uint8(color)) => Color3::from(*color),
					_ => Color3::new(1.0, 1.0, 1.0),
				};
				self.fill(rect, clip, color);
				let past = [canvas[0] - rect[0], canvas[1] - rect[1], rect[2] - canvas[2], rect[3] - canvas[3]];
				for (reach, past) in self.reach.iter_mut().zip(past) {
					*reach = reach.max(past / self.scale);
				}
			}
			let clips = matches!(frame.properties.get(&"ClipsDescendants".into()), Some(Variant::Bool(true)));
			let inner = if clips { [clip[0].max(rect[0]), clip[1].max(rect[1]), clip[2].min(rect[2]), clip[3].min(rect[3])] } else { clip };
			self.children(dom, child, rect, inner, if frame.name == "Canvas" { rect } else { canvas });
		}
	}
}

impl InProcess for PlainFrames {
	fn name(&self) -> String {
		"plain frames".into()
	}

	// (nothing it draws is kept on disk)
	fn revision(&self) -> String {
		"unbuilt".into()
	}

	fn render(&self, argv: &[String], _out: &Path, _offline: bool) -> Result<(serde_json::Value, Vec<u8>)> {
		let option = |name: &str| argv.iter().position(|arg| arg == name).and_then(|at| argv.get(at + 1)).with_context(|| format!("no {name} in {argv:?}"));
		let scale: f64 = option("--scale")?.parse()?;
		let (width, height) = option("--viewport")?.split_once('x').context("the viewport")?;
		let [width, height] = [width, height].map(|side| side.parse::<f64>().map(|side| (side * scale).round()));
		let (width, height) = (width?, height?);
		let dom = rbx_binary::from_reader(std::fs::read(option("--model")?)?.as_slice())?;
		let mut sheet = Sheet { width: width as usize, rows: vec![0; width as usize * height as usize * 4], scale, reach: [0.0; 4] };
		let mut reaches = Vec::new();
		let all = [0.0, 0.0, width, height];
		for (index, &screen) in dom.root().children().iter().enumerate() {
			sheet.reach = [0.0; 4];
			sheet.children(&dom, screen, all, all, all);
			reaches.push(serde_json::json!({ "displayOrder": index, "reach": sheet.reach }));
		}
		Ok((serde_json::json!({ "width": width as u64, "height": height as u64, "renderErrors": [], "summary": { "status": "ok", "transparent": true, "worldReach": reaches } }), sheet.rows))
	}
}
