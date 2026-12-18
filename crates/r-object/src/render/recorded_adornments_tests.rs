// parity-page: doc-tests area=adornments
//! Highlight, selection and handle adornments against recordings of Studio 0.751.0.7511587 at graphics quality level 21 that maintainers made with our own automation
//! tool (studio-automation): one test per recorded case, its levels those of the take that agrees best with the others,
//! unrounded, at points fixed before any of them was recorded (recorded_scenes.rs draws each scene and says how a point is read).
//! A point where the takes themselves differ by more than 2 decides nothing, and its case is left out. Written by a script from
//! the recordings: change the scene or its points, never a level.

use super::recorded_scenes::Shot;

static HIGHLIGHT: Shot = Shot::new("audit-highlight", [0.0, 22.193, 26.449], [0.0, 0.0, 0.0], 50.0);

/// Decides "HighlightDepthMode.AlwaysOnTop behind a wall". Points: top of the part; through the wall, left; through the wall,
/// right; the wall alone. Recording: 3d-draw/audit-highlight/2026-12-18-144153-295adc.
#[test]
fn highlight_highlightdepthmode_alwaysontop_behind_a_wall() {
	HIGHLIGHT.shows(&[
		([740, 534], [217.0, 89.0, 90.0]),
		([687, 613], [140.0, 13.75, 16.8125]),
		([767, 660], [140.0, 13.6875, 16.75]),
		([860, 687], [25.625, 26.625, 33.875]),
	]);
}

/// Decides "HighlightDepthMode.Occluded behind a wall". Points: top of the part; front beside the wall; the wall over the
/// part; the wall alone. Recording: 3d-draw/audit-highlight/2026-12-18-144153-295adc.
#[test]
fn highlight_highlightdepthmode_occluded_behind_a_wall() {
	HIGHLIGHT.shows(&[
		([1193, 534], [215.0, 87.0, 88.375]),
		([1134, 648], [161.0, 33.0, 34.0]),
		([1240, 627], [25.625, 26.6875, 33.875]),
		([1320, 693], [25.625, 26.625, 33.875]),
	]);
}

/// Decides "Highlight.FillColor blue". Points: top of the part; front beside the wall; through the wall; the wall alone.
/// Recording: 3d-draw/audit-highlight/2026-12-18-144153-295adc.
#[test]
fn highlight_highlight_fillcolor_blue() {
	HIGHLIGHT.shows(&[
		([1673, 534], [87.0, 86.875, 215.0]),
		([1623, 640], [35.0, 35.0, 163.625]),
		([1707, 640], [13.0, 13.6875, 144.0]),
		([1813, 640], [25.6875, 26.75, 33.875]),
	]);
}

/// Decides "Highlight.FillTransparency 0". Points: top of the part; front beside the wall; through the wall; the wall alone.
/// Recording: 3d-draw/audit-highlight/2026-12-18-144153-295adc.
#[test]
fn highlight_highlight_filltransparency_0() {
	HIGHLIGHT.shows(&[
		([2133, 540], [255.0, 0.0, 0.0]),
		([2093, 640], [255.0, 0.0, 0.0]),
		([2200, 640], [255.0, 0.0, 0.0]),
		([2293, 640], [25.6875, 26.6875, 33.8125]),
	]);
}

/// Decides "Highlight.FillTransparency 0.8". Points: top of the part; right side; through the wall; the wall alone. Recording:
/// 3d-draw/audit-highlight/2026-12-18-144153-295adc.
#[test]
fn highlight_highlight_filltransparency_0_8() {
	HIGHLIGHT.shows(&[
		([533, 847], [201.0, 149.0, 151.0]),
		([643, 873], [107.5, 56.0, 57.5]),
		([560, 1000], [71.5625, 21.625, 26.75]),
		([693, 1081], [25.5625, 26.625, 33.6875]),
	]);
}

/// Decides "Highlight.OutlineColor green". Points: top of the part; front beside the wall; through the wall; the wall alone;
/// outline, top edge; outline, bottom edge. Recording: 3d-draw/audit-highlight/2026-12-18-144153-295adc.
#[test]
fn highlight_highlight_outlinecolor_green() {
	HIGHLIGHT.shows(&[
		([1147, 844], [217.0, 89.0, 90.0]),
		([1057, 1013], [161.125, 33.125, 34.125]),
		([1160, 1000], [140.0, 13.5625, 16.625]),
		([1293, 1009], [25.5625, 26.5625, 33.8125]),
		([1149, 808], [79.0, 175.125, 51.75]),
		([1147, 1056], [41.375, 137.5, 12.5625]),
	]);
}

/// Decides "Highlight.OutlineTransparency 0.5". Points: top of the part; front beside the wall; through the wall; the wall
/// alone; outline, top edge; outline, bottom edge. Recording: 3d-draw/audit-highlight/2026-12-18-144153-295adc.
#[test]
fn highlight_highlight_outlinetransparency_0_5() {
	HIGHLIGHT.shows(&[
		([1731, 846], [215.0, 87.0, 88.0]),
		([1671, 1000], [163.0, 35.0, 36.0]),
		([1787, 1000], [140.0, 13.5625, 16.8125]),
		([1920, 1013], [25.5625, 26.5625, 33.75]),
		([1731, 808], [181.5625, 149.875, 155.125]),
		([1733, 1056], [111.4375, 80.6875, 84.6875]),
	]);
}

/// Decides "Highlight at defaults". Points: top of the part; left side; front beside the wall; through the wall; the wall
/// alone. Recording: 3d-draw/audit-highlight/2026-12-18-144153-295adc.
#[test]
fn highlight_highlight_at_defaults() {
	HIGHLIGHT.shows(&[
		([2307, 844], [214.0, 86.25, 88.0]),
		([2227, 960], [199.0, 71.0, 73.0]),
		([2280, 1013], [163.0, 35.0, 36.0]),
		([2413, 1000], [140.0, 13.6875, 16.875]),
		([2553, 1011], [25.5625, 26.625, 33.8125]),
	]);
}

static ADORNMENTS: Shot = Shot::new("audit-adornments", [0.0, 35.509, 42.318], [0.0, 0.0, 0.0], 50.0);

/// Decides "SelectionBox.LineThickness 0.05". Points: the block's top; the block's front; the line along the top's front edge;
/// the line down the front's edge; the line along the front's bottom. Recording:
/// 3d-draw/audit-adornments/2026-12-18-144153-efd1e4.
#[test]
#[ignore = "known failing: 1 of 5 differ: [891, 624]: [66.8, 83.2, 114.4], Studio [62.4375, 74.6875, 111.1875]"]
fn adornments_selectionbox_linethickness_0_05() {
	ADORNMENTS.shows(&[
		([884, 532], [177.6875, 177.0, 179.0]),
		([883, 590], [74.0625, 70.6875, 72.0]),
		([874, 554], [5.25, 99.0, 169.9375]),
		([924, 590], [12.6875, 97.1875, 163.125]),
		([891, 624], [62.4375, 74.6875, 111.1875]),
	]);
}

/// Decides "SelectionBox.LineThickness 0.3". Points: the block's top; the block's front; the line along the top's front edge;
/// the line down the front's edge; the line along the front's bottom. Recording:
/// 3d-draw/audit-adornments/2026-12-18-144153-efd1e4.
#[test]
fn adornments_selectionbox_linethickness_0_3() {
	ADORNMENTS.shows(&[
		([1107, 532], [176.0625, 175.0625, 178.0]),
		([1106, 590], [70.5625, 70.0, 72.0]),
		([1100, 554], [2.0, 101.0, 175.0]),
		([1147, 590], [2.0, 101.0, 175.0]),
		([1110, 624], [2.0, 101.0, 175.0]),
	]);
}

/// Decides "SelectionBox.SurfaceTransparency 0.5". Points: the block's top; the block's front; the line along the top's front
/// edge; the line down the front's edge; the line along the front's bottom. Recording:
/// 3d-draw/audit-adornments/2026-12-18-144153-efd1e4.
#[test]
#[ignore = "known failing: 3 of 5 differ: [1329, 590]: [125.8, 65.6, 173.0], Studio [124.0, 45.8125, 173.0]; [1370, 590]: [27.0, 105.1, 175.0], Studio [25.5625, 103.0, 175.0]; [1330, 624]: [247.1, 219.2, 151.7], Studio [246.75, 188.6875, 150.9375]"]
fn adornments_selectionbox_surfacetransparency_0_5() {
	ADORNMENTS.shows(&[
		([1329, 532], [81.0, 79.0, 205.0]),
		([1329, 590], [124.0, 45.8125, 173.0]),
		([1327, 554], [14.8125, 102.0, 175.0]),
		([1370, 590], [25.5625, 103.0, 175.0]),
		([1330, 624], [246.75, 188.6875, 150.9375]),
	]);
}

/// Decides "SelectionSphere". Points: the block's top; the block's front; over the top's back edge; right of the block; left
/// of the block. Recording: 3d-draw/audit-adornments/2026-12-18-144153-efd1e4.
#[test]
#[ignore = "known failing: 2 of 5 differ: [1551, 532]: [174.0, 173.0, 175.0], Studio [9.0, 202.0, 243.0]; [1551, 590]: [70.0, 70.0, 72.0], Studio [9.0, 202.0, 243.0]"]
fn adornments_selectionsphere() {
	ADORNMENTS.shows(&[
		([1551, 532], [9.0, 202.0, 243.0]),
		([1551, 590], [9.0, 202.0, 243.0]),
		([1550, 506], [91.0, 93.3125, 109.625]),
		([1600, 579], [90.0625, 92.875, 108.25]),
		([1501, 579], [89.875, 92.6875, 107.9375]),
	]);
}

/// Decides "SurfaceSelection on Top". Points: top, back left; top, back right; top, front left; top, front right; front, left;
/// front, right. Recording: 3d-draw/audit-adornments/2026-12-18-144153-efd1e4.
#[test]
#[ignore = "known failing: 6 of 6 differ: [1748, 520]: [3.0, 101.0, 175.0], Studio [174.0625, 173.0625, 176.0]; [1792, 520]: [3.0, 101.0, 175.0], Studio [174.0625, 173.0, 176.0]; [1754, 543]: [5.4, 101.0, 175.0], Studio [175.0, 173.25, 176.0]; [1799, 543]: [8.5, 102.0, 175.0], Studio [175.0, 173.0, 176.0]; [1752, 590]: [94.9,"]
fn adornments_surfaceselection_on_top() {
	ADORNMENTS.shows(&[
		([1748, 520], [174.0625, 173.0625, 176.0]),
		([1792, 520], [174.0625, 173.0, 176.0]),
		([1754, 543], [175.0, 173.25, 176.0]),
		([1799, 543], [175.0, 173.0, 176.0]),
		([1752, 590], [93.9375, 74.125, 72.0]),
		([1797, 590], [128.5, 81.5, 72.0]),
	]);
}

/// Decides "BoxHandleAdornment, AlwaysOnTop false". Points: the block's top; the block's front; its end outside the block; the
/// block's front, over it. Recording: 3d-draw/audit-adornments/2026-12-18-144153-efd1e4.
#[test]
fn adornments_boxhandleadornment_alwaysontop_false() {
	ADORNMENTS.shows(&[
		([1996, 532], [174.0, 173.0, 175.625]),
		([1997, 590], [70.75, 70.0, 72.0]),
		([1941, 581], [223.0, 97.0, 0.0]),
		([2023, 590], [70.6875, 70.0, 72.0]),
	]);
}

/// Decides "BoxHandleAdornment, AlwaysOnTop true". Points: the block's top; the block's front; its end outside the block; the
/// block's front, over it. Recording: 3d-draw/audit-adornments/2026-12-18-144153-efd1e4.
#[test]
#[ignore = "known failing: 3 of 4 differ: [822, 725]: [96.4, 78.6, 72.0], Studio [95.6875, 74.625, 72.0]; [885, 714]: [255.0, 252.0, 1.0], Studio [255.0, 241.375, 0.0]; [850, 725]: [156.0, 105.8, 72.0], Studio [154.0625, 89.0, 72.0]"]
fn adornments_boxhandleadornment_alwaysontop_true() {
	ADORNMENTS.shows(&[
		([824, 660], [185.125, 179.9375, 181.0]),
		([822, 725], [95.6875, 74.625, 72.0]),
		([885, 714], [255.0, 241.375, 0.0]),
		([850, 725], [154.0625, 89.0, 72.0]),
	]);
}

/// Decides "ConeHandleAdornment, AlwaysOnTop false". Points: it over the block, lower; it over the block, middle; the block's
/// front, upper; the block's front, lower. Recording: 3d-draw/audit-adornments/2026-12-18-144153-efd1e4.
#[test]
fn adornments_conehandleadornment_alwaysontop_false() {
	ADORNMENTS.shows(&[
		([1065, 663], [223.0, 97.0, 0.0]),
		([1063, 643], [223.0, 97.0, 0.0]),
		([1066, 707], [70.625, 70.0, 72.0]),
		([1071, 737], [68.625, 67.875, 69.875]),
	]);
}

/// Decides "ConeHandleAdornment, AlwaysOnTop true". Points: it over the block, lower; it over the block, middle; the block's
/// front, upper; the block's front, lower. Recording: 3d-draw/audit-adornments/2026-12-18-144153-efd1e4.
#[test]
#[ignore = "known failing: 4 of 4 differ: [1315, 663]: [255.0, 252.0, 3.0], Studio [255.0, 242.0, 2.0]; [1314, 643]: [255.0, 252.0, 2.1], Studio [255.0, 242.5625, 1.0]; [1315, 707]: [129.5, 92.5, 72.0], Studio [126.8125, 81.375, 72.0]; [1317, 737]: [133.3, 93.7, 71.0], Studio [129.75, 80.125, 69.8125]"]
fn adornments_conehandleadornment_alwaysontop_true() {
	ADORNMENTS.shows(&[
		([1315, 663], [255.0, 242.0, 2.0]),
		([1314, 643], [255.0, 242.5625, 1.0]),
		([1315, 707], [126.8125, 81.375, 72.0]),
		([1317, 737], [129.75, 80.125, 69.8125]),
	]);
}

/// Decides "CylinderHandleAdornment, AlwaysOnTop false". Points: its top end; its side over the block; the block's front,
/// upper; the block's front, lower. Recording: 3d-draw/audit-adornments/2026-12-18-144153-efd1e4.
#[test]
fn adornments_cylinderhandleadornment_alwaysontop_false() {
	ADORNMENTS.shows(&[
		([1564, 647], [223.0, 97.0, 0.0]),
		([1566, 682], [223.0, 97.0, 0.0]),
		([1565, 702], [70.6875, 70.0, 72.0]),
		([1563, 737], [69.625, 68.8125, 70.8125]),
	]);
}

/// Decides "CylinderHandleAdornment, AlwaysOnTop true". Points: its top end; its side over the block; the block's front,
/// upper; the block's front, lower. Recording: 3d-draw/audit-adornments/2026-12-18-144153-efd1e4.
#[test]
#[ignore = "known failing: 4 of 4 differ: [1812, 647]: [255.0, 253.0, 1.0], Studio [255.0, 244.0, 0.0]; [1818, 682]: [255.0, 251.5, 4.0], Studio [255.0, 240.0, 2.0]; [1815, 702]: [200.0, 138.0, 72.0], Studio [199.0, 109.125, 72.6875]; [1809, 737]: [91.8, 76.4, 70.9], Studio [89.125, 72.125, 70.5625]"]
fn adornments_cylinderhandleadornment_alwaysontop_true() {
	ADORNMENTS.shows(&[
		([1812, 647], [255.0, 244.0, 0.0]),
		([1818, 682], [255.0, 240.0, 2.0]),
		([1815, 702], [199.0, 109.125, 72.6875]),
		([1809, 737], [89.125, 72.125, 70.5625]),
	]);
}

/// Decides "SphereHandleAdornment, AlwaysOnTop false". Points: its cap over the top; its cap before the front; the block's top
/// corner; the block's front corner. Recording: 3d-draw/audit-adornments/2026-12-18-144153-efd1e4.
#[test]
fn adornments_spherehandleadornment_alwaysontop_false() {
	ADORNMENTS.shows(&[
		([2063, 659], [223.0, 97.0, 0.0]),
		([2063, 732], [223.0, 97.0, 0.0]),
		([2006, 637], [173.375, 172.3125, 174.875]),
		([2090, 754], [54.5, 54.0, 55.6875]),
	]);
}

/// Decides "SphereHandleAdornment, AlwaysOnTop true". Points: its cap over the top; its cap before the front; the block's top
/// corner; the block's front corner. Recording: 3d-draw/audit-adornments/2026-12-18-144153-efd1e4.
#[test]
#[ignore = "known failing: 4 of 4 differ: [740, 820]: [255.0, 253.0, 2.0], Studio [255.0, 244.0, 1.0]; [740, 902]: [255.0, 253.0, 1.0], Studio [255.0, 244.0, 0.0]; [718, 791]: [232.8, 207.6, 184.0], Studio [233.25, 197.875, 185.0]; [801, 923]: [190.9, 124.1, 56.6], Studio [196.3125, 97.75, 55.25]"]
fn adornments_spherehandleadornment_alwaysontop_true() {
	ADORNMENTS.shows(&[
		([740, 820], [255.0, 244.0, 1.0]),
		([740, 902], [255.0, 244.0, 0.0]),
		([718, 791], [233.25, 197.875, 185.0]),
		([801, 923], [196.3125, 97.75, 55.25]),
	]);
}

/// Decides "PyramidHandleAdornment, AlwaysOnTop false". Points: it over the block, lower; it over the block, middle; the
/// block's front, upper; the block's front, lower. Recording: 3d-draw/audit-adornments/2026-12-18-144153-efd1e4.
#[test]
fn adornments_pyramidhandleadornment_alwaysontop_false() {
	ADORNMENTS.shows(&[
		([1018, 826], [223.0, 97.0, 0.0]),
		([1017, 804], [223.0, 97.0, 0.0]),
		([1020, 875], [70.6875, 70.0, 72.0]),
		([1026, 905], [69.5, 68.5, 70.5]),
	]);
}

/// Decides "PyramidHandleAdornment, AlwaysOnTop true". Points: it over the block, lower; it over the block, middle; the
/// block's front, upper; the block's front, lower. Recording: 3d-draw/audit-adornments/2026-12-18-144153-efd1e4.
#[test]
#[ignore = "known failing: 4 of 4 differ: [1299, 826]: [255.0, 252.0, 2.0], Studio [255.0, 243.0, 1.0]; [1299, 804]: [255.0, 253.0, 2.0], Studio [255.0, 244.0, 0.5]; [1300, 875]: [124.5, 90.0, 72.0], Studio [121.1875, 79.9375, 72.0]; [1302, 905]: [79.8, 72.5, 71.0], Studio [77.5, 69.875, 70.125]"]
fn adornments_pyramidhandleadornment_alwaysontop_true() {
	ADORNMENTS.shows(&[
		([1299, 826], [255.0, 243.0, 1.0]),
		([1299, 804], [255.0, 244.0, 0.5]),
		([1300, 875], [121.1875, 79.9375, 72.0]),
		([1302, 905], [77.5, 69.875, 70.125]),
	]);
}

/// Decides "LineHandleAdornment, AlwaysOnTop false". Points: it over the block; it near its end; the block's top; the block's
/// front. Recording: 3d-draw/audit-adornments/2026-12-18-144153-efd1e4.
#[test]
#[ignore = "known failing: 1 of 4 differ: [1578, 819]: [218.8, 107.9, 14.7], Studio [221.3125, 101.0625, 6.6875]"]
fn adornments_linehandleadornment_alwaysontop_false() {
	ADORNMENTS.shows(&[
		([1580, 793], [223.0, 97.0, 0.0]),
		([1582, 765], [223.0, 97.0, 0.0]),
		([1578, 819], [221.3125, 101.0625, 6.6875]),
		([1579, 893], [70.5625, 70.0, 72.0]),
	]);
}

/// Decides "LineHandleAdornment, AlwaysOnTop true". Points: it over the block; it near its end; the block's top; the block's
/// front. Recording: 3d-draw/audit-adornments/2026-12-18-144153-efd1e4.
#[test]
#[ignore = "known failing: 1 of 4 differ: [1855, 819]: [220.1, 103.8, 9.8], Studio [221.3125, 101.0625, 6.5625]"]
fn adornments_linehandleadornment_alwaysontop_true() {
	ADORNMENTS.shows(&[
		([1860, 793], [223.0, 97.0, 0.0]),
		([1866, 765], [223.0, 97.0, 0.0]),
		([1855, 819], [221.3125, 101.0625, 6.5625]),
		([1856, 893], [70.6875, 70.0, 72.0]),
	]);
}

/// Decides "ImageHandleAdornment, AlwaysOnTop false". Points: its upper rim, left; its upper rim, right; the block's top; the
/// block's front. Recording: 3d-draw/audit-adornments/2026-12-18-144153-efd1e4.
#[test]
fn adornments_imagehandleadornment_alwaysontop_false() {
	ADORNMENTS.shows(&[
		([2100, 810], [174.0, 173.0, 175.8125]),
		([2161, 810], [174.0, 173.0, 175.6875]),
		([2131, 819], [174.0, 173.0, 175.75]),
		([2134, 893], [70.6875, 70.0, 72.0]),
	]);
}

/// Decides "ImageHandleAdornment, AlwaysOnTop true". Points: its upper rim, left; its upper rim, right; the block's top; the
/// block's front. Recording: 3d-draw/audit-adornments/2026-12-18-144153-efd1e4.
#[test]
fn adornments_imagehandleadornment_alwaysontop_true() {
	ADORNMENTS.shows(&[
		([609, 1014], [191.0625, 191.0, 192.8125]),
		([678, 1014], [190.1875, 189.4375, 191.0625]),
		([653, 1023], [191.0, 190.0, 192.0]),
		([649, 1108], [70.625, 70.0, 72.0]),
	]);
}
