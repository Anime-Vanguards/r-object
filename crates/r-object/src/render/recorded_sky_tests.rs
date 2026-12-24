//! Sky, Atmosphere and Clouds against recordings of Studio 0.751.0.7511587 at graphics quality level 21, one scene a case, as our own
//! automation tool recorded them (studio-automation): each scene's place file (fixtures/recorded) drawn from the recording's
//! camera and lit by Roblox's default sky, which r-object reads from the user's own install (recorded_scenes.rs: such a case is
//! compared on a machine that has one, and the parity page counts it from that run's record). The points were fixed from the
//! scenes' geometry before any of them was recorded, each the mean of the 4x4 pixels round it. Written by a script from the
//! recordings: change r-object, not a level.

use super::recorded_scenes::Shot;

static AUDIT_SKY_SKY_SUNANGULARSIZE_5: Shot = Shot::installed("audit-sky-sky-sunangularsize-5", [0.0, 50.0, 0.0], [6.48, 56.48, -3.99], 70.0);
static AUDIT_SKY_SKY_SUNANGULARSIZE_21: Shot = Shot::installed("audit-sky-sky-sunangularsize-21", [0.0, 50.0, 0.0], [6.48, 56.48, -3.99], 70.0);
static AUDIT_SKY_SKY_SUNANGULARSIZE_60: Shot = Shot::installed("audit-sky-sky-sunangularsize-60", [0.0, 50.0, 0.0], [6.48, 56.48, -3.99], 70.0);
static AUDIT_SKY_SKY_MOONANGULARSIZE_5: Shot = Shot::installed("audit-sky-sky-moonangularsize-5", [0.0, 50.0, 0.0], [6.48, 56.48, -3.99], 70.0);
static AUDIT_SKY_SKY_MOONANGULARSIZE_11: Shot = Shot::installed("audit-sky-sky-moonangularsize-11", [0.0, 50.0, 0.0], [6.48, 56.48, -3.99], 70.0);
static AUDIT_SKY_SKY_MOONANGULARSIZE_40: Shot = Shot::installed("audit-sky-sky-moonangularsize-40", [0.0, 50.0, 0.0], [6.48, 56.48, -3.99], 70.0);
static AUDIT_SKY_SKY_CELESTIALBODIESSHOWN_FALSE: Shot = Shot::installed("audit-sky-sky-celestialbodiesshown-false", [0.0, 50.0, 0.0], [6.48, 56.48, -3.99], 70.0);
static AUDIT_ATMOSPHERE_ATMOSPHERE_DENSITY_0: Shot = Shot::installed("audit-atmosphere-atmosphere-density-0", [0.0, 6.0, 0.0], [-9.05, 7.5, -4.25], 70.0);
static AUDIT_ATMOSPHERE_ATMOSPHERE_DENSITY_0_3: Shot = Shot::installed("audit-atmosphere-atmosphere-density-0-3", [0.0, 6.0, 0.0], [-9.05, 7.5, -4.25], 70.0);
static AUDIT_ATMOSPHERE_ATMOSPHERE_DENSITY_0_6: Shot = Shot::installed("audit-atmosphere-atmosphere-density-0-6", [0.0, 6.0, 0.0], [-9.05, 7.5, -4.25], 70.0);
static AUDIT_ATMOSPHERE_ATMOSPHERE_DENSITY_1: Shot = Shot::installed("audit-atmosphere-atmosphere-density-1", [0.0, 6.0, 0.0], [-9.05, 7.5, -4.25], 70.0);
static AUDIT_ATMOSPHERE_ATMOSPHERE_OFFSET_0: Shot = Shot::installed("audit-atmosphere-atmosphere-offset-0", [0.0, 6.0, 0.0], [-9.05, 7.5, -4.25], 70.0);
static AUDIT_ATMOSPHERE_ATMOSPHERE_OFFSET_0_5: Shot = Shot::installed("audit-atmosphere-atmosphere-offset-0-5", [0.0, 6.0, 0.0], [-9.05, 7.5, -4.25], 70.0);
static AUDIT_ATMOSPHERE_ATMOSPHERE_OFFSET_1: Shot = Shot::installed("audit-atmosphere-atmosphere-offset-1", [0.0, 6.0, 0.0], [-9.05, 7.5, -4.25], 70.0);
static AUDIT_ATMOSPHERE_ATMOSPHERE_HAZE_0: Shot = Shot::installed("audit-atmosphere-atmosphere-haze-0", [0.0, 6.0, 0.0], [-9.05, 7.5, -4.25], 70.0);
static AUDIT_ATMOSPHERE_ATMOSPHERE_HAZE_2_5: Shot = Shot::installed("audit-atmosphere-atmosphere-haze-2-5", [0.0, 6.0, 0.0], [-9.05, 7.5, -4.25], 70.0);
static AUDIT_ATMOSPHERE_ATMOSPHERE_HAZE_10: Shot = Shot::installed("audit-atmosphere-atmosphere-haze-10", [0.0, 6.0, 0.0], [-9.05, 7.5, -4.25], 70.0);
static AUDIT_ATMOSPHERE_ATMOSPHERE_GLARE_0: Shot = Shot::installed("audit-atmosphere-atmosphere-glare-0", [0.0, 6.0, 0.0], [-9.05, 7.5, -4.25], 70.0);
static AUDIT_ATMOSPHERE_ATMOSPHERE_GLARE_5: Shot = Shot::installed("audit-atmosphere-atmosphere-glare-5", [0.0, 6.0, 0.0], [-9.05, 7.5, -4.25], 70.0);
static AUDIT_ATMOSPHERE_ATMOSPHERE_GLARE_10: Shot = Shot::installed("audit-atmosphere-atmosphere-glare-10", [0.0, 6.0, 0.0], [-9.05, 7.5, -4.25], 70.0);
static AUDIT_ATMOSPHERE_ATMOSPHERE_COLOR_RED: Shot = Shot::installed("audit-atmosphere-atmosphere-color-red", [0.0, 6.0, 0.0], [-9.05, 7.5, -4.25], 70.0);
static AUDIT_ATMOSPHERE_ATMOSPHERE_DECAY_BLUE: Shot = Shot::installed("audit-atmosphere-atmosphere-decay-blue", [0.0, 6.0, 0.0], [-9.05, 7.5, -4.25], 70.0);

static SKY_SKYBOXORIENTATION_0_90_0: Shot = Shot::installed("audit-sky-sky-skyboxorientation-0-90-0", [0.0, 3.0, 30.0], [0.0, 8.0, 0.0], 70.0);
static SKY_SKYBOXORIENTATION_45_0_0: Shot = Shot::installed("audit-sky-sky-skyboxorientation-45-0-0", [0.0, 3.0, 30.0], [0.0, 8.0, 0.0], 70.0);
/// Decides "Sky.SunAngularSize 5". Sky.SunAngularSize: the perceived angular size of the sun in degrees. Points: middle;
/// 1.5 degrees from the middle (+1.5, +0); 1.5 degrees from the middle (+0, -1.5); 5 degrees from the middle (+5, +0); 5
/// degrees from the middle (+0, +5); 6.5 degrees from the middle (+6.5, +0); 6.5 degrees from the middle (+0, +6.5).
/// Recording: automation/3d-light/audit-sky-sky-sunangularsize-5/2026-12-24-060357-c73a93 and 2026-12-24-062126-43586a
/// (studio-automation), the first read. Needs Roblox's default sky from an install.
#[test]
fn recorded_sky_sunangularsize_5() {
	AUDIT_SKY_SKY_SUNANGULARSIZE_5.shows(&[
		([1440, 810], [247.0, 252.0, 254.0]),
		([1470, 810], [147.0625, 195.3125, 222.875]),
		([1440, 840], [166.8125, 207.8125, 229.6875]),
		([1541, 810], [79.0, 152.0, 198.0]),
		([1440, 709], [79.1875, 148.125, 195.0]),
		([1572, 810], [81.0, 151.125, 198.0]),
		([1440, 678], [81.625, 150.6875, 195.0]),
	]);
}

/// Decides "Sky.SunAngularSize 21". Sky.SunAngularSize: the perceived angular size of the sun in degrees. Points: middle;
/// 6.3 degrees from the middle (+6.3, +0); 6.3 degrees from the middle (+0, -6.3); 21 degrees from the middle (+21, +0);
/// 27.3 degrees from the middle (+27.3, +0). Recording:
/// automation/3d-light/audit-sky-sky-sunangularsize-21/2026-12-24-060405-2988e6 and 2026-12-24-062118-820fd3
/// (studio-automation), the first read. Needs Roblox's default sky from an install.
#[test]
fn recorded_sky_sunangularsize_21() {
	AUDIT_SKY_SKY_SUNANGULARSIZE_21.shows(&[
		([1440, 810], [249.0, 253.0, 254.0]),
		([1568, 810], [125.3125, 181.625, 215.5]),
		([1440, 938], [153.875, 203.75, 227.125]),
		([1884, 810], [94.0, 166.875, 203.1875]),
		([2037, 810], [81.0, 164.0, 205.0]),
	]);
}

/// Decides "Sky.SunAngularSize 60". Sky.SunAngularSize: the perceived angular size of the sun in degrees. Points: middle;
/// 18 degrees from the middle (+18, +0); 18 degrees from the middle (+0, -18); 33 degrees from the middle (+33, +0).
/// Recording: automation/3d-light/audit-sky-sky-sunangularsize-60/2026-12-24-060413-d35f7d and 2026-12-24-062110-41d514
/// (studio-automation), the first read. Needs Roblox's default sky from an install.
#[test]
fn recorded_sky_sunangularsize_60() {
	AUDIT_SKY_SKY_SUNANGULARSIZE_60.shows(&[
		([1440, 810], [249.0, 253.0, 254.0]),
		([1816, 810], [148.75, 200.625, 222.375]),
		([1440, 1186], [172.0625, 218.5, 234.3125]),
		([2191, 810], [87.4375, 168.3125, 208.0]),
	]);
}

/// Decides "Sky.MoonAngularSize 5". Sky.MoonAngularSize: the perceived angular size of the moon in degrees. Points:
/// middle; 1.5 degrees from the middle (+1.5, +0); 1.5 degrees from the middle (+0, -1.5); 5 degrees from the middle (+5,
/// +0); 5 degrees from the middle (+0, +5); 6.5 degrees from the middle (+6.5, +0); 6.5 degrees from the middle (+0,
/// +6.5). Recording: automation/3d-light/audit-sky-sky-moonangularsize-5/2026-12-24-060421-1a01bc and
/// 2026-12-24-062102-009660 (studio-automation), the first read. Needs Roblox's default sky from an install.
#[test]
fn recorded_sky_moonangularsize_5() {
	AUDIT_SKY_SKY_MOONANGULARSIZE_5.shows(&[
		([1440, 810], [181.25, 181.25, 181.25]),
		([1470, 810], [119.8125, 119.8125, 119.8125]),
		([1440, 840], [190.875, 190.875, 190.875]),
		([1541, 810], [0.0, 0.0, 0.0]),
		([1440, 709], [0.0, 0.0, 0.0]),
		([1572, 810], [0.0, 0.0, 0.0]),
		([1440, 678], [0.0, 0.0, 0.0]),
	]);
}

/// Decides "Sky.MoonAngularSize 11". Sky.MoonAngularSize: the perceived angular size of the moon in degrees. Points:
/// middle; 3.3 degrees from the middle (+3.3, +0); 3.3 degrees from the middle (+0, -3.3); 11 degrees from the middle
/// (+11, +0); 11 degrees from the middle (+0, +11); 14.3 degrees from the middle (+14.3, +0); 14.3 degrees from the
/// middle (+0, +14.3). Recording: automation/3d-light/audit-sky-sky-moonangularsize-11/2026-12-24-060429-db500c and
/// 2026-12-24-062053-ae6628 (studio-automation), the first read. Needs Roblox's default sky from an install.
#[test]
fn recorded_sky_moonangularsize_11() {
	AUDIT_SKY_SKY_MOONANGULARSIZE_11.shows(&[
		([1440, 810], [182.9375, 182.9375, 182.9375]),
		([1507, 810], [120.4375, 120.4375, 120.4375]),
		([1440, 877], [186.4375, 186.4375, 186.4375]),
		([1665, 810], [0.0, 0.0, 0.0]),
		([1440, 585], [0.0, 0.0, 0.0]),
		([1735, 810], [0.0, 0.0, 0.0]),
		([1440, 515], [0.0, 0.0, 0.0]),
	]);
}

/// Decides "Sky.MoonAngularSize 40". Sky.MoonAngularSize: the perceived angular size of the moon in degrees. Points:
/// middle; 12 degrees from the middle (+12, +0); 12 degrees from the middle (+0, -12); 33 degrees from the middle (+33,
/// +0). Recording: automation/3d-light/audit-sky-sky-moonangularsize-40/2026-12-24-060438-1ecdf6 and
/// 2026-12-24-062045-6428bf (studio-automation), the first read. Needs Roblox's default sky from an install.
#[test]
fn recorded_sky_moonangularsize_40() {
	AUDIT_SKY_SKY_MOONANGULARSIZE_40.shows(&[
		([1440, 810], [184.9375, 184.9375, 184.9375]),
		([1686, 810], [117.0, 117.0, 117.0]),
		([1440, 1056], [181.1875, 181.1875, 181.1875]),
		([2191, 810], [0.0, 0.0, 0.0]),
	]);
}

/// Decides "Sky.CelestialBodiesShown false". Sky.CelestialBodiesShown: whether the sun, moon and stars show. Points:
/// middle; 13.4164 degrees from the middle (-12, +6); 16.1245 degrees from the middle (+14, -8); 12.083 degrees from the
/// middle (+5, +11); 23.3238 degrees from the middle (-20, -12). Recording:
/// automation/3d-light/audit-sky-sky-celestialbodiesshown-false/2026-12-24-060511-e6ed65 and 2026-12-24-062012-df1d15
/// (studio-automation), the first read. Needs Roblox's default sky from an install.
#[test]
fn recorded_sky_celestialbodiesshown_false() {
	AUDIT_SKY_SKY_CELESTIALBODIESSHOWN_FALSE.shows(&[
		([1440, 810], [81.0, 151.375, 196.8125]),
		([1194, 688], [85.0, 152.0625, 196.0]),
		([1728, 973], [85.6875, 165.75, 205.75]),
		([1541, 585], [78.0, 143.0, 191.0]),
		([1019, 1056], [85.0, 168.0, 208.0]),
	]);
}

/// Decides "Atmosphere.Density 0". Atmosphere.Density: the amount of particles in the air, which hides far objects and
/// the sky behind them. Points: pillar 20 studs away; pillar 50 studs away; pillar 100 studs away; pillar 200 studs away;
/// pillar 400 studs away; pillar 700 studs away; sky 3 degrees up; sky 8 degrees up; sky 18 degrees up. Recording:
/// automation/3d-light/audit-atmosphere-atmosphere-density-0/2026-12-24-062004-02d2e1 and 2026-12-24-070407-31e945
/// (studio-automation), the first read. Needs Roblox's default sky from an install.
#[test]
fn recorded_atmosphere_density_0() {
	AUDIT_ATMOSPHERE_ATMOSPHERE_DENSITY_0.shows(&[
		([976, 971], [131.0, 131.0, 131.0]),
		([1175, 839], [131.0, 131.0, 131.0]),
		([1366, 839], [130.0, 130.0, 130.0]),
		([1557, 839], [124.0, 124.0, 124.0]),
		([1748, 839], [125.0, 125.0, 125.0]),
		([1938, 839], [195.25, 195.25, 195.25]),
		([2159, 911], [143.75, 193.75, 203.6875]),
		([2148, 792], [111.625, 193.0, 211.625]),
		([2126, 555], [95.3125, 186.0, 213.0]),
	]);
}

/// The sun's light on a bare SmoothPlastic floor under a low sun, seen towards it: ClockTime 16.5 (the sun 20.6 degrees up),
/// EnvironmentSpecularScale 0, no haze. Points: the floor straight towards the sun, 3, 6, 9 and 12 degrees below the horizon.
/// Recording: automation/3d-light/audit-atmosphere-atmosphere-density-0/2026-12-18-143213-327f64 and
/// 2026-12-18-160419-0c8be1 (studio-automation, both takes alike). Needs Roblox's default sky from an install.
#[test]
fn recorded_low_sun_on_a_floor() {
	AUDIT_ATMOSPHERE_ATMOSPHERE_DENSITY_0.shows(&[
		([1440, 1046], [237.0, 237.0, 237.0]),
		([1440, 1109], [237.0, 237.0, 237.0]),
		([1441, 1175], [237.0, 237.0, 237.0]),
		([1441, 1243], [236.125, 236.0, 237.0]),
	]);
}

/// Decides "Atmosphere.Density 0.3". Atmosphere.Density: the amount of particles in the air, which hides far objects and
/// the sky behind them. Points: pillar 20 studs away; pillar 50 studs away; pillar 100 studs away; pillar 200 studs away;
/// pillar 400 studs away; pillar 700 studs away; sky 3 degrees up; sky 8 degrees up; sky 18 degrees up. Recording:
/// automation/3d-light/audit-atmosphere-atmosphere-density-0-3/2026-12-24-061956-dfb2ee and 2026-12-24-070429-c9c307
/// (studio-automation), the first read. Needs Roblox's default sky from an install.
#[test]
fn recorded_atmosphere_density_0_3() {
	AUDIT_ATMOSPHERE_ATMOSPHERE_DENSITY_0_3.shows(&[
		([976, 971], [131.0, 132.5625, 133.3125]),
		([1175, 839], [130.5, 134.0, 136.1875]),
		([1366, 839], [128.1875, 135.1875, 139.75]),
		([1557, 839], [122.0, 136.0, 143.4375]),
		([1748, 839], [122.0, 146.3125, 159.0]),
		([1938, 839], [171.0, 192.0, 201.0]),
		([2159, 911], [143.75, 193.75, 203.6875]),
		([2148, 792], [111.625, 193.0, 211.625]),
		([2126, 555], [95.3125, 186.0, 213.0]),
	]);
}

/// Decides "Atmosphere.Density 0.6". Atmosphere.Density: the amount of particles in the air, which hides far objects and
/// the sky behind them. Points: pillar 20 studs away; pillar 50 studs away; pillar 100 studs away; pillar 200 studs away;
/// pillar 400 studs away; pillar 700 studs away; sky 3 degrees up; sky 8 degrees up; sky 18 degrees up. Recording:
/// automation/3d-light/audit-atmosphere-atmosphere-density-0-6/2026-12-24-061947-ab0179 and 2026-12-24-070446-d4d0c3
/// (studio-automation), the first read. Needs Roblox's default sky from an install.
#[test]
#[ignore = "known failing: 1 of 9 differ: [1557, 839]: [118.5, 187.0, 203.0], Studio [122.0, 187.9375, 203.0]"]
fn recorded_atmosphere_density_0_6() {
	AUDIT_ATMOSPHERE_ATMOSPHERE_DENSITY_0_6.shows(&[
		([976, 971], [127.75, 147.25, 158.5]),
		([1175, 839], [125.25, 164.0, 179.0]),
		([1366, 839], [124.0, 178.1875, 193.0]),
		([1557, 839], [122.0, 187.9375, 203.0]),
		([1748, 839], [110.0, 191.0, 207.0]),
		([1938, 839], [123.5, 193.0625, 207.375]),
		([2159, 911], [143.75, 193.75, 203.6875]),
		([2148, 792], [111.625, 193.0, 211.625]),
		([2126, 555], [95.3125, 186.0, 213.0]),
	]);
}

/// Decides "Atmosphere.Density 1". Atmosphere.Density: the amount of particles in the air, which hides far objects and
/// the sky behind them. Points: pillar 20 studs away; pillar 50 studs away; pillar 100 studs away; pillar 200 studs away;
/// pillar 400 studs away; pillar 700 studs away; sky 3 degrees up; sky 8 degrees up; sky 18 degrees up. Recording:
/// automation/3d-light/audit-atmosphere-atmosphere-density-1/2026-12-24-061939-41b385 and 2026-12-24-070459-8edc5f
/// (studio-automation), the first read. Needs Roblox's default sky from an install.
#[test]
#[ignore = "known failing: 3 of 9 differ: [1175, 839]: [130.6, 191.0, 205.5], Studio [124.5, 191.0, 206.0]; [1366, 839]: [120.6, 191.0, 207.0], Studio [117.0, 192.0, 207.0]; [1557, 839]: [114.5, 190.6, 206.0], Studio [121.4375, 191.0, 207.0]"]
fn recorded_atmosphere_density_1() {
	AUDIT_ATMOSPHERE_ATMOSPHERE_DENSITY_1.shows(&[
		([976, 971], [147.8125, 192.0, 201.3125]),
		([1175, 839], [124.5, 191.0, 206.0]),
		([1366, 839], [117.0, 192.0, 207.0]),
		([1557, 839], [121.4375, 191.0, 207.0]),
		([1748, 839], [109.6875, 191.0, 207.0]),
		([1938, 839], [123.5, 193.0625, 207.375]),
		([2159, 911], [143.75, 193.75, 203.6875]),
		([2148, 792], [111.625, 193.0, 211.625]),
		([2126, 555], [95.3125, 186.0, 213.0]),
	]);
}

/// Decides "Atmosphere.Offset 0". Atmosphere.Offset: how light passes between camera and sky: more gives distant objects
/// a silhouette against it. Points: pillar 20 studs away; pillar 50 studs away; pillar 100 studs away; pillar 200 studs
/// away; pillar 400 studs away; pillar 700 studs away; sky 3 degrees up; sky 8 degrees up; sky 18 degrees up. Recording:
/// automation/3d-light/audit-atmosphere-atmosphere-offset-0/2026-12-24-061931-2662eb and 2026-12-24-070514-afe8d2
/// (studio-automation), the first read. Needs Roblox's default sky from an install.
#[test]
fn recorded_atmosphere_offset_0() {
	AUDIT_ATMOSPHERE_ATMOSPHERE_OFFSET_0.shows(&[
		([976, 971], [130.125, 134.6875, 137.9375]),
		([1175, 839], [129.1875, 139.6875, 146.0]),
		([1366, 839], [126.375, 145.0625, 155.875]),
		([1557, 839], [121.0, 155.0, 170.0]),
		([1748, 839], [122.0, 173.0, 189.0]),
		([1938, 839], [140.5625, 192.75, 205.0]),
		([2159, 911], [143.75, 193.75, 203.6875]),
		([2148, 792], [111.625, 193.0, 211.625]),
		([2126, 555], [95.3125, 186.0, 213.0]),
	]);
}

/// Decides "Atmosphere.Offset 0.5". Atmosphere.Offset: how light passes between camera and sky: more gives distant
/// objects a silhouette against it. Points: pillar 20 studs away; pillar 50 studs away; pillar 100 studs away; pillar 200
/// studs away; pillar 400 studs away; pillar 700 studs away; sky 3 degrees up; sky 8 degrees up; sky 18 degrees up.
/// Recording: automation/3d-light/audit-atmosphere-atmosphere-offset-0-5/2026-12-24-061923-9f95bd and
/// 2026-12-24-070535-d5a107 (studio-automation), the first read. Needs Roblox's default sky from an install.
#[test]
fn recorded_atmosphere_offset_0_5() {
	AUDIT_ATMOSPHERE_ATMOSPHERE_OFFSET_0_5.shows(&[
		([976, 971], [130.125, 134.6875, 137.9375]),
		([1175, 839], [129.1875, 139.6875, 146.0]),
		([1366, 839], [126.375, 145.0625, 155.875]),
		([1557, 839], [121.0, 155.0, 170.0]),
		([1748, 839], [121.0, 171.0, 189.0]),
		([1938, 839], [137.0, 189.0, 205.0]),
		([2159, 911], [143.75, 193.75, 203.6875]),
		([2148, 792], [111.625, 193.0, 211.625]),
		([2126, 555], [95.3125, 186.0, 213.0]),
	]);
}

/// Decides "Atmosphere.Offset 1". Atmosphere.Offset: how light passes between camera and sky: more gives distant objects
/// a silhouette against it. Points: pillar 20 studs away; pillar 50 studs away; pillar 100 studs away; pillar 200 studs
/// away; pillar 400 studs away; pillar 700 studs away; sky 3 degrees up; sky 8 degrees up; sky 18 degrees up. Recording:
/// automation/3d-light/audit-atmosphere-atmosphere-offset-1/2026-12-24-061915-c0789c and 2026-12-24-070607-91fe31
/// (studio-automation), the first read. Needs Roblox's default sky from an install.
#[test]
fn recorded_atmosphere_offset_1() {
	AUDIT_ATMOSPHERE_ATMOSPHERE_OFFSET_1.shows(&[
		([976, 971], [130.0625, 134.625, 137.8125]),
		([1175, 839], [129.125, 139.125, 145.75]),
		([1366, 839], [126.0, 144.1875, 155.0]),
		([1557, 839], [119.0, 151.3125, 168.0]),
		([1748, 839], [115.75, 165.0, 186.0]),
		([1938, 839], [131.25, 182.375, 202.3125]),
		([2159, 911], [143.75, 193.75, 203.6875]),
		([2148, 792], [111.625, 193.0, 211.625]),
		([2126, 555], [95.3125, 186.0, 213.0]),
	]);
}

/// Decides "Atmosphere.Haze 0". Atmosphere.Haze: the haziness above the horizon and into the distance. Points: pillar 20
/// studs away; pillar 50 studs away; pillar 100 studs away; pillar 200 studs away; pillar 400 studs away; pillar 700
/// studs away; sky 3 degrees up; sky 8 degrees up; sky 18 degrees up. Recording:
/// automation/3d-light/audit-atmosphere-atmosphere-haze-0/2026-12-24-061905-99d5ec and 2026-12-24-070624-706fe9
/// (studio-automation), the first read. Needs Roblox's default sky from an install.
#[test]
fn recorded_atmosphere_haze_0() {
	AUDIT_ATMOSPHERE_ATMOSPHERE_HAZE_0.shows(&[
		([976, 971], [130.125, 134.6875, 137.9375]),
		([1175, 839], [129.1875, 139.6875, 146.0]),
		([1366, 839], [126.375, 145.0625, 155.875]),
		([1557, 839], [121.0, 155.0, 170.0]),
		([1748, 839], [122.0, 173.0, 189.0]),
		([1938, 839], [140.5625, 192.75, 205.0]),
		([2159, 911], [143.75, 193.75, 203.6875]),
		([2148, 792], [111.625, 193.0, 211.625]),
		([2126, 555], [95.3125, 186.0, 213.0]),
	]);
}

/// Decides "Atmosphere.Haze 2.5". Atmosphere.Haze: the haziness above the horizon and into the distance. Points: pillar
/// 20 studs away; pillar 50 studs away; pillar 100 studs away; pillar 200 studs away; pillar 400 studs away; pillar 700
/// studs away; sky 3 degrees up; sky 8 degrees up; sky 18 degrees up. Recording:
/// automation/3d-light/audit-atmosphere-atmosphere-haze-2-5/2026-12-24-061855-9fac60 and 2026-12-24-070655-9c77a2
/// (studio-automation), the first read. Needs Roblox's default sky from an install.
#[test]
fn recorded_atmosphere_haze_2_5() {
	AUDIT_ATMOSPHERE_ATMOSPHERE_HAZE_2_5.shows(&[
		([976, 971], [129.1875, 132.0, 134.0]),
		([1175, 839], [126.6875, 133.0, 138.0]),
		([1366, 839], [121.0, 134.0, 142.8125]),
		([1557, 839], [109.0625, 134.0, 149.0]),
		([1748, 839], [99.0, 140.3125, 162.0]),
		([1938, 839], [113.1875, 159.0, 180.6875]),
		([2159, 911], [84.0, 151.0, 179.0]),
		([2148, 792], [84.0, 151.0, 179.0]),
		([2126, 555], [83.0, 149.0, 179.0]),
	]);
}

/// Decides "Atmosphere.Haze 10". Atmosphere.Haze: the haziness above the horizon and into the distance. Points: pillar 20
/// studs away; pillar 50 studs away; pillar 100 studs away; pillar 200 studs away; pillar 400 studs away; pillar 700
/// studs away; sky 3 degrees up; sky 8 degrees up; sky 18 degrees up. Recording:
/// automation/3d-light/audit-atmosphere-atmosphere-haze-10/2026-12-24-061846-aa5c7b and 2026-12-24-070724-4c2e8f
/// (studio-automation), the first read. Needs Roblox's default sky from an install.
#[test]
fn recorded_atmosphere_haze_10() {
	AUDIT_ATMOSPHERE_ATMOSPHERE_HAZE_10.shows(&[
		([976, 971], [129.125, 131.6875, 134.0]),
		([1175, 839], [126.5625, 133.0, 137.6875]),
		([1366, 839], [121.0, 133.0, 142.0]),
		([1557, 839], [108.5625, 133.0, 148.0]),
		([1748, 839], [99.0, 140.0, 162.0]),
		([1938, 839], [113.1875, 159.0, 180.0]),
		([2159, 911], [84.0, 151.0, 179.0]),
		([2148, 792], [84.0, 151.0, 179.0]),
		([2126, 555], [82.0, 149.0, 179.0]),
	]);
}

/// Decides "Atmosphere.Glare 0". Atmosphere.Glare: the glow around the sun; needs Haze over 0. Points: pillar 20 studs
/// away; pillar 50 studs away; pillar 100 studs away; pillar 200 studs away; pillar 400 studs away; pillar 700 studs
/// away; sky 3 degrees up; sky 8 degrees up; sky 18 degrees up. Recording:
/// automation/3d-light/audit-atmosphere-atmosphere-glare-0/2026-12-24-061837-0ec879 and 2026-12-24-070749-45a9bf
/// (studio-automation), the first read. Needs Roblox's default sky from an install.
#[test]
fn recorded_atmosphere_glare_0() {
	AUDIT_ATMOSPHERE_ATMOSPHERE_GLARE_0.shows(&[
		([976, 971], [129.625, 133.0, 135.5]),
		([1175, 839], [127.0, 135.0625, 140.6875]),
		([1366, 839], [122.0, 137.125, 147.0]),
		([1557, 839], [111.875, 141.0, 156.875]),
		([1748, 839], [105.5, 155.0, 174.0]),
		([1938, 839], [124.0, 177.0, 194.0]),
		([2159, 911], [94.5625, 158.75, 183.5]),
		([2148, 792], [102.25, 181.0, 202.625]),
		([2126, 555], [93.5625, 183.0, 210.0]),
	]);
}

/// Decides "Atmosphere.Glare 5". Atmosphere.Glare: the glow around the sun; needs Haze over 0. Points: pillar 20 studs
/// away; pillar 50 studs away; pillar 100 studs away; pillar 200 studs away; pillar 400 studs away; pillar 700 studs
/// away; sky 3 degrees up; sky 8 degrees up; sky 18 degrees up. Recording:
/// automation/3d-light/audit-atmosphere-atmosphere-glare-5/2026-12-24-061827-0112ae and 2026-12-24-070811-11a1d3
/// (studio-automation), the first read. Needs Roblox's default sky from an install.
#[test]
fn recorded_atmosphere_glare_5() {
	AUDIT_ATMOSPHERE_ATMOSPHERE_GLARE_5.shows(&[
		([976, 971], [153.25, 157.4375, 159.6875]),
		([1175, 839], [147.875, 155.25, 161.625]),
		([1366, 839], [163.0, 174.0, 183.0]),
		([1557, 839], [193.0, 204.875, 212.5625]),
		([1748, 839], [225.5, 232.25, 236.0]),
		([1938, 839], [231.125, 238.0, 240.75]),
		([2159, 911], [255.0, 255.0, 255.0]),
		([2148, 792], [195.0625, 220.3125, 229.75]),
		([2126, 555], [114.125, 190.0, 214.0]),
	]);
}

/// Decides "Atmosphere.Glare 10". Atmosphere.Glare: the glow around the sun; needs Haze over 0. Points: pillar 20 studs
/// away; pillar 50 studs away; pillar 100 studs away; pillar 200 studs away; pillar 400 studs away; pillar 700 studs
/// away; sky 3 degrees up; sky 8 degrees up; sky 18 degrees up. Recording:
/// automation/3d-light/audit-atmosphere-atmosphere-glare-10/2026-12-24-061814-9b495a and 2026-12-24-070827-012046
/// (studio-automation), the first read. Needs Roblox's default sky from an install.
#[test]
fn recorded_atmosphere_glare_10() {
	AUDIT_ATMOSPHERE_ATMOSPHERE_GLARE_10.shows(&[
		([976, 971], [162.9375, 166.125, 168.8125]),
		([1175, 839], [167.25, 174.25, 180.4375]),
		([1366, 839], [190.1875, 198.375, 205.125]),
		([1557, 839], [223.0, 229.0, 233.0]),
		([1748, 839], [251.5, 252.5, 253.0]),
		([1938, 839], [254.0, 254.75, 255.0]),
		([2159, 911], [255.0, 255.0, 255.0]),
		([2148, 792], [226.1875, 236.8125, 241.75]),
		([2126, 555], [130.9375, 196.0, 217.875]),
	]);
}

/// Decides "Atmosphere.Color red". Atmosphere.Color: the hue of the atmosphere; more visible with Haze. Points: pillar 20
/// studs away; pillar 50 studs away; pillar 100 studs away; pillar 200 studs away; pillar 400 studs away; pillar 700
/// studs away; sky 3 degrees up; sky 8 degrees up; sky 18 degrees up. Recording:
/// automation/3d-light/audit-atmosphere-atmosphere-color-red/2026-12-24-061805-f01f6a and 2026-12-24-070845-6fc369
/// (studio-automation), the first read. Needs Roblox's default sky from an install.
#[test]
fn recorded_atmosphere_color_red() {
	AUDIT_ATMOSPHERE_ATMOSPHERE_COLOR_RED.shows(&[
		([976, 971], [130.0, 130.0, 131.0625]),
		([1175, 839], [128.375, 129.125, 133.0]),
		([1366, 839], [125.0, 126.625, 133.0]),
		([1557, 839], [117.875, 121.5625, 133.125]),
		([1748, 839], [115.8125, 125.125, 141.9375]),
		([1938, 839], [135.0625, 149.9375, 164.625]),
		([2159, 911], [122.0, 56.5, 64.5]),
		([2148, 792], [114.1875, 160.125, 182.4375]),
		([2126, 555], [98.125, 177.0, 206.0]),
	]);
}

/// Decides "Atmosphere.Decay blue". Atmosphere.Decay: the hue away from the sun; needs Haze and Glare over 0. Points:
/// pillar 20 studs away; pillar 50 studs away; pillar 100 studs away; pillar 200 studs away; pillar 400 studs away;
/// pillar 700 studs away; sky 3 degrees up; sky 8 degrees up; sky 18 degrees up. Recording:
/// automation/3d-light/audit-atmosphere-atmosphere-decay-blue/2026-12-24-061756-3483f6 and 2026-12-24-070902-369a8c
/// (studio-automation), the first read. Needs Roblox's default sky from an install.
#[test]
#[ignore = "known failing: 1 of 9 differ: [1938, 839]: [179.8, 207.0, 246.5], Studio [176.8125, 205.4375, 246.25]"]
fn recorded_atmosphere_decay_blue() {
	AUDIT_ATMOSPHERE_ATMOSPHERE_DECAY_BLUE.shows(&[
		([976, 971], [135.0, 139.375, 177.75]),
		([1175, 839], [130.5625, 138.25, 191.0]),
		([1366, 839], [129.3125, 143.6875, 213.0]),
		([1557, 839], [132.8125, 157.0, 232.0]),
		([1748, 839], [165.6875, 191.0, 243.0]),
		([1938, 839], [176.8125, 205.4375, 246.25]),
		([2159, 911], [224.0, 241.0, 255.0]),
		([2148, 792], [120.8125, 188.0, 235.125]),
		([2126, 555], [97.4375, 184.0, 215.0]),
	]);
}

/// Decides "Sky.SkyboxOrientation (0, 90, 0)". A Sky in Lighting with its default faces: SunAngularSize, MoonAngularSize,
/// CelestialBodiesShown, StarCount and SkyboxOrientation varied, camera low looking toward the sun or the moon. This
/// scene: Sky.SkyboxOrientation (0, 90, 0). Points: sky +0 degrees right, +12 up of the view's middle; sky -20 degrees
/// right, +15 up of the view's middle; sky +22 degrees right, +10 up of the view's middle; sky -25 degrees right, +5 up
/// of the view's middle. Recording: automation/3d-light/audit-sky-sky-skyboxorientation-0-90-0/2026-12-24-070935-39b0fe
/// and 2026-12-24-073608-c71141 (studio-automation), the first read. Needs Roblox's default sky from an install.
#[test]
fn recorded_sky_skyboxorientation_0_90_0() {
	SKY_SKYBOXORIENTATION_0_90_0.shows(&[
		([1440, 564], [97.875, 185.4375, 213.0]),
		([1019, 500], [93.0, 177.0, 210.0]),
		([1907, 606], [168.75, 200.25, 211.5625]),
		([901, 709], [135.8125, 188.9375, 209.1875]),
	]);
}

/// Decides "Sky.SkyboxOrientation (45, 0, 0)". A Sky in Lighting with its default faces: SunAngularSize, MoonAngularSize,
/// CelestialBodiesShown, StarCount and SkyboxOrientation varied, camera low looking toward the sun or the moon. This
/// scene: Sky.SkyboxOrientation (45, 0, 0). Points: sky +0 degrees right, +12 up of the view's middle; sky -20 degrees
/// right, +15 up of the view's middle; sky +22 degrees right, +10 up of the view's middle; sky -25 degrees right, +5 up
/// of the view's middle. Recording: automation/3d-light/audit-sky-sky-skyboxorientation-45-0-0/2026-12-24-070952-7d5502
/// and 2026-12-24-073544-0f7882 (studio-automation), the first read. Needs Roblox's default sky from an install.
#[test]
fn recorded_sky_skyboxorientation_45_0_0() {
	SKY_SKYBOXORIENTATION_45_0_0.shows(&[
		([1440, 564], [122.0, 195.8125, 217.0]),
		([1019, 500], [144.8125, 201.5, 217.0]),
		([1907, 606], [100.0, 191.0, 217.0]),
		([901, 709], [104.0, 190.0625, 215.0]),
	]);
}

/// Where the clouds were pictured from, in studs east and south of the camera's place.
#[rustfmt::skip]
const CLOUD_PLACES_MANY: [[f32; 2]; 96] = [
	[-18764.7, -15461.9], [-15346.6, -18969.7], [-10607.3, -16206.1], [-7672.4, -19890.9], [-5309.2, -18427.5], [-2483.1, -18304.7],
	[919.8, -17478.4], [3370.9, -17117.0], [9936.9, -17583.3], [11059.5, -16556.5], [14488.6, -15458.1], [19604.1, -16004.5],
	[-18292.2, -14858.7], [-16463.2, -12812.1], [-10578.7, -13137.8], [-6731.0, -12055.4], [-6286.9, -12234.0], [-63.3, -13486.8],
	[2772.3, -11719.6], [4175.1, -10994.5], [7313.3, -12834.6], [12565.8, -14756.6], [16222.6, -13221.5], [18828.2, -11772.8],
	[-16731.2, -7966.1], [-14202.0, -7067.3], [-12657.7, -7670.0], [-6735.1, -5438.5], [-5929.9, -7158.3], [-2310.9, -8866.8],
	[575.5, -7867.9], [4967.8, -9157.7], [9939.6, -9984.6], [11524.2, -6714.6], [15878.7, -5982.3], [18948.5, -8267.9],
	[-17551.1, -4641.1], [-15769.5, -3923.2], [-12738.2, -4413.3], [-8858.8, -1140.7], [-4418.0, -4542.3], [-925.7, -3526.8],
	[3309.5, -3850.2], [5282.2, -2781.2], [7688.9, -923.6], [12166.5, -850.0], [13476.1, -2493.4], [19304.0, -332.7],
	[-18873.0, 656.1], [-16020.4, 2113.4], [-11077.5, 1453.5], [-8137.7, 2453.1], [-4861.3, 3200.5], [-1183.3, 428.7],
	[491.0, 1188.6], [5135.6, 1330.6], [7642.8, 1870.4], [10627.7, 3818.2], [16379.0, 2011.7], [18143.8, 623.0],
	[-18301.3, 9481.2], [-13367.3, 9908.0], [-11819.6, 5697.0], [-8615.7, 9045.1], [-6085.0, 8496.6], [-2760.6, 6661.2],
	[1649.0, 6422.9], [5613.5, 5675.0], [8410.8, 7887.9], [11476.0, 8087.7], [15107.9, 5409.2], [18861.2, 6458.7],
	[-16968.0, 12861.5], [-15895.4, 11069.1], [-12817.4, 11269.3], [-8578.3, 11516.7], [-6188.5, 11967.0], [-1846.8, 11415.9],
	[1264.0, 13853.8], [6405.1, 11163.1], [9803.0, 14005.6], [11150.2, 10281.0], [13362.1, 10836.3], [17934.9, 10868.4],
	[-18359.0, 19292.5], [-16392.0, 16739.7], [-10093.7, 19260.3], [-8481.6, 19348.8], [-5592.0, 16706.9], [-1090.9, 19446.9],
	[1724.3, 18880.4], [4153.6, 18250.1], [7680.6, 17128.5], [12919.3, 18585.6], [15186.9, 17889.8], [18372.1, 16370.2],
];

/// Where the clouds were pictured from, in studs east and south of the camera's place.
#[rustfmt::skip]
const CLOUD_PLACES_FEW: [[f32; 2]; 24] = [
	[-15251.0, -11602.0], [-12116.1, -10017.2], [-5372.7, -13291.1], [611.9, -12422.6], [7675.3, -12934.4], [18163.0, -12340.6],
	[-17057.5, -1342.3], [-6747.3, -8844.1], [-3220.7, -418.4], [4927.7, -5557.9], [8697.3, -469.7], [13900.8, -2394.4],
	[-14378.3, 1577.0], [-11154.2, 3053.6], [-3052.8, 3670.0], [5957.9, 9246.3], [8774.5, 8947.8], [13797.4, 969.1],
	[-15565.8, 17990.7], [-7872.3, 19919.8], [-935.2, 12664.1], [4951.9, 19246.5], [7290.6, 14944.3], [14361.9, 11431.0],
];

static CLOUDS_COVER_0_6: Shot = Shot::installed_at("doc-clouds-cover-0-6", [0.0, 3.0, 0.0], [0.0, 20.0, -35.0], 70.0, (640, 360), 21);

/// Decides "Clouds.Cover 0.6". Clouds under Workspace.Terrain, seen by the camera looking up at 26 degrees at ClockTime
/// 14, from 96 places up to 20,000 studs away: Roblox's clouds stand elsewhere every minute, and what stays is how much
/// of the sky they cover. Levels: the mean of the sky over all the pictures. Recording:
/// automation/3d-light/doc-clouds-cover-0-6/2026-12-24-074444-a3195d and 2026-12-24-085646-1cab63 (studio-automation),
/// the mean of both. Needs Roblox's default sky from an install.
#[test]
#[ignore = "known failing: 1 of 1 differ: rows 0..288: [128.0, 181.7, 207.3], Studio [133.82, 187.135, 210.392]"]
fn recorded_clouds_cover_0_6() {
	CLOUDS_COVER_0_6.shows_from_places(&CLOUD_PLACES_MANY, &[(0..288, [133.82, 187.135, 210.392])]);
}

static CLOUDS_DENSITY_0_2_COVER_1: Shot = Shot::installed_at("doc-clouds-density-0-2-cover-1", [0.0, 3.0, 0.0], [0.0, 20.0, -35.0], 70.0, (640, 360), 21);

/// Decides "Clouds.Density 0.2". Clouds under Workspace.Terrain, seen by the camera looking up at 26 degrees at ClockTime
/// 14, from 24 places up to 20,000 studs away: Roblox's clouds stand elsewhere every minute, and what stays is how much
/// of the sky they cover, all of it at Cover 1. Levels: the means of four bands of the sky over all the pictures.
/// Recording: automation/3d-light/doc-clouds-density-0-2-cover-1/2026-12-24-075116-af65bd and 2026-12-24-085506-d55cf7
/// (studio-automation), the mean of both. Needs Roblox's default sky from an install.
#[test]
#[ignore = "known failing: 4 of 4 differ: rows 0..72: [169.7, 178.1, 198.9], Studio [180.893, 189.854, 207.061]; rows 72..144: [168.4, 179.2, 199.4], Studio [176.39, 187.959, 205.565]; rows 144..216: [166.8, 180.0, 199.7], Studio [172.163, 186.511, 204.347]; and more"]
fn recorded_clouds_density_0_2() {
	CLOUDS_DENSITY_0_2_COVER_1.shows_from_places(&CLOUD_PLACES_FEW, &[(0..72, [180.893, 189.854, 207.061]), (72..144, [176.39, 187.959, 205.565]), (144..216, [172.163, 186.511, 204.347]), (216..288, [170.019, 185.914, 203.76])]);
}

static CLOUDS_COLOR_RED_COVER_1: Shot = Shot::installed_at("doc-clouds-color-red-cover-1", [0.0, 3.0, 0.0], [0.0, 20.0, -35.0], 70.0, (640, 360), 21);

/// Decides "Clouds.Color red". Clouds under Workspace.Terrain, seen by the camera looking up at 26 degrees at ClockTime
/// 14, from 24 places up to 20,000 studs away: Roblox's clouds stand elsewhere every minute, and what stays is how much
/// of the sky they cover, all of it at Cover 1. Levels: the means of four bands of the sky over all the pictures.
/// Recording: automation/3d-light/doc-clouds-color-red-cover-1/2026-12-24-075253-d20a44 and 2026-12-24-085349-536693
/// (studio-automation), the mean of both. Needs Roblox's default sky from an install.
#[test]
fn recorded_clouds_color_red() {
	CLOUDS_COLOR_RED_COVER_1.shows_from_places(&CLOUD_PLACES_FEW, &[(0..72, [156.463, 0.0, 0.0]), (72..144, [156.219, 0.0, 0.0]), (144..216, [156.04, 0.0, 0.0]), (216..288, [156.033, 0.309, 0.309])]);
}
