//! What a timeline's textures cost when they come back (`timeline.json`'s `loading` and its frames' `loadingMs`, on `--preset desktop`): a
//! client keeps [`KEPT_BYTES`] of the textures nothing in the world shows any more, the last to leave longest, and loads the rest
//! again when their parts return, which takes render CPU for seconds (notes/cost.md "Loading again").
//!
//! How long a map was away doesn't count, only how much left with it and after it. What the client had loaded before
//! the timeline's first moment isn't known here, so a texture's first time in it is listed and not priced, unless a whole map comes with it
//! ([`MAP_PARTS`]): that one the client is taken to have had until the timeline began, as a battle's map before an ultimate.

use std::collections::VecDeque;

use serde::Serialize;

/// The texture memory a client keeps for what has left the world (client 0.751: 62.7 to 64.0 MB after groups of Decals left).
pub const KEPT_BYTES: u64 = 64 << 20;
/// Render CPU ms every frame takes more until all of it is back: 5.2 to 5.8 from the first frame on in all 17 returns of a map that nine
/// plays of three recordings looked at (client 0.751, 60 frames a second), and single frames of 10 to 150 at moments no two plays share.
pub const FRAME_MS: f64 = 5.4;
/// How long that goes on, whatever has to load: 3.2 to 3.75 s for the recordings' 33 and 38 MB, also where the map had left again after 1.4 to
/// 2.4 s. One map that came back 23 times out of sight stood up like that nine times and took the same or less in fewer frames the others:
/// 341 to 2,092 ms in all, 1,130 in the middle.
const SECONDS: f64 = 3.4;
/// When the last of it is back, seconds after the map: 3.8 to 4.9 in those 23.
const BACK_SECONDS: f64 = 4.3;
/// How far the worst single frame stood over the calm, ms, over ten returns of 32 MB.
const WORST_FRAME: [f64; 2] = [24.0, 72.0];
/// Returns of less than this are left out: single images of an effect, not a map.
const LEAST_BYTES: u64 = 1 << 20;
/// Parts that make a map of what comes into the world at one moment. The recordings' maps have 876 to 903 and slow every frame; their
/// effects bring up to 100 parts and 40 MB of textures at once, and no frame after them stands up.
const MAP_PARTS: usize = 200;
const MB: f64 = 1048576.0;

/// Textures that came into the world at one moment and had to be loaded for it.
#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Return {
	/// When, in the timeline's seconds.
	pub time: f64,
	/// How long the first of them to leave was away; for a map's first showing the time since the timeline's start.
	pub away: f64,
	/// Parts that came into the world with them. Fewer than a map's slow no frame.
	pub parts: u64,
	/// Textures loaded again and their bytes, and those that were still there.
	pub textures: u64,
	pub bytes: u64,
	pub kept_bytes: u64,
	/// Render CPU ms over the slowed frames, 60 of them a second, each of them by [`FRAME_MS`].
	pub cpu_ms: f64,
	/// Seconds of slowed frames.
	pub seconds: f64,
	/// Seconds until the last of them is back.
	pub back_seconds: f64,
	/// What the worst single frame takes more, ms: least and most.
	pub worst_frame_ms: [f64; 2],
	/// The largest of them.
	pub top: Vec<String>,
}

/// Textures a timeline shows for the first time after its first moment.
#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FirstLoad {
	pub time: f64,
	pub textures: u64,
	pub bytes: u64,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LoadingReport {
	pub kept_limit_bytes: u64,
	pub returns: Vec<Return>,
	/// Not priced: a client may have loaded them before the timeline starts.
	pub first_loads: Vec<FirstLoad>,
}

/// The textures in the world from one moment on, by index and in order, with the parts that came into it then; a moment that changes no texture
/// is left out.
#[derive(Clone, Debug, Default)]
pub struct Moments {
	at: Vec<(f64, Vec<usize>, usize)>,
	/// Parts in the world at the last moment given.
	parts: usize,
}

impl LoadingReport {
	/// Render CPU ms a frame at `time` takes more because textures are on their way back.
	#[doc(hidden)]
	pub fn frame_ms(&self, time: f64) -> f64 {
		let slows = |back: &Return| back.parts >= MAP_PARTS as u64 && (back.time..back.time + back.seconds).contains(&time);
		if self.returns.iter().any(slows) { FRAME_MS } else { 0.0 }
	}
}

impl Moments {
	/// `shown` in rising order, each once, in a world of `parts`.
	pub fn add(&mut self, time: f64, shown: Vec<usize>, parts: usize) {
		let came = parts.saturating_sub(std::mem::replace(&mut self.parts, parts));
		if self.at.last().is_none_or(|(_, last, _)| *last != shown) {
			self.at.push((time, shown, came));
		}
	}

	/// Whether the world still shows this texture at the latest moment.
	#[doc(hidden)]
	pub fn shows(&self, texture: usize) -> bool {
		self.at.last().is_some_and(|(_, shown, _)| shown.binary_search(&texture).is_ok())
	}

	/// The first moment with the most `bytes` in the world, and how many; none where nothing is ever shown.
	pub fn peak(&self, bytes: &[u64]) -> Option<(f64, u64)> {
		self.at
			.iter()
			.filter(|(_, shown, _)| !shown.is_empty())
			.map(|(time, shown, _)| (*time, shown.iter().map(|&texture| bytes[texture]).sum()))
			.fold(None, |best: Option<(f64, u64)>, at| if best.is_none_or(|best| at.1 > best.1) { Some(at) } else { best })
	}
}

/// What is loaded together for one look: its name and the bytes of each image it takes (none for one that didn't load).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Loaded {
	pub name: String,
	pub images: Vec<u64>,
}

impl Loaded {
	fn bytes(&self) -> u64 {
		self.images.iter().sum()
	}

	/// What goes of it where `over` bytes have to: whole images, in an order of the client's own, so on average half an image more, a large one
	/// the likelier; a single one whole.
	fn leaving(&self, over: u64) -> u64 {
		let bytes = self.bytes();
		if self.images.iter().filter(|&&image| image > 0).count() < 2 {
			return bytes;
		}
		let squares: f64 = self.images.iter().map(|&image| (image as f64).powi(2)).sum();
		over.saturating_add((squares / bytes as f64 * 0.5) as u64).min(bytes)
	}
}

#[derive(Clone, Copy, PartialEq)]
enum State {
	/// Not in the timeline yet.
	New,
	Shown,
	/// Out of the world since then.
	Out(f64),
}

/// Drops images of `queue`'s looks, the first to leave first, until what is `held` of them all comes to no more than [`KEPT_BYTES`].
fn drop_over(queue: &mut VecDeque<usize>, held: &mut [u64], textures: &[Loaded]) {
	let mut over = queue.iter().map(|&texture| held[texture]).sum::<u64>().saturating_sub(KEPT_BYTES);
	while over > 0
		&& let Some(&texture) = queue.front()
	{
		let lost = textures[texture].leaving(over).min(held[texture]);
		held[texture] -= lost;
		over = over.saturating_sub(lost);
		if held[texture] == 0 {
			queue.pop_front();
		}
	}
}

/// What `moments` load.
pub fn report(moments: &Moments, textures: &[Loaded]) -> LoadingReport {
	let mut out = LoadingReport { kept_limit_bytes: KEPT_BYTES, ..Default::default() };
	let mut states = vec![State::New; textures.len()];
	let sizes: Vec<u64> = textures.iter().map(Loaded::bytes).collect();
	// out of the world and still in memory, whole or in part, the first to leave first; and how much of each is
	let mut kept: VecDeque<usize> = VecDeque::new();
	let mut held = vec![0; textures.len()];
	let mut last: &[usize] = &[];
	let start = moments.at.first().map_or(0.0, |(time, ..)| *time);
	for (at, (time, shown, came)) in moments.at.iter().enumerate() {
		let (mut again, mut new, mut still, mut bytes) = (Vec::new(), Vec::new(), 0, 0);
		let mut away = 0.0f64;
		for &texture in shown {
			match std::mem::replace(&mut states[texture], State::Shown) {
				State::Shown => {}
				State::New => new.push(texture),
				State::Out(left) => {
					kept.retain(|&other| other != texture);
					let here = std::mem::take(&mut held[texture]);
					still += here;
					if here < sizes[texture] {
						bytes += sizes[texture] - here;
						away = away.max(time - left);
						again.push(texture);
					}
				}
			}
		}
		for &texture in last.iter().filter(|texture| shown.binary_search(texture).is_err()) {
			states[texture] = State::Out(*time);
			kept.push_back(texture);
			held[texture] = sizes[texture];
		}
		drop_over(&mut kept, &mut held, textures);
		last = shown;
		let size = |these: &[usize]| these.iter().map(|&texture| sizes[texture]).sum::<u64>();
		if at > 0 && *came >= MAP_PARTS && again.is_empty() && still == 0 && !new.is_empty() {
			// out of the world since the start: all but the last 64 MB of it was dropped
			away = away.max(time - start);
			let map = std::mem::take(&mut new);
			for &texture in &map {
				held[texture] = sizes[texture];
			}
			drop_over(&mut map.iter().copied().collect(), &mut held, textures);
			for texture in map {
				let here = std::mem::take(&mut held[texture]);
				still += here;
				if here < sizes[texture] {
					bytes += sizes[texture] - here;
					again.push(texture);
				}
			}
		}
		if at > 0 && size(&new) >= LEAST_BYTES {
			out.first_loads.push(FirstLoad { time: *time, textures: new.len() as u64, bytes: size(&new) });
		}
		if bytes >= LEAST_BYTES {
			again.sort_by(|&a, &b| sizes[b].cmp(&sizes[a]).then_with(|| textures[a].name.cmp(&textures[b].name)));
			out.returns.push(Return {
				time: *time,
				away,
				parts: *came as u64,
				textures: again.len() as u64,
				bytes,
				kept_bytes: still,
				cpu_ms: (SECONDS * 60.0 * FRAME_MS).round(),
				seconds: SECONDS,
				back_seconds: BACK_SECONDS,
				worst_frame_ms: WORST_FRAME,
				top: again.iter().take(5).map(|&texture| textures[texture].name.clone()).collect(),
			});
		}
	}
	out
}

/// The lines `analysis.txt` has of it.
pub fn lines(loading: &LoadingReport) -> Vec<String> {
	let mut out: Vec<String> = loading
		.returns
		.iter()
		.map(|back| {
			format!(
				"loading again at t={:.2}s: {} textures, {:.1} MB, away {:.1} s ({:.1} MB more were still in memory: a client keeps {} MB of what has left): {FRAME_MS} ms of render CPU a frame for {:.1} s ({:.0} in all), single frames {:.0} to {:.0} ms longer; all back after {:.1} s",
				back.time,
				back.textures,
				back.bytes as f64 / MB,
				back.away,
				back.kept_bytes as f64 / MB,
				loading.kept_limit_bytes >> 20,
				back.seconds,
				back.cpu_ms,
				back.worst_frame_ms[0],
				back.worst_frame_ms[1],
				back.back_seconds
			)
		})
		.collect();
	if !loading.first_loads.is_empty() {
		let bytes: u64 = loading.first_loads.iter().map(|load| load.bytes).sum();
		out.push(format!(
			"shown for the first time after the start: {:.1} MB of textures at {} moments (not priced: they may have been loaded before)",
			bytes as f64 / MB,
			loading.first_loads.len()
		));
	}
	out
}

#[cfg(test)]
mod tests {
	use super::*;

	fn textures(megabytes: &[f64]) -> Vec<Loaded> {
		megabytes.iter().enumerate().map(|(at, size)| Loaded { name: format!("t{at:02}"), images: vec![(size * MB) as u64] }).collect()
	}

	fn moments(steps: &[(f64, std::ops::Range<usize>)]) -> Moments {
		let mut out = Moments::default();
		for (time, shown) in steps {
			// (ten parts for each of a map's images)
			out.add(*time, shown.clone().collect(), shown.len() * 10);
		}
		out
	}

	/// A battle map's 36 looks of 2.67 MB out of client 0.751's world ten times, for 1 to 8 s: 32 MB loaded again each time.
	#[test]
	fn a_map_loads_again_what_is_over_the_64_mb_a_client_keeps() {
		let map = textures(&[8.0 / 3.0; 36]);
		for away in [1.0, 2.0, 8.0] {
			let loading = report(&moments(&[(0.0, 0..36), (5.0, 0..0), (5.0 + away, 0..36)]), &map);
			assert_eq!(loading.returns.len(), 1);
			let back = &loading.returns[0];
			assert_eq!((back.time, back.away), (5.0 + away, away));
			assert!((back.bytes as f64 / MB - 32.0).abs() < 0.01 && (back.kept_bytes as f64 / MB - 64.0).abs() < 0.01, "{back:?}");
			// the client's 23 took 1,130 ms in the middle, and 4.32 s until all was back
			assert!((back.cpu_ms / 1130.0 - 1.0).abs() < 0.05 && (3.2..3.75).contains(&back.seconds) && (back.back_seconds / 4.32 - 1.0).abs() < 0.05, "{back:?}");
			let slowed = [away + 4.9, away + 5.0, away + 8.3, away + 8.5].map(|time| loading.frame_ms(time));
			assert_eq!(slowed, [0.0, FRAME_MS, FRAME_MS, 0.0]);
		}
		assert!(lines(&report(&moments(&[(0.0, 0..36), (5.0, 0..0), (6.0, 0..36)]), &map))[0].contains("12 textures, 32.0 MB, away 1.0 s"));
	}

	/// The recordings of an ultimate begin without the battle's map, which the client had until then: its first showing slows their frames as
	/// its return does. What comes in without a map is only listed.
	#[test]
	fn a_maps_first_showing_is_a_return() {
		let map = textures(&[8.0 / 3.0; 36]);
		let loading = report(&moments(&[(0.0, 0..0), (3.0, 0..36), (5.0, 0..0), (9.0, 0..36)]), &map);
		let returns: Vec<_> = loading.returns.iter().map(|back| (back.time, back.textures, back.parts, back.away)).collect();
		assert_eq!(returns, [(3.0, 12, 360, 3.0), (9.0, 12, 360, 4.0)]);
		assert!(loading.first_loads.is_empty() && loading.frame_ms(3.1) == FRAME_MS);
		let loading = report(&moments(&[(0.0, 0..0), (3.0, 0..15)]), &map);
		assert!(loading.returns.is_empty() && loading.first_loads.len() == 1 && loading.frame_ms(3.1) == 0.0);
	}

	/// The 43 looks of a battle map, 95.06 MB in 122 images, back 20 times out of sight (the first return of a session aside): 31.01 to 33.42 MB,
	/// 31.43 in the middle. Its 64 MB stay whatever leaves first, so 31.06 have to go and half an image goes with them; whole looks in turn would
	/// be 33.3. (A look here: colour, normal, and metalness and roughness in one, of 1024 or 2048 pixels.)
	#[test]
	fn images_leave_one_by_one_until_the_rest_fits() {
		let look = |side: u64| {
			let opaque = (side * side / 2 * 4).div_ceil(3);
			vec![opaque, 2 * opaque, opaque]
		};
		let mut map: Vec<_> = (0..17).map(|at| Loaded { name: at.to_string(), images: look(1024) }).collect();
		map.push(Loaded { name: "last".into(), images: vec![(95.057 * MB) as u64 - map.iter().map(Loaded::bytes).sum::<u64>()] });
		let loading = report(&moments(&[(0.0, 0..18), (1.0, 0..0), (5.0, 0..18)]), &map);
		let back = &loading.returns[0];
		assert_eq!(back.bytes + back.kept_bytes, map.iter().map(Loaded::bytes).sum::<u64>());
		let measured = [32.67, 31.10, 31.43, 31.43, 31.38, 31.01, 31.01, 31.43, 32.02, 31.43, 32.68, 31.06, 31.35, 32.35, 33.42, 32.00, 31.06, 31.43, 31.60, 31.84];
		let r3 = back.bytes as f64 / MB;
		assert!((r3 / 31.43 - 1.0).abs() < 0.02, "{r3}");
		assert_eq!(measured.into_iter().filter(|&mb| (r3 / mb - 1.0).abs() <= 0.05).count(), 19);
	}

	/// What is left of a look goes before what left after it.
	#[test]
	fn the_rest_of_a_look_leaves_first() {
		let look = |name: &str, images: &[f64]| Loaded { name: name.into(), images: images.iter().map(|image| (image * MB) as u64).collect() };
		let map = [look("halved", &[10.0, 10.0, 10.0, 10.0]), look("other", &[30.0]), look("third", &[20.0])];
		// 70 MB out: 6 have to go, and 5 more on average
		let steps = [(0.0, 0..3), (1.0, 2..3), (2.0, 0..3)];
		let back = &report(&moments(&steps), &map).returns[0];
		assert_eq!((back.bytes, back.kept_bytes, back.textures), (11 << 20, 59 << 20, 1));
		// then 20 more
		let steps = [(0.0, 0..3), (1.0, 2..3), (2.0, 0..0), (3.0, 1..3), (4.0, 0..3)];
		let loading = report(&moments(&steps), &map);
		assert_eq!(loading.returns.iter().map(|back| (back.time, back.bytes, back.kept_bytes)).collect::<Vec<_>>(), [(4.0, 31 << 20, 9 << 20)]);
	}

	/// 32 images of 1024 x 1024 (43 MB) back after 4 s: the client's texture memory never moved.
	#[test]
	fn what_fits_in_the_kept_memory_is_not_loaded_again() {
		let loading = report(&moments(&[(0.0, 0..32), (1.0, 0..0), (5.0, 0..32)]), &textures(&[4.0 / 3.0; 32]));
		assert!(loading.returns.is_empty() && loading.first_loads.is_empty() && lines(&loading).is_empty());
	}

	/// Three groups of 53 MB shown in turn: the last to leave is still there, the first is not.
	#[test]
	fn the_first_to_leave_is_dropped_first() {
		let groups = textures(&[16.0 / 3.0; 30]);
		let steps = [(0.0, 0..10), (1.0, 10..20), (2.0, 20..30), (3.0, 0..0), (4.0, 20..30)];
		let loading = report(&moments(&steps), &groups);
		assert!(loading.returns.is_empty(), "{:?}", loading.returns);
		assert_eq!(loading.first_loads.iter().map(|load| (load.time, load.textures)).collect::<Vec<_>>(), [(1.0, 10), (2.0, 10)]);
		let loading = report(&moments(&[&steps[..], &[(5.0, 0..10)]].concat()), &groups);
		assert_eq!((loading.returns[0].textures, loading.returns[0].time, loading.returns[0].away), (10, 5.0, 4.0));
	}
}
