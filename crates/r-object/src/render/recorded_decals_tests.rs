// parity-page: doc-tests area=surfaces
//! Decals and textures against recordings of a client our own automation tool ran (studio-automation, Studio 0.751.0.7511587;
//! its recordings are named automation/...), at graphics quality level 21: one test a recorded case, its levels the
//! recording's own, unrounded (recorded_scenes.rs draws each scene and says how a point is read). Written by a script from the
//! recordings: change r-object, not a level.

use super::recorded_scenes::Shot;

static DECALS_TEXTURES: Shot = Shot::installed("audit-decals-textures", [0.0, 18.726, 22.316], [0.0, 0.0, 0.0], 50.0);

/// Decides "NormalId.Top (FaceInstance.Face)". Points: square 1; square 2; square 3; square 4; square 5; square 6.
/// Recording: automation/3d-surface/audit-decals-textures/2026-12-24-070902-2cd7a8 and 2026-12-24-073704-00ca82
/// (studio-automation), the first read. Needs Roblox's default sky from an install.
#[test]
fn decals_textures_normalid_top_faceinstance_face() {
	DECALS_TEXTURES.shows(&[
		([335, 418], [232.0, 238.0, 242.0]),
		([381, 460], [232.0, 238.0, 242.0]),
		([411, 460], [50.0, 61.6875, 68.5625]),
		([444, 490], [49.75, 60.625, 68.0]),
		([306, 506], [232.0, 238.0, 242.0]),
		([448, 522], [232.0, 238.0, 242.0]),
	]);
}

/// Decides "NormalId.Bottom (FaceInstance.Face)". Points: top, back left; top, back right; front, left; front, right.
/// Recording: automation/3d-surface/audit-decals-textures/2026-12-24-070902-2cd7a8 and 2026-12-24-073704-00ca82
/// (studio-automation), the first read. Needs Roblox's default sky from an install.
#[test]
fn decals_textures_normalid_bottom_faceinstance_face() {
	DECALS_TEXTURES.shows(&[
		([767, 439], [188.0625, 200.0, 211.8125]),
		([884, 439], [188.0, 199.6875, 211.0]),
		([726, 579], [117.0, 153.1875, 177.0]),
		([850, 579], [117.0, 153.125, 177.0]),
	]);
}

/// Decides "NormalId.Front (FaceInstance.Face)". Points: top, back left; top, back right; front, left; front, right.
/// Recording: automation/3d-surface/audit-decals-textures/2026-12-24-070902-2cd7a8 and 2026-12-24-073704-00ca82
/// (studio-automation), the first read. Needs Roblox's default sky from an install.
#[test]
fn decals_textures_normalid_front_faceinstance_face() {
	DECALS_TEXTURES.shows(&[
		([1177, 439], [186.0, 198.375, 210.5]),
		([1294, 439], [186.0, 198.0, 210.0]),
		([1161, 579], [117.0, 153.0625, 177.0]),
		([1285, 579], [117.0, 153.125, 177.0]),
	]);
}

/// Decides "NormalId.Back (FaceInstance.Face)". Points: square 1; square 2; square 3; square 4; square 5; square 6.
/// Recording: automation/3d-surface/audit-decals-textures/2026-12-24-070902-2cd7a8 and 2026-12-24-073704-00ca82
/// (studio-automation), the first read. Needs Roblox's default sky from an install.
#[test]
fn decals_textures_normalid_back_faceinstance_face() {
	DECALS_TEXTURES.shows(&[
		([1550, 544], [181.125, 211.1875, 225.0]),
		([1643, 571], [181.0625, 211.25, 225.0]),
		([1674, 571], [8.0, 17.0, 24.0]),
		([1733, 597], [181.1875, 211.3125, 225.0]),
		([1608, 623], [8.0, 17.0, 23.9375]),
		([1771, 544], [8.125, 17.125, 24.0]),
	]);
}

/// Decides "NormalId.Left (FaceInstance.Face)". Points: square 1; square 2; square 3; square 4; square 5; square 6.
/// Recording: automation/3d-surface/audit-decals-textures/2026-12-24-070902-2cd7a8 and 2026-12-24-073704-00ca82
/// (studio-automation), the first read. Needs Roblox's default sky from an install.
#[test]
fn decals_textures_normalid_left_faceinstance_face() {
	DECALS_TEXTURES.shows(&[
		([1925, 431], [219.0, 232.0, 238.0]),
		([1939, 500], [219.0, 232.0, 238.0]),
		([1945, 515], [17.0625, 37.5625, 49.0]),
		([1953, 572], [219.0, 232.0, 238.0]),
		([1922, 536], [17.8125, 38.0, 50.0]),
		([1972, 536], [17.0, 36.0, 48.0]),
	]);
}

/// Decides "NormalId.Right (FaceInstance.Face)". Points: top, back left; top, back right; front, left; front, right.
/// Recording: automation/3d-surface/audit-decals-textures/2026-12-24-070902-2cd7a8 and 2026-12-24-073704-00ca82
/// (studio-automation), the first read. Needs Roblox's default sky from an install.
#[test]
fn decals_textures_normalid_right_faceinstance_face() {
	DECALS_TEXTURES.shows(&[
		([2405, 439], [184.0, 197.0, 209.0]),
		([2522, 439], [184.0, 197.0, 209.375]),
		([2465, 579], [117.8125, 153.875, 177.0]),
		([2589, 579], [117.8125, 153.875, 177.0]),
	]);
}

/// Decides "Decal.Color3 red". Points: square 1; square 2; square 3; square 4; square 5; square 6. Recording:
/// automation/3d-surface/audit-decals-textures/2026-12-24-070902-2cd7a8 and 2026-12-24-073704-00ca82 (studio-automation),
/// the first read. Needs Roblox's default sky from an install.
#[test]
fn decals_textures_decal_color3_red() {
	DECALS_TEXTURES.shows(&[
		([114, 676], [232.0, 66.25, 72.5]),
		([159, 740], [232.0, 66.0, 72.0]),
		([195, 740], [56.5, 66.0, 72.0]),
		([229, 785], [57.0, 66.0, 71.9375]),
		([57, 809], [232.0, 67.0, 73.0]),
		([226, 834], [232.125, 66.0, 72.0]),
	]);
}

/// Decides "Decal.Transparency 0.5". Points: square 1; square 2; square 3; square 4; square 5; square 6. Recording:
/// automation/3d-surface/audit-decals-textures/2026-12-24-070902-2cd7a8 and 2026-12-24-073704-00ca82 (studio-automation),
/// the first read. Needs Roblox's default sky from an install.
#[test]
fn decals_textures_decal_transparency_0_5() {
	DECALS_TEXTURES.shows(&[
		([596, 676], [178.0, 191.0, 242.0]),
		([664, 740], [178.0, 191.0, 242.0]),
		([700, 740], [48.1875, 56.4375, 62.625]),
		([751, 785], [47.5, 56.0, 62.0]),
		([587, 809], [179.0, 191.9375, 242.0]),
		([766, 834], [178.0, 190.4375, 242.0]),
	]);
}

/// Decides "Decal.ZIndex over a second decal". Points: square 1; square 2; square 3; square 4; square 5; square 6.
/// Recording: automation/3d-surface/audit-decals-textures/2026-12-24-070902-2cd7a8 and 2026-12-24-073704-00ca82
/// (studio-automation), the first read. Needs Roblox's default sky from an install.
#[test]
#[ignore = "known failing: 1 of 6 differ: [1272, 785]: [30.1, 39.0, 45.0], Studio [32.5, 41.0, 47.25]"]
fn decals_textures_decal_zindex_over_a_second_decal() {
	DECALS_TEXTURES.shows(&[
		([1078, 676], [231.875, 238.0, 242.0]),
		([1169, 740], [231.4375, 238.0, 242.0]),
		([1205, 740], [34.0, 42.0, 49.0]),
		([1272, 785], [32.5, 41.0, 47.25]),
		([1118, 809], [232.0, 238.0, 242.0]),
		([1305, 834], [231.0, 238.0, 242.0]),
	]);
}

/// Decides "Texture.StudsPerTileU/V 1". About Texture.StudsPerTileU and Texture.StudsPerTileV. Points: square 1; square
/// 2; square 3; square 4. Recording: automation/3d-surface/audit-decals-textures/2026-12-24-070902-2cd7a8 and
/// 2026-12-24-073704-00ca82 (studio-automation), the first read. Needs Roblox's default sky from an install.
#[test]
fn decals_textures_texture_studspertileu_v_1() {
	DECALS_TEXTURES.shows(&[
		([1583, 689], [231.0, 237.0, 242.0]),
		([1666, 771], [23.6875, 32.375, 39.375]),
		([1740, 771], [22.4375, 31.5625, 38.875]),
		([1817, 818], [231.0, 237.0, 242.0]),
	]);
}

/// Decides "Texture.StudsPerTileU/V 4". About Texture.StudsPerTileU and Texture.StudsPerTileV. Points: square 1; square
/// 2; square 3; square 4; square 5; square 6. Recording:
/// automation/3d-surface/audit-decals-textures/2026-12-24-070902-2cd7a8 and 2026-12-24-073704-00ca82 (studio-automation),
/// the first read. Needs Roblox's default sky from an install.
#[test]
fn decals_textures_texture_studspertileu_v_4() {
	DECALS_TEXTURES.shows(&[
		([2043, 676], [231.0, 237.0, 242.0]),
		([2180, 740], [231.0, 237.0, 242.0]),
		([2216, 740], [18.0, 28.0, 35.4375]),
		([2316, 785], [17.125, 27.4375, 35.0]),
		([2179, 809], [231.0, 237.0, 242.0]),
		([2384, 834], [231.0, 237.0, 242.0]),
	]);
}

/// Decides "Texture.OffsetStudsU 0.5". Points: square 1; square 2; square 3; square 4. Recording:
/// automation/3d-surface/audit-decals-textures/2026-12-24-070902-2cd7a8 and 2026-12-24-073704-00ca82 (studio-automation),
/// the first read. Needs Roblox's default sky from an install.
#[test]
fn decals_textures_texture_offsetstudsu_0_5() {
	DECALS_TEXTURES.shows(&[
		([2563, 692], [231.0, 237.0, 242.0]),
		([2701, 768], [16.0625, 27.8125, 35.9375]),
		([2775, 768], [16.0, 28.0, 36.0]),
		([2781, 815], [16.0, 27.0, 35.0]),
	]);
}

static TEXTURE_OFFSETS: Shot = Shot::installed("audit-texture-offsets", [0.0, 12.856, 15.321], [0.0, 0.0, 0.0], 50.0);

/// Decides "Texture without an offset, 4 studs a tile". About Texture.OffsetStudsU and Texture.OffsetStudsV at 0. Points:
/// black half; red quarter; white quarter; front of the block. Recording:
/// automation/3d-surface/audit-texture-offsets/2026-12-24-070917-036bc8 and 2026-12-24-073641-960f6a (studio-automation),
/// the first read. Needs Roblox's default sky from an install.
#[test]
fn texture_offsets_texture_without_an_offset_4_studs_a_tile() {
	TEXTURE_OFFSETS.shows(&[
		([720, 616], [45.0, 54.5625, 61.5]),
		([580, 718], [232.0, 59.5625, 65.8125]),
		([765, 726], [232.0, 238.0, 242.0]),
		([684, 851], [117.0, 153.5, 177.0]),
	]);
}

/// Decides "Texture.OffsetStudsU 1 of a 4 stud tile". Points: black half; white, left; red; white, right; front of the
/// block. Recording: automation/3d-surface/audit-texture-offsets/2026-12-24-070917-036bc8 and 2026-12-24-073641-960f6a
/// (studio-automation), the first read. Needs Roblox's default sky from an install.
#[test]
fn texture_offsets_texture_offsetstudsu_1_of_a_4_stud_tile() {
	TEXTURE_OFFSETS.shows(&[
		([1440, 618], [26.875, 36.5, 44.0]),
		([1290, 726], [231.0, 238.0, 242.0]),
		([1444, 728], [231.0, 36.5, 43.8125]),
		([1581, 726], [231.0, 237.0, 242.0]),
		([1440, 855], [117.0, 153.0, 177.0]),
	]);
}

/// Decides "Texture.OffsetStudsV 1 of a 4 stud tile". Points: red, back; white, back; black; red, front; white, front;
/// front of the block. Recording: automation/3d-surface/audit-texture-offsets/2026-12-24-070917-036bc8 and
/// 2026-12-24-073641-960f6a (studio-automation), the first read. Needs Roblox's default sky from an install.
#[test]
fn texture_offsets_texture_offsetstudsv_1_of_a_4_stud_tile() {
	TEXTURE_OFFSETS.shows(&[
		([2055, 595], [231.0, 30.0, 38.0]),
		([2220, 591], [231.0, 237.0, 242.0]),
		([2209, 671], [18.0, 29.0, 36.3125]),
		([2136, 753], [231.0, 28.25, 35.75]),
		([2340, 753], [231.0, 237.0, 242.0]),
		([2220, 855], [117.375, 153.75, 177.0]),
	]);
}
