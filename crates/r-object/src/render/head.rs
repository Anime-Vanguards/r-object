use crate::scene::{Geometry, Part};
use super::materials;

/// The material a character's classic Head, a Part under a SpecialMesh of MeshType Head or FileMesh, R15 or R6, is drawn as, and a
/// textured FileMesh of Glass on a part alone, no pane either (studio-automation parity-inbox-134 "sheets": at Transparency 0.5 the
/// two look alike and a sheet behind covers both); None for any other part. Opaque, and at any Transparency under a FileMesh's TextureId, it shines as its own Material does without that
/// Material's maps, as a textured FileMesh on a part alone does. Neon is lit there, as Plastic, and Glass neither bends nor tints what is
/// behind it ([`materials::HEAD_GLASS`]). See-through without a texture it draws as SmoothPlastic in every Material, ForceField too, from
/// Transparency 0.001 on; a Glass one keeps Glass's place in the order there (`DrawItem::with_glass`). Studio 0.751.0.7511605, studio-public-api head-material: 43 materials at 0 on R15 and R6 heads and
/// nine at 0.5, whole heads with the sun's highlight in view, two Edit sessions and a play test's client.
/// Its Decals shine by the part's own Material either way ([`materials::decal_shine`]).
#[doc(hidden)]
pub fn classic_head_material(part: &Part) -> Option<u32> {
	use crate::scene::extract::mesh_type::{FILE_MESH, HEAD};
	let Geometry::Special { mesh_type: kind @ (FILE_MESH | HEAD), .. } = part.geometry else {
		return None;
	};
	if part.body_part.is_none() {
		return (kind == FILE_MESH && part.material == materials::GLASS && part.texture.is_some() && part.surface_appearance.is_none()).then_some(materials::GLASS);
	}
	if part.path.rsplit('.').next() != Some("Head") {
		return None;
	}
	let shown = part.transparency <= 0.0 || (kind == FILE_MESH && part.texture.is_some());
	Some(match part.material {
		_ if !shown => materials::SMOOTH_PLASTIC,
		materials::NEON => materials::PLASTIC,
		material => material,
	})
}
