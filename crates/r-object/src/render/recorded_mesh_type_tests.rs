// parity-page: measured-rules group="MeshType of a SpecialMesh whose MeshId changes"
//! What a SpecialMesh with a MeshId and a stored MeshType shows as it stands, once its MeshId is emptied and once it is set again, in a
//! Roblox client (studio-automation special-mesh-types, 2026-12-28, two takes from separate sessions that are alike to the pixel, Studio
//! 0.751.0.7511587, graphics quality level 21). 24 meshes of MeshType FileMesh, Sphere, Brick and Head, a place file's on the left and a
//! script's on the right, all with a head's mesh file and a Scale of 1.5 on parts of 1.4 studs.
//!
//! A file's mesh with a MeshId is a FileMesh in the client whatever MeshType the file keeps, because the client has it from its server; a
//! script's keeps the MeshType written after its MeshId and shows that shape, not its file. Emptying the MeshId makes any of them a FileMesh
//! without one, a cube of its Scale, and setting it again leaves it a FileMesh. The scene here holds the values the client read.

use super::recorded_scenes::Shot;
use crate::scene::playback::Playback;

static STATES: Shot = Shot::installed_at("special-mesh-types", [0.0, 500.0, 19.0], [0.0, 500.0, 0.0], 40.0, (1500, 1000), 21).with_playback(writes);

/// The writes the client's meshes heard: every "emptied" and "again" loses its MeshId, a FileMesh from then on, and "again" gets it back.
fn writes() -> Playback {
	let mut actions = Vec::new();
	for from in ["file", "script"] {
		for kind in ["FileMesh", "Sphere", "Brick", "Head"] {
			let mesh = |state: &str| format!("Workspace.Cases.{from}-{kind}-{state}.Mesh");
			for state in ["emptied", "again"] {
				actions.push(serde_json::json!({ "at": 0.1, "target": mesh(state), "set": { "MeshType": 5, "MeshContent": "" } }));
			}
			actions.push(serde_json::json!({ "at": 0.2, "target": mesh("again"), "set": { "MeshContent": "rbxasset://avatar/heads/head.mesh" } }));
		}
	}
	serde_json::from_value(serde_json::json!({ "time": 0.3, "actions": actions })).unwrap()
}

/// Each mesh at its middle and at the points beside it that tell its shape from the other four. Needs Roblox's default sky from an install.
#[test]
fn a_special_mesh_whose_mesh_id_changes_shows_the_shape_the_client_shows() {
	STATES.shows(&[
		// file, FileMesh, set: the mesh
		([218, 174], [200.0, 159.4375, 99.0]),
		([130, 139], [0.0, 0.0, 0.0]),
		// file, FileMesh, emptied: a cube
		([430, 174], [200.0, 159.4375, 99.0]),
		([404, 97], [0.0, 0.0, 0.0]),
		([362, 112], [200.0, 159.4375, 99.0]),
		// file, FileMesh, again: the mesh
		([643, 174], [200.0, 159.5, 99.0]),
		([582, 106], [0.0, 0.0, 0.0]),
		([570, 145], [0.0, 0.0, 0.0]),
		// script, FileMesh, set: the mesh
		([856, 174], [200.0, 159.5, 99.0]),
		([916, 106], [0.0, 0.0, 0.0]),
		([787, 148], [0.0, 0.0, 0.0]),
		// script, FileMesh, emptied: a cube
		([1069, 174], [200.0, 159.5625, 99.0]),
		([1067, 97], [0.0, 0.0, 0.0]),
		([1133, 112], [200.0, 159.5, 99.0]),
		// script, FileMesh, again: the mesh
		([1281, 174], [200.0, 159.5625, 99.0]),
		([1371, 142], [0.0, 0.0, 0.0]),
		// file, Sphere, set: the mesh
		([218, 391], [200.0, 159.5, 99.0]),
		([130, 362], [0.0, 0.0, 0.0]),
		// file, Sphere, emptied: a cube
		([430, 391], [200.0, 159.5625, 99.0]),
		([392, 323], [0.0, 0.0, 0.0]),
		// file, Sphere, again: the mesh
		([643, 391], [200.0, 159.5625, 99.0]),
		([630, 317], [0.0, 0.0, 0.0]),
		([618, 329], [200.0, 159.5, 99.0]),
		// script, Sphere, set: a sphere
		([856, 391], [200.0, 159.5625, 99.0]),
		([919, 332], [0.0, 0.0, 0.0]),
		([850, 323], [200.0, 159.5, 99.0]),
		// script, Sphere, emptied: a cube
		([1069, 391], [200.0, 159.5, 99.0]),
		([1055, 323], [0.0, 0.0, 0.0]),
		// script, Sphere, again: the mesh
		([1281, 391], [200.0, 159.5, 99.0]),
		([1371, 365], [0.0, 0.0, 0.0]),
		// file, Brick, set: the mesh
		([218, 608], [200.0, 159.5, 99.0]),
		([130, 585], [0.0, 0.0, 0.0]),
		// file, Brick, emptied: a cube
		([430, 608], [200.0, 159.4375, 99.0]),
		([389, 543], [0.0, 0.0, 0.0]),
		// file, Brick, again: the mesh
		([643, 608], [200.0, 159.5, 99.0]),
		([627, 534], [0.0, 0.0, 0.0]),
		([612, 549], [200.0, 159.5, 99.0]),
		// script, Brick, set: a brick
		([856, 608], [200.0, 159.5625, 99.0]),
		([787, 537], [200.0, 159.5625, 99.0]),
		// script, Brick, emptied: a cube
		([1069, 608], [200.0, 159.5625, 99.0]),
		([1037, 543], [0.0, 0.0, 0.0]),
		// script, Brick, again: the mesh
		([1281, 608], [200.0, 159.5625, 99.0]),
		([1371, 585], [0.0, 0.0, 0.0]),
		// file, Head, set: the mesh
		([218, 825], [200.0, 159.5625, 99.0]),
		([130, 805], [0.0, 0.0, 0.0]),
		// file, Head, emptied: a cube
		([430, 825], [200.0, 159.5625, 99.0]),
		([416, 754], [0.0, 0.0, 0.0]),
		// file, Head, again: the mesh
		([643, 825], [200.0, 159.4375, 99.0]),
		([570, 799], [0.0, 0.0, 0.0]),
		([633, 760], [200.0, 159.5625, 99.0]),
		// script, Head, set: a head
		([856, 825], [200.0, 159.5, 99.0]),
		([850, 751], [200.0, 159.5625, 99.0]),
		([784, 736], [0.0, 0.0, 0.0]),
		// script, Head, emptied: a cube
		([1069, 825], [200.0, 159.5, 99.0]),
		([1049, 754], [0.0, 0.0, 0.0]),
		// script, Head, again: the mesh
		([1281, 825], [200.0, 159.5, 99.0]),
		([1371, 808], [0.0, 0.0, 0.0]),
	]);
}
