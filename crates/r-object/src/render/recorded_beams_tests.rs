// parity-page: doc-tests area=vfx
//! Beams against recordings of Studio 0.751.0.7511587 at graphics quality level 21 that maintainers made with our own automation
//! tool (studio-automation): one test per recorded case, its levels those of the take that agrees best with the others,
//! unrounded, at points fixed before any of them was recorded (recorded_scenes.rs draws each scene and says how a point is read).
//! A point where the takes themselves differ by more than 2 decides nothing, and its case is left out. Written by a script from
//! the recordings: change the scene or its points, never a level.

use super::recorded_scenes::Shot;

static BEAMS: Shot = Shot::new("audit-beams", [0.0, 33.29, 39.673], [0.0, 0.0, 0.0], 50.0);

/// Decides "Beam.Segments 1, CurveSize0 4". Points: the beam, -3 studs along; the beam, -1 studs along; the beam, 1 studs
/// along; the beam, 3 studs along; the floor before it. Recording: 3d-draw/audit-beams/2026-12-18-144153-83c199.
#[test]
#[ignore = "known failing: 1 of 5 differ: [1136, 673]: [33.0, 33.0, 40.6], Studio [30.9375, 30.9375, 38.9375]"]
fn beams_beam_segments_1_curvesize0_4() {
	BEAMS.shows(&[
		([1052, 572], [157.0, 101.0, 40.0]),
		([1111, 572], [156.0, 100.0, 39.0]),
		([1171, 572], [155.875, 99.0, 38.0]),
		([1231, 572], [155.0, 98.0625, 38.0]),
		([1136, 673], [30.9375, 30.9375, 38.9375]),
	]);
}

/// Decides "Beam.Segments 30, CurveSize0 4". Points: the beam, -3 studs along; the beam, -1 studs along; the beam, 1 studs
/// along; the beam, 3 studs along; the floor before it. Recording: 3d-draw/audit-beams/2026-12-18-144153-83c199.
#[test]
fn beams_beam_segments_30_curvesize0_4() {
	BEAMS.shows(&[
		([1350, 572], [154.0, 97.0, 36.0]),
		([1410, 572], [153.0, 95.9375, 36.0]),
		([1470, 572], [153.0, 95.0, 35.0]),
		([1530, 572], [152.0, 95.0, 35.0]),
		([1440, 673], [22.9375, 22.9375, 31.0]),
	]);
}

/// Decides "Beam.Width0 0, Width1 3". Points: the beam, 1 studs along; the beam, 2 studs along; the beam, 3 studs along; the
/// floor before it; beside its narrow end. Recording: 3d-draw/audit-beams/2026-12-18-144153-83c199.
#[test]
fn beams_beam_width0_0_width1_3() {
	BEAMS.shows(&[
		([1769, 572], [151.0, 93.0, 34.0]),
		([1798, 572], [151.0, 93.0, 34.0]),
		([1828, 572], [151.0, 93.0, 34.0]),
		([1744, 673], [19.0, 19.0, 27.625]),
		([1651, 582], [19.0, 19.0, 28.0]),
	]);
}

/// Decides "Beam.Brightness 1, LightEmission 1". Points: the beam, -3 studs along; the beam, -1 studs along; the beam, 1 studs
/// along; the beam, 3 studs along; the floor before it. Recording: 3d-draw/audit-beams/2026-12-18-144153-83c199.
#[test]
#[ignore = "known failing: 1 of 5 differ: [993, 757]: [188.0, 145.0, 90.0], Studio [186.625, 142.625, 87.625]"]
fn beams_beam_brightness_1_lightemission_1() {
	BEAMS.shows(&[
		([993, 757], [186.625, 142.625, 87.625]),
		([1062, 757], [184.9375, 139.9375, 84.0]),
		([1130, 757], [182.6875, 136.6875, 81.0625]),
		([1199, 757], [180.8125, 133.8125, 78.0]),
		([1089, 878], [41.75, 41.75, 49.0]),
	]);
}

/// Decides "Beam.Brightness 5, LightEmission 1". Points: the beam, -3 studs along; the beam, -1 studs along; the beam, 1 studs
/// along; the beam, 3 studs along; the floor before it. Recording: 3d-draw/audit-beams/2026-12-18-144153-83c199.
#[test]
fn beams_beam_brightness_5_lightemission_1() {
	BEAMS.shows(&[
		([1337, 757], [236.0, 210.6875, 122.0]),
		([1406, 757], [236.0, 210.0, 120.5625]),
		([1474, 757], [235.0, 209.0, 119.0]),
		([1543, 757], [235.0, 208.0, 117.0]),
		([1440, 878], [26.0, 26.0, 35.0]),
	]);
}

/// Decides "Beam.LightInfluence 0". Points: the beam, -3 studs along; the beam, -1 studs along; the beam, 1 studs along; the
/// beam, 3 studs along; the floor before it. Recording: 3d-draw/audit-beams/2026-12-18-144153-83c199.
#[test]
fn beams_beam_lightinfluence_0() {
	BEAMS.shows(&[
		([1681, 757], [152.0, 95.0, 35.0]),
		([1750, 757], [152.0, 94.0, 34.75]),
		([1818, 757], [151.0, 93.0, 34.0]),
		([1887, 757], [151.0, 93.0, 34.0]),
		([1791, 878], [20.0, 20.0, 28.375]),
	]);
}

/// Decides "Beam.LightInfluence 1". Points: the beam, -3 studs along; the beam, -1 studs along; the beam, 1 studs along; the
/// beam, 3 studs along; the floor before it. Recording: 3d-draw/audit-beams/2026-12-18-144153-83c199.
#[test]
fn beams_beam_lightinfluence_1() {
	BEAMS.shows(&[
		([913, 1008], [183.0, 130.0625, 60.0]),
		([994, 1008], [181.0, 127.0, 56.9375]),
		([1075, 1008], [179.0, 124.0, 54.0]),
		([1156, 1008], [177.0, 121.0, 50.5]),
		([1025, 1157], [65.875, 65.875, 72.0]),
	]);
}

/// Decides "Beam.ZOffset 1 over a second beam". Points: the beam, -3 studs along; the beam, -1 studs along; the beam, 1 studs
/// along; the beam, 3 studs along; the floor before it. Recording: 3d-draw/audit-beams/2026-12-18-144153-83c199.
#[test]
fn beams_beam_zoffset_1_over_a_second_beam() {
	BEAMS.shows(&[
		([1318, 1008], [145.0, 85.8125, 106.0]),
		([1399, 1008], [144.0, 84.0, 105.1875]),
		([1481, 1008], [143.0, 83.8125, 104.0]),
		([1562, 1008], [142.0625, 82.0625, 104.0]),
		([1440, 1157], [33.0, 33.0, 41.0]),
	]);
}

/// Decides "Beam.Enabled false". Points: the beam, -3 studs along; the beam, -1 studs along; the beam, 1 studs along; the
/// beam, 3 studs along; the floor before it. Recording: 3d-draw/audit-beams/2026-12-18-144153-83c199.
#[test]
fn beams_beam_enabled_false() {
	BEAMS.shows(&[
		([1724, 1008], [21.9375, 21.9375, 30.1875]),
		([1805, 1008], [21.0, 21.0, 29.0]),
		([1886, 1008], [19.9375, 19.9375, 28.0625]),
		([1967, 1008], [19.0, 19.0, 27.5625]),
		([1855, 1157], [21.0, 21.0, 29.6875]),
	]);
}
