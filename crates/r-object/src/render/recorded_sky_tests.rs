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
static AUDIT_SKY_SKY_STARCOUNT_0: Shot = Shot::installed("audit-sky-sky-starcount-0", [0.0, 50.0, 0.0], [6.48, 56.48, -3.99], 70.0);
static AUDIT_SKY_SKY_STARCOUNT_3000: Shot = Shot::installed("audit-sky-sky-starcount-3000", [0.0, 50.0, 0.0], [6.48, 56.48, -3.99], 70.0);
static AUDIT_SKY_SKY_STARCOUNT_5000: Shot = Shot::installed("audit-sky-sky-starcount-5000", [0.0, 50.0, 0.0], [6.48, 56.48, -3.99], 70.0);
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

static CLOUDS_COVER_0_3: Shot = Shot::installed("audit-clouds-clouds-cover-0-3", [0.0, 3.0, 0.0], [0.0, 20.0, -35.0], 70.0);
static CLOUDS_COVER_1: Shot = Shot::installed("audit-clouds-clouds-cover-1", [0.0, 3.0, 0.0], [0.0, 20.0, -35.0], 70.0);

/// Decides "Sky.SunAngularSize 5". Sky.SunAngularSize: the perceived angular size of the sun in degrees. Points: middle;
/// 1.5 degrees from the middle (+1.5, +0); 1.5 degrees from the middle (+0, -1.5); 5 degrees from the middle (+5, +0); 5
/// degrees from the middle (+0, +5); 6.5 degrees from the middle (+6.5, +0); 6.5 degrees from the middle (+0, +6.5).
/// Recording: automation/3d-light/audit-sky-sky-sunangularsize-5/2026-12-18-160853-cf6971 (studio-automation, take 1 read).
/// Needs Roblox's default sky from an install.
/// Not measured: both recordings lack measured frame times and need independent replacements.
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
/// 27.3 degrees from the middle (+27.3, +0).
/// Recording: automation/3d-light/audit-sky-sky-sunangularsize-21/2026-12-18-154913-be828d (studio-automation, take 1
/// read).
/// Needs Roblox's default sky from an install.
/// Not measured: both recordings lack measured frame times and need independent replacements.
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
/// Recording: automation/3d-light/audit-sky-sky-sunangularsize-60/2026-12-18-160901-694fd9 (studio-automation, take 1
/// read).
/// Needs Roblox's default sky from an install.
/// Not measured: both recordings lack measured frame times and need independent replacements.
#[test]
fn recorded_sky_sunangularsize_60() {
	AUDIT_SKY_SKY_SUNANGULARSIZE_60.shows(&[
		([1440, 810], [249.0, 253.0, 254.0]),
		([1816, 810], [148.75, 200.625, 222.375]),
		([1440, 1186], [172.0625, 218.5, 234.3125]),
		([2191, 810], [87.4375, 168.3125, 208.0]),
	]);
}

/// Decides "Sky.MoonAngularSize 5". Sky.MoonAngularSize: the perceived angular size of the moon in degrees. Points: middle;
/// 1.5 degrees from the middle (+1.5, +0); 1.5 degrees from the middle (+0, -1.5); 5 degrees from the middle (+5, +0); 5
/// degrees from the middle (+0, +5); 6.5 degrees from the middle (+6.5, +0); 6.5 degrees from the middle (+0, +6.5).
/// Recording: automation/3d-light/audit-sky-sky-moonangularsize-5/2026-12-18-154824-d5666d (studio-automation, take 1
/// read).
/// Needs Roblox's default sky from an install.
/// Not measured: both recordings lack measured frame times and need independent replacements.
#[ignore = "known failing: 3 of 7 differ: [1440,810] [171.0, 171.0, 171.0], Studio [181.25, 181.25, 181.25]; [1470,810] [109.4, 109.4, 109.4], Studio [119.8125, 119.8125, 119.8125]"]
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
/// middle; 3.3 degrees from the middle (+3.3, +0); 3.3 degrees from the middle (+0, -3.3); 11 degrees from the middle (+11,
/// +0); 11 degrees from the middle (+0, +11); 14.3 degrees from the middle (+14.3, +0); 14.3 degrees from the middle (+0,
/// +14.3).
/// Recording: automation/3d-light/audit-sky-sky-moonangularsize-11/2026-12-18-154808-063df7 (studio-automation, take 1
/// read).
/// Needs Roblox's default sky from an install.
/// Not measured: both recordings lack measured frame times and need independent replacements.
#[ignore = "known failing: 3 of 7 differ: [1440,810] [173.2, 173.2, 173.2], Studio [182.9375, 182.9375, 182.9375]; [1507,810] [110.5, 110.5, 110.5], Studio [120.4375, 120.4375, 120.4375]"]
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
/// +0).
/// Recording: automation/3d-light/audit-sky-sky-moonangularsize-40/2026-12-18-154816-b0888f (studio-automation, take 1
/// read).
/// Needs Roblox's default sky from an install.
/// Not measured: both recordings lack measured frame times and need independent replacements.
#[ignore = "known failing: 3 of 4 differ: [1440,810] [175.2, 175.2, 175.2], Studio [184.9375, 184.9375, 184.9375]; [1686,810] [107.0, 107.0, 107.0], Studio [117.0, 117.0, 117.0]"]
#[test]
fn recorded_sky_moonangularsize_40() {
	AUDIT_SKY_SKY_MOONANGULARSIZE_40.shows(&[
		([1440, 810], [184.9375, 184.9375, 184.9375]),
		([1686, 810], [117.0, 117.0, 117.0]),
		([1440, 1056], [181.1875, 181.1875, 181.1875]),
		([2191, 810], [0.0, 0.0, 0.0]),
	]);
}

/// Decides "Sky.StarCount 0". Sky.StarCount: the number of stars shown. Points: middle; 13.4164 degrees from the middle
/// (-12, +6); 16.1245 degrees from the middle (+14, -8); 12.083 degrees from the middle (+5, +11); 23.3238 degrees from the
/// middle (-20, -12).
/// Recording: automation/3d-light/audit-sky-sky-starcount-0/2026-12-18-154849-ceffcd (studio-automation, take 1 read).
/// Needs Roblox's default sky from an install.
/// Not measured: both recordings lack measured frame times and need independent replacements.
#[test]
fn recorded_sky_starcount_0() {
	AUDIT_SKY_SKY_STARCOUNT_0.shows(&[
		([1440, 810], [0.0, 0.0, 0.0]),
		([1194, 688], [0.0, 0.0, 0.0]),
		([1728, 973], [0.0, 0.0, 0.0]),
		([1541, 585], [0.0, 0.0, 0.0]),
		([1019, 1056], [0.0, 0.0, 0.0]),
	]);
}

/// Decides "Sky.StarCount 3000". Sky.StarCount: the number of stars shown. Points: middle; 13.4164 degrees from the middle
/// (-12, +6); 16.1245 degrees from the middle (+14, -8); 12.083 degrees from the middle (+5, +11); 23.3238 degrees from the
/// middle (-20, -12).
/// Recording: automation/3d-light/audit-sky-sky-starcount-3000/2026-12-18-154857-801a07 (studio-automation, take 1 read).
/// Needs Roblox's default sky from an install.
/// Not measured: both recordings lack measured frame times and need independent replacements.
#[test]
fn recorded_sky_starcount_3000() {
	AUDIT_SKY_SKY_STARCOUNT_3000.shows(&[
		([1440, 810], [0.0, 0.0, 0.0]),
		([1194, 688], [0.0, 0.0, 0.0]),
		([1728, 973], [0.0, 0.0, 0.0]),
		([1541, 585], [0.0, 0.0, 0.0]),
		([1019, 1056], [0.0, 0.0, 0.0]),
	]);
}

/// Decides "Sky.StarCount 5000". Sky.StarCount: the number of stars shown. Points: middle; 13.4164 degrees from the middle
/// (-12, +6); 16.1245 degrees from the middle (+14, -8); 12.083 degrees from the middle (+5, +11); 23.3238 degrees from the
/// middle (-20, -12).
/// Recording: automation/3d-light/audit-sky-sky-starcount-5000/2026-12-18-154905-e0521b (studio-automation, take 1 read).
/// Needs Roblox's default sky from an install.
/// Not measured: both recordings lack measured frame times and need independent replacements.
#[test]
fn recorded_sky_starcount_5000() {
	AUDIT_SKY_SKY_STARCOUNT_5000.shows(&[
		([1440, 810], [0.0, 0.0, 0.0]),
		([1194, 688], [0.0, 0.0, 0.0]),
		([1728, 973], [0.0, 0.0, 0.0]),
		([1541, 585], [0.0, 0.0, 0.0]),
		([1019, 1056], [0.0, 0.0, 0.0]),
	]);
}

/// Decides "Sky.CelestialBodiesShown false". Sky.CelestialBodiesShown: whether the sun, moon and stars show. Points:
/// middle; 13.4164 degrees from the middle (-12, +6); 16.1245 degrees from the middle (+14, -8); 12.083 degrees from the
/// middle (+5, +11); 23.3238 degrees from the middle (-20, -12).
/// Recording: automation/3d-light/audit-sky-sky-celestialbodiesshown-false/2026-12-18-154800-bfe355 (studio-automation,
/// take 1 read).
/// Needs Roblox's default sky from an install.
/// Not measured: both recordings lack measured frame times and need independent replacements.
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

/// Decides "Atmosphere.Density 0". Atmosphere.Density: the amount of particles in the air, which hides far objects and the
/// sky behind them. Points: pillar 20 studs away; pillar 50 studs away; pillar 100 studs away; pillar 200 studs away;
/// pillar 400 studs away; pillar 700 studs away; sky 3 degrees up; sky 8 degrees up; sky 18 degrees up.
/// Recording: automation/3d-light/audit-atmosphere-atmosphere-density-0/2026-12-18-143213-327f64 and
/// 2026-12-18-160419-0c8be1 (studio-automation, take 1 read).
/// Needs Roblox's default sky from an install.
/// Not measured: both recordings lack measured frame times and need independent replacements.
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
/// pillar 400 studs away; pillar 700 studs away; sky 3 degrees up; sky 8 degrees up; sky 18 degrees up.
/// Recording: automation/3d-light/audit-atmosphere-atmosphere-density-0-3/2026-12-18-143213-b48075 and
/// 2026-12-18-160411-e22d5e (studio-automation, take 1 read).
/// Needs Roblox's default sky from an install.
/// Not measured: both recordings lack measured frame times and need independent replacements.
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
/// pillar 400 studs away; pillar 700 studs away; sky 3 degrees up; sky 8 degrees up; sky 18 degrees up.
/// Recording: automation/3d-light/audit-atmosphere-atmosphere-density-0-6/2026-12-18-143213-eb3517 and
/// 2026-12-18-160403-fae8ef (studio-automation, take 1 read).
/// Needs Roblox's default sky from an install.
/// Not measured: both recordings lack measured frame times and need independent replacements.
#[ignore = "known failing: 1 of 9 differ: [1557,839] [119.4, 188.0, 204.0], Studio [122.0, 187.9375, 203.0]"]
#[test]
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

/// Decides "Atmosphere.Density 1". Atmosphere.Density: the amount of particles in the air, which hides far objects and the
/// sky behind them. Points: pillar 20 studs away; pillar 50 studs away; pillar 100 studs away; pillar 200 studs away;
/// pillar 400 studs away; pillar 700 studs away; sky 3 degrees up; sky 8 degrees up; sky 18 degrees up.
/// Recording: automation/3d-light/audit-atmosphere-atmosphere-density-1/2026-12-18-143213-ad1b5e and
/// 2026-12-18-160355-9f8ed9 (studio-automation, take 1 read).
/// Needs Roblox's default sky from an install.
/// Not measured: both recordings lack measured frame times and need independent replacements.
#[ignore = "known failing: 3 of 9 differ: [1175,839] [130.9, 191.0, 206.0], Studio [124.5, 191.0, 206.0]; [1366,839] [121.1, 192.0, 207.9], Studio [117.0, 192.0, 207.0]"]
#[test]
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

/// Decides "Atmosphere.Offset 0". Atmosphere.Offset: how light passes between camera and sky: more gives distant objects a
/// silhouette against it. Points: pillar 20 studs away; pillar 50 studs away; pillar 100 studs away; pillar 200 studs away;
/// pillar 400 studs away; pillar 700 studs away; sky 3 degrees up; sky 8 degrees up; sky 18 degrees up.
/// Recording: automation/3d-light/audit-atmosphere-atmosphere-offset-0/2026-12-18-154735-8c8fb3 (studio-automation, take 1
/// read).
/// Needs Roblox's default sky from an install.
/// Not measured: both recordings lack measured frame times and need independent replacements.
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

/// Decides "Atmosphere.Offset 0.5". Atmosphere.Offset: how light passes between camera and sky: more gives distant objects
/// a silhouette against it. Points: pillar 20 studs away; pillar 50 studs away; pillar 100 studs away; pillar 200 studs
/// away; pillar 400 studs away; pillar 700 studs away; sky 3 degrees up; sky 8 degrees up; sky 18 degrees up.
/// Recording: automation/3d-light/audit-atmosphere-atmosphere-offset-0-5/2026-12-18-154744-84cce4 (studio-automation, take
/// 1 read).
/// Needs Roblox's default sky from an install.
/// Not measured: both recordings lack measured frame times and need independent replacements.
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

/// Decides "Atmosphere.Offset 1". Atmosphere.Offset: how light passes between camera and sky: more gives distant objects a
/// silhouette against it. Points: pillar 20 studs away; pillar 50 studs away; pillar 100 studs away; pillar 200 studs away;
/// pillar 400 studs away; pillar 700 studs away; sky 3 degrees up; sky 8 degrees up; sky 18 degrees up.
/// Recording: automation/3d-light/audit-atmosphere-atmosphere-offset-1/2026-12-18-154752-5c2324 (studio-automation, take 1
/// read).
/// Needs Roblox's default sky from an install.
/// Not measured: both recordings lack measured frame times and need independent replacements.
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
/// studs away; pillar 50 studs away; pillar 100 studs away; pillar 200 studs away; pillar 400 studs away; pillar 700 studs
/// away; sky 3 degrees up; sky 8 degrees up; sky 18 degrees up.
/// Recording: automation/3d-light/audit-atmosphere-atmosphere-haze-0/2026-12-18-154711-6db006 (studio-automation, take 1
/// read).
/// Needs Roblox's default sky from an install.
/// Not measured: both recordings lack measured frame times and need independent replacements.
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

/// Decides "Atmosphere.Haze 2.5". Atmosphere.Haze: the haziness above the horizon and into the distance. Points: pillar 20
/// studs away; pillar 50 studs away; pillar 100 studs away; pillar 200 studs away; pillar 400 studs away; pillar 700 studs
/// away; sky 3 degrees up; sky 8 degrees up; sky 18 degrees up.
/// Recording: automation/3d-light/audit-atmosphere-atmosphere-haze-2-5/2026-12-18-154727-f9a8e8 (studio-automation, take 1
/// read).
/// Needs Roblox's default sky from an install.
/// Not measured: both recordings lack measured frame times and need independent replacements.
#[ignore = "known failing: 1 of 9 differ: [1557,839] [111.0, 135.4, 152.0], Studio [109.0625, 134.0, 149.0]"]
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
/// studs away; pillar 50 studs away; pillar 100 studs away; pillar 200 studs away; pillar 400 studs away; pillar 700 studs
/// away; sky 3 degrees up; sky 8 degrees up; sky 18 degrees up.
/// Recording: automation/3d-light/audit-atmosphere-atmosphere-haze-10/2026-12-18-154719-a87fab (studio-automation, take 1
/// read).
/// Needs Roblox's default sky from an install.
/// Not measured: both recordings lack measured frame times and need independent replacements.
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
/// away; pillar 50 studs away; pillar 100 studs away; pillar 200 studs away; pillar 400 studs away; pillar 700 studs away;
/// sky 3 degrees up; sky 8 degrees up; sky 18 degrees up.
/// Recording: automation/3d-light/audit-atmosphere-atmosphere-glare-0/2026-12-18-143213-f02d19 and 2026-12-18-160347-cbf95b
/// (studio-automation, take 1 read).
/// Needs Roblox's default sky from an install.
/// Not measured: both recordings lack measured frame times and need independent replacements.
#[ignore = "known failing: 1 of 9 differ: [1557,839] [113.0, 142.0, 159.0], Studio [111.875, 141.0, 156.875]"]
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
/// away; pillar 50 studs away; pillar 100 studs away; pillar 200 studs away; pillar 400 studs away; pillar 700 studs away;
/// sky 3 degrees up; sky 8 degrees up; sky 18 degrees up.
/// Recording: automation/3d-light/audit-atmosphere-atmosphere-glare-5/2026-12-18-154703-fd6cff (studio-automation, take 1
/// read).
/// Needs Roblox's default sky from an install.
/// Not measured: both recordings lack measured frame times and need independent replacements.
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
/// away; pillar 50 studs away; pillar 100 studs away; pillar 200 studs away; pillar 400 studs away; pillar 700 studs away;
/// sky 3 degrees up; sky 8 degrees up; sky 18 degrees up.
/// Recording: automation/3d-light/audit-atmosphere-atmosphere-glare-10/2026-12-18-154655-a588ec (studio-automation, take 1
/// read).
/// Needs Roblox's default sky from an install.
/// Not measured: both recordings lack measured frame times and need independent replacements.
#[ignore = "known failing: 1 of 9 differ: [1366,839] [191.1, 199.4, 207.4], Studio [190.1875, 198.375, 205.125]"]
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
/// studs away; pillar 50 studs away; pillar 100 studs away; pillar 200 studs away; pillar 400 studs away; pillar 700 studs
/// away; sky 3 degrees up; sky 8 degrees up; sky 18 degrees up.
/// Recording: automation/3d-light/audit-atmosphere-atmosphere-color-red/2026-12-18-143213-5b9775 and
/// 2026-12-18-160436-dd027b (studio-automation, take 1 read).
/// Needs Roblox's default sky from an install.
/// Not measured: both recordings lack measured frame times and need independent replacements.
#[test]
fn recorded_atmosphere_color_red() {
	AUDIT_ATMOSPHERE_ATMOSPHERE_COLOR_RED.shows(&[
		([976, 971], [130.0, 130.0, 131.0625]),
		([1175, 839], [128.375, 129.125, 133.0]),
		([1366, 839], [125.0, 126.625, 133.0]),
		([1557, 839], [117.875, 121.5625, 133.125]),
		([1748, 839], [116.0, 125.3125, 141.9375]),
		([1938, 839], [135.0625, 149.9375, 164.625]),
		([2159, 911], [122.0, 56.5, 64.5]),
		([2148, 792], [114.1875, 160.125, 182.4375]),
		([2126, 555], [98.125, 177.0, 206.0]),
	]);
}

/// Decides "Atmosphere.Decay blue". Atmosphere.Decay: the hue away from the sun; needs Haze and Glare over 0. Points:
/// pillar 20 studs away; pillar 50 studs away; pillar 100 studs away; pillar 200 studs away; pillar 400 studs away; pillar
/// 700 studs away; sky 3 degrees up; sky 8 degrees up; sky 18 degrees up.
/// Recording: automation/3d-light/audit-atmosphere-atmosphere-decay-blue/2026-12-18-143213-32e4d7 and
/// 2026-12-18-160427-078d9a (studio-automation, take 1 read).
/// Needs Roblox's default sky from an install.
/// Not measured: both recordings lack measured frame times and need independent replacements.
#[ignore = "known failing: 3 of 9 differ: [1748,839] [169.0, 193.0, 243.4], Studio [166.125, 191.0, 243.0]; [1938,839] [184.8, 210.5, 247.4], Studio [176.8125, 205.4375, 246.25]"]
#[test]
fn recorded_atmosphere_decay_blue() {
	AUDIT_ATMOSPHERE_ATMOSPHERE_DECAY_BLUE.shows(&[
		([976, 971], [135.0, 139.375, 177.75]),
		([1175, 839], [130.5625, 138.25, 191.0]),
		([1366, 839], [129.3125, 143.6875, 213.0]),
		([1557, 839], [132.8125, 157.0, 232.0]),
		([1748, 839], [166.125, 191.0, 243.0]),
		([1938, 839], [176.8125, 205.4375, 246.25]),
		([2159, 911], [224.0, 241.0, 255.0]),
		([2148, 792], [120.8125, 188.0, 235.125]),
		([2126, 555], [97.4375, 184.0, 215.0]),
	]);
}

/// Decides "Sky.SkyboxOrientation (0, 90, 0)". A Sky in Lighting with its default faces: SunAngularSize, MoonAngularSize,
/// CelestialBodiesShown, StarCount and SkyboxOrientation varied, camera low looking toward the sun or the moon. This scene:
/// Sky.SkyboxOrientation (0, 90, 0). Points: sky +0 degrees right, +12 up of the view's middle; sky -20 degrees right, +15
/// up of the view's middle; sky +22 degrees right, +10 up of the view's middle; sky -25 degrees right, +5 up of the view's
/// middle. Recording: automation/3d-light/audit-sky-sky-skyboxorientation-0-90-0/2026-12-18-154832-87675d and
/// 2026-12-18-162523-ab89d2 (studio-automation, take 1 read). Needs Roblox's default sky from an install.
/// Not measured: both recordings lack measured frame times and need independent replacements.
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
/// CelestialBodiesShown, StarCount and SkyboxOrientation varied, camera low looking toward the sun or the moon. This scene:
/// Sky.SkyboxOrientation (45, 0, 0). Points: sky +0 degrees right, +12 up of the view's middle; sky -20 degrees right, +15
/// up of the view's middle; sky +22 degrees right, +10 up of the view's middle; sky -25 degrees right, +5 up of the view's
/// middle. Recording: automation/3d-light/audit-sky-sky-skyboxorientation-45-0-0/2026-12-18-154840-b0bbc8 and
/// 2026-12-18-162515-5e3031 (studio-automation, take 1 read). Needs Roblox's default sky from an install.
/// Not measured: both recordings lack measured frame times and need independent replacements.
#[test]
fn recorded_sky_skyboxorientation_45_0_0() {
	SKY_SKYBOXORIENTATION_45_0_0.shows(&[
		([1440, 564], [122.0, 195.8125, 217.0]),
		([1019, 500], [144.8125, 201.5, 217.0]),
		([1907, 606], [100.0, 191.0, 217.0]),
		([901, 709], [104.0, 190.0625, 215.0]),
	]);
}

/// Decides "Clouds.Cover 0.3". Clouds under Workspace.Terrain: Cover 0.3, 0.6 and 1; Density 0.2 and 1; Color red; camera
/// looking up at 30 degrees at ClockTime 14. This scene: Clouds.Cover 0.3. Points: sky +0 degrees right, +0 up of the
/// view's middle; sky -25 degrees right, +10 up of the view's middle; sky +25 degrees right, +8 up of the view's middle;
/// sky -12 degrees right, -12 up of the view's middle; sky +15 degrees right, -14 up of the view's middle; sky +0 degrees
/// right, +18 up of the view's middle. Recording:
/// automation/3d-light/audit-clouds-clouds-cover-0-3/2026-12-18-161039-3905f0 and 2026-12-18-165208-be3e2f
/// (studio-automation, take 1 read). Needs Roblox's default sky from an install.
/// Not measured: both recordings lack measured frame times and need independent replacements.
#[ignore = "known failing: 1 of 6 differ: [901,606] [85.0, 168.0, 203.0], Studio [121.625, 183.625, 209.6875]"]
#[test]
fn recorded_clouds_cover_0_3() {
	CLOUDS_COVER_0_3.shows(&[
		([1440, 810], [90.25, 176.5625, 209.0]),
		([901, 606], [121.625, 183.625, 209.6875]),
		([1979, 647], [89.0, 173.0, 206.75]),
		([1194, 1056], [96.0, 189.0, 212.0]),
		([1750, 1098], [121.0625, 191.5, 211.4375]),
		([1440, 434], [88.6875, 163.4375, 200.75]),
	]);
}

/// Decides "Clouds.Cover 1". Clouds under Workspace.Terrain: Cover 0.3, 0.6 and 1; Density 0.2 and 1; Color red; camera
/// looking up at 30 degrees at ClockTime 14. This scene: Clouds.Cover 1. Points: sky +0 degrees right, +0 up of the view's
/// middle; sky -25 degrees right, +10 up of the view's middle; sky +25 degrees right, +8 up of the view's middle; sky -12
/// degrees right, -12 up of the view's middle; sky +15 degrees right, -14 up of the view's middle; sky +0 degrees right,
/// +18 up of the view's middle. Recording: automation/3d-light/audit-clouds-clouds-cover-1/2026-12-18-161055-e9811c and
/// 2026-12-18-165152-7a168d (studio-automation, take 1 read). Needs Roblox's default sky from an install.
/// Not measured: both recordings lack measured frame times and need independent replacements.
#[test]
fn recorded_clouds_cover_1() {
	CLOUDS_COVER_1.shows(&[
		([1440, 810], [156.0, 171.0, 194.0]),
		([901, 606], [156.0, 171.0, 193.0]),
		([1979, 647], [156.0, 171.0, 194.0]),
		([1194, 1056], [156.0, 173.0, 195.0]),
		([1750, 1098], [156.0, 173.0, 195.0]),
		([1440, 434], [156.0, 167.5, 192.0]),
	]);
}
