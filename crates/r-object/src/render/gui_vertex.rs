//! The placement and atlas coordinates produced by GUI and consumed by the GUI pass.

use bytemuck::{Pod, Zeroable};

#[repr(C)]
#[derive(Clone, Copy, Debug, Default, Pod, Zeroable)]
#[doc(hidden)]
pub struct GuiVertex {
	#[doc(hidden)]
	pub position: [f32; 3],
	#[doc(hidden)]
	pub uv: [f32; 2],
	#[doc(hidden)]
	pub normal: [f32; 3],
	/// x LightInfluence, y Brightness, z overlay transparency (a name tag's fade), w how its letters are read (gui.wgsl
	/// `gui_letters`: 1 on an opaque panel, 2 on nothing, 0 with the rest of the image, 3 from its distance field with its outline as
	/// much further out as it is over 3)
	#[doc(hidden)]
	pub params: [f32; 4],
	/// The colour and opacity of a letter drawn from its distance field, or of one draw of a name over a head ([`name_quads`]).
	#[doc(hidden)]
	pub letter: [f32; 4],
	/// Where a billboard's letter starts in the view's pixels (x, y) and in the sheet of letters (z, w: 0 to 1), and how much of the
	/// sheet a pixel of the view goes on by (`step`): its texels are read there and not at `uv`, which the card works out from corners in
	/// the world. 0: at `uv` ([`Placed`]).
	#[doc(hidden)]
	pub start: [f32; 4],
	#[doc(hidden)]
	pub step: [f32; 2],
}

impl GuiVertex {
	const ATTRIBUTES: [wgpu::VertexAttribute; 7] = wgpu::vertex_attr_array![0 => Float32x3, 1 => Float32x2, 2 => Float32x3, 3 => Float32x4, 4 => Float32x4, 5 => Float32x4, 6 => Float32x2];

	pub fn layout() -> wgpu::VertexBufferLayout<'static> {
		wgpu::VertexBufferLayout { array_stride: std::mem::size_of::<GuiVertex>() as u64, step_mode: wgpu::VertexStepMode::Vertex, attributes: &Self::ATTRIBUTES }
	}
}
