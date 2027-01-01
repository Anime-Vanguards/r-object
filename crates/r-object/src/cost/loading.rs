//! What a timeline's textures cost when they come back (`timeline.json`'s `loading` and its frames' `loadingMs`, on `--preset desktop`): a
//! client holds its pictures as large as the views have asked for so far (`cost/memory.rs`), keeps [`KEPT_BYTES`] of those nothing in the world
//! shows any more, the last to leave longest, and loads the rest again when their parts return, which takes render CPU for seconds
//! (notes/cost.md "Loading again").
//!
//! How long a map was away hardly counts ([`SHORT_SECONDS`]), but how much left with it and after it. What the client had loaded before
//! the timeline's first moment isn't known here: a map that first comes into the world later costs what loading one for the first time does.
//! One the client had until the timeline began, as a battle's map before an ultimate, costs as one that returns.

use std::collections::VecDeque;

use serde::Serialize;

/// The texture memory a client keeps for what has left the world (client 0.751: 62.7 to 64.0 MB after groups of Decals left).
pub const KEPT_BYTES: u64 = 64 << 20;
/// Render CPU ms every frame takes more until all of a map is back: 5.2 to 5.8 from the first frame on in every second showing of a map that nine
/// plays of three recordings looked at (client 0.751, 60 frames a second), and single frames of 10 to 150 at moments no two plays share.
pub const FRAME_MS: f64 = 5.4;
/// How long that goes on, whatever has to load: 3.2 to 3.75 s, also where the map had left again after 1.4 to 2.4 s. One map that came back 23
/// times out of sight stood up like that nine times and took the same or less in fewer frames the others: 341 to 2,092 ms in all, 1,130 in the middle.
const SECONDS: f64 = 3.4;
/// What has to load again for that: 29 to 62 MB in the maps whose second showing slowed every frame. How much less is still enough isn't known.
const MAP_BYTES: u64 = 12 << 20;
/// What a frame takes more while a map loads for the first time or wants less than [`MAP_BYTES`], ms: .4 to 1.2 at the median frame of the first
/// seconds, on a PC with nothing else to do. (On one at its limit a first showing stands up as a return does.)
const LIGHT_FRAME_MS: f64 = 0.6;
/// All of that and its single long frames, ms of render CPU a MB: 338 to 517 for 31 to 33 MB in the eight lighter ones of ten returns.
const LIGHT_MB_MS: f64 = 13.7;
/// When the last of it is back, seconds after the map: 3.8 to 4.9 in those 23.
const BACK_SECONDS: f64 = 4.3;
/// How long a graphics card works on the pictures of a map that came into the world, whatever it had left ([`super::prices::Card::loading_ms`]): the
/// first two half seconds of six arrivals in four recordings stood .2 to .24 ms over what the frames draw, the third .04.
const CARD_SECONDS: f64 = 0.8;
/// How far the worst single frame stood over the calm, ms, over ten returns of 32 MB.
const WORST_FRAME: [f64; 2] = [24.0, 72.0];
/// Less than this is left out: single images of an effect, not a map.
const LEAST_BYTES: u64 = 1 << 20;
/// Parts that make a map of what comes into the world at one moment. The recordings' maps have 760 to 903 and slow every frame; their
/// effects bring up to 219 parts and 40 MB of textures at once, and no frame after them stands up.
const MAP_PARTS: usize = 300;
/// How long a map has to have stood in the world for its next showing to be the dear kind: after 1.4, 2.4 and more it was in every play, after
/// 1.06 it came as for the first time.
const KNOWN_SECONDS: f64 = 1.2;
/// And how long it has to have been away: nine returns after 1.0 to 1.06 s, of two maps, slowed no frame for long, though 31 to 38 MB came with
/// them; from 2 s on they are of both kinds in a bare place, and of the dear one in a game's recordings (10 to 18 s).
const SHORT_SECONDS: f64 = 1.5;
const MB: f64 = 1048576.0;

/// Textures that came into the world at one moment and had to be loaded for it.
#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Return {
	/// When, in the timeline's seconds.
	pub time: f64,
	/// Whether it is a map the timeline shows for the first time, or one that had stood there for less than [`KNOWN_SECONDS`].
	pub first: bool,
	/// How long the first of them to leave was away; for a map's first showing the time since the timeline's start.
	pub away: f64,
	/// Parts that came into the world with them. Fewer than a map's slow no frame.
	pub parts: u64,
	/// Textures loaded and their bytes at the sizes asked for so far, and those that were still there.
	pub textures: u64,
	pub bytes: u64,
	pub kept_bytes: u64,
	/// Render CPU ms each of the slowed frames takes more, and all of them, 60 a second (a first showing's with its single long frames).
	pub frame_ms: f64,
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

/// Textures without a map that a timeline shows for the first time after its first moment.
#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FirstLoad {
	pub time: f64,
	pub textures: u64,
	pub bytes: u64,
}

/// The textures a client holds from one moment on.
#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Holding {
	pub time: f64,
	/// Those in the world, as large as the views have asked for so far, and what is kept of the others.
	pub bytes: u64,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LoadingReport {
	pub kept_limit_bytes: u64,
	pub returns: Vec<Return>,
	/// Not priced.
	pub first_loads: Vec<FirstLoad>,
	/// The memory of the world's textures (none of a GUI's) once all that was asked for has loaded, where it changes by a hundredth and more.
	pub held: Vec<Holding>,
}

/// The textures in the world from one moment on, by index and in order, with the parts that came into it then (a moment that changes no texture
/// is left out), and how large the views asked for each.
#[derive(Clone, Debug, Default)]
pub struct Moments {
	at: Vec<(f64, Vec<usize>, usize)>,
	/// When a picture of which texture stood larger on the screen than ever before, and how large (pixels; 0: no view draws it).
	sizes: Vec<(f64, usize, f32)>,
	/// The last of those of each texture, less than 0 before the first.
	largest: Vec<f32>,
}

impl Return {
	/// `loads`: which textures, and how many bytes each.
	fn new(time: f64, first: bool, away: f64, parts: usize, mut loads: Vec<(usize, u64)>, kept_bytes: u64, textures: &[Loaded]) -> Self {
		let bytes = total(&loads);
		loads.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| textures[a.0].name.cmp(&textures[b.0].name)));
		let (frame_ms, seconds, cpu_ms) = if parts < MAP_PARTS {
			(0.0, 0.0, 0.0)
		} else if first || bytes < MAP_BYTES || away < SHORT_SECONDS {
			(LIGHT_FRAME_MS, BACK_SECONDS, (bytes as f64 / MB * LIGHT_MB_MS).max(BACK_SECONDS * 60.0 * LIGHT_FRAME_MS))
		} else {
			(FRAME_MS, SECONDS, SECONDS * 60.0 * FRAME_MS)
		};
		Self {
			time,
			first,
			away,
			parts: parts as u64,
			textures: loads.len() as u64,
			bytes,
			kept_bytes,
			frame_ms,
			cpu_ms: cpu_ms.round(),
			seconds,
			back_seconds: BACK_SECONDS,
			worst_frame_ms: WORST_FRAME,
			top: loads.iter().take(5).map(|&(texture, _)| textures[texture].name.clone()).collect(),
		}
	}
}

impl LoadingReport {
	/// Render CPU ms a frame at `time` takes more because textures are on their way.
	#[doc(hidden)]
	pub fn frame_ms(&self, time: f64) -> f64 {
		self.returns.iter().filter(|back| (back.time..back.time + back.seconds).contains(&time)).map(|back| back.frame_ms).fold(0.0, f64::max)
	}

	/// Whether a graphics card works on the pictures of a map at `time`.
	pub fn busies_card(&self, time: f64) -> bool {
		self.returns.iter().any(|back| back.parts >= MAP_PARTS as u64 && (back.time..back.time + CARD_SECONDS).contains(&time))
	}
}

impl Moments {
	/// `shown` in rising order, each once; `came`: the parts that weren't in the world the moment before.
	pub fn add(&mut self, time: f64, shown: Vec<usize>, came: usize) {
		// The merge in report must be able to consume the earlier timestamp.
		if !time.is_finite() {
			return;
		}
		if self.at.last().is_none_or(|(_, last, _)| *last != shown) {
			self.at.push((time, shown, came));
		}
	}

	/// How large a picture of `texture` stands on the screen at `time` (0: no view draws it, infinity: loaded whole), before [`Self::add`] of the
	/// same moment.
	pub fn size(&mut self, time: f64, texture: usize, pixels: f32) {
		/// What it has to grow by to count as larger.
		const GROWS: f32 = 1.02;
		if !time.is_finite() || pixels.is_nan() {
			return;
		}
		if self.largest.len() <= texture {
			self.largest.resize(texture + 1, -1.0);
		}
		let largest = &mut self.largest[texture];
		if *largest < 0.0 || pixels > *largest * GROWS {
			*largest = pixels;
			self.sizes.push((time, texture, pixels));
		}
	}

	/// Replace each look with its resident images. A shared image stays while any owner remains
	/// and takes the largest demand from any owner, even if a smaller one appears later.
	pub(super) fn by_image(self, images: &[Vec<usize>]) -> Self {
		let mut out = Self::default();
		for (time, look, pixels) in self.sizes {
			for &image in &images[look] {
				out.size(time, image, pixels);
			}
		}
		for (time, looks, came) in self.at {
			let mut shown: Vec<_> = looks.into_iter().flat_map(|look| images[look].iter().copied()).collect();
			shown.sort_unstable();
			shown.dedup();
			out.add(time, shown, came);
		}
		out
	}

	/// Whether the world still shows this texture at the latest moment.
	#[doc(hidden)]
	pub fn shows(&self, texture: usize) -> bool {
		self.at.last().is_some_and(|(_, shown, _)| shown.binary_search(&texture).is_ok())
	}

	/// The parts that came at the latest moment that changed a texture.
	#[doc(hidden)]
	pub fn came(&self) -> usize {
		self.at.last().map_or(0, |(_, _, came)| *came)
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
	/// By how large a picture of it stands on the screen: from more than so many pixels on these bytes, the smallest first, whose pixels don't
	/// count. None: it isn't counted.
	pub steps: Vec<(f32, Vec<u64>)>,
}

impl Loaded {
	/// Each image's bytes where a picture stands `pixels` large.
	fn images(&self, pixels: f32) -> &[u64] {
		self.steps.iter().rev().find(|(from, _)| *from < pixels).or(self.steps.first()).map_or(&[], |(_, images)| images)
	}

	fn bytes(&self, pixels: f32) -> u64 {
		self.images(pixels).iter().sum()
	}

	/// What goes of it, loaded for `pixels`, where `over` bytes have to: whole images, in an order of the client's own, so on average half an image
	/// more, a large one the likelier; a single one whole.
	fn leaving(&self, pixels: f32, over: u64) -> u64 {
		let images = self.images(pixels);
		let bytes: u64 = images.iter().sum();
		if images.iter().filter(|&&image| image > 0).count() < 2 {
			return bytes;
		}
		let squares: f64 = images.iter().map(|&image| (image as f64).powi(2)).sum();
		over.saturating_add((squares / bytes as f64 * 0.5) as u64).min(bytes)
	}
}

#[derive(Clone, Copy, PartialEq)]
enum State {
	/// Not in the timeline yet.
	New,
	/// In the world since then, with so many of its bytes loaded at that moment.
	Shown(f64, u64),
	/// Out of the world since then.
	Out(f64),
}

fn total(loads: &[(usize, u64)]) -> u64 {
	loads.iter().map(|(_, bytes)| bytes).sum()
}

/// Drops images of `queue`'s looks, the first to leave first, until what is `held` of them all comes to no more than [`KEPT_BYTES`]. Each was loaded
/// for `pixels`.
fn drop_over(queue: &mut VecDeque<usize>, held: &mut [u64], textures: &[Loaded], pixels: &[f32]) {
	let mut over = queue.iter().map(|&texture| held[texture]).sum::<u64>().saturating_sub(KEPT_BYTES);
	while over > 0
		&& let Some(&texture) = queue.front()
	{
		let lost = textures[texture].leaving(pixels[texture], over).min(held[texture]);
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
	// how large the views have asked for each so far, also before it left, and the bytes of that
	let mut pixels = vec![0.0f32; textures.len()];
	let mut wanted: Vec<u64> = textures.iter().map(|texture| texture.bytes(0.0)).collect();
	// out of the world and still in memory, whole or in part, the first to leave first; and how much of each is
	let mut kept: VecDeque<usize> = VecDeque::new();
	let mut held = vec![0; textures.len()];
	// how long each has stood in the world at one time, at most
	let mut stood = vec![0.0f64; textures.len()];
	let mut last: &[usize] = &[];
	let start = moments.at.first().map_or(0.0, |(time, ..)| *time);
	let (mut sizes, mut worlds) = (moments.sizes.iter().peekable(), moments.at.iter().enumerate().peekable());
	while let Some(time) = [sizes.peek().map(|size| size.0), worlds.peek().map(|(_, world)| world.0)].into_iter().flatten().reduce(f64::min) {
		while let Some(&(_, texture, size)) = sizes.next_if(|size| size.0 <= time) {
			pixels[texture] = size;
			wanted[texture] = textures[texture].bytes(size);
		}
		if let Some((at, (_, shown, came))) = worlds.next_if(|(_, world)| world.0 <= time) {
			let (mut again, mut new, mut still, mut away) = (Vec::new(), Vec::new(), 0, 0.0f64);
			// of what comes again, the bytes of those that had hardly been there
			let mut hardly = 0;
			for &texture in shown {
				match states[texture] {
					State::Shown(..) => {}
					State::New => {
						// (what the first moment shows is there, and has been)
						states[texture] = if at > 0 { State::Shown(time, 0) } else { State::Shown(f64::NEG_INFINITY, wanted[texture]) };
						new.push((texture, wanted[texture]));
					}
					State::Out(left) => {
						kept.retain(|&other| other != texture);
						let here = std::mem::take(&mut held[texture]);
						states[texture] = State::Shown(time, here);
						still += here;
						if here < wanted[texture] {
							again.push((texture, wanted[texture] - here));
							hardly += if stood[texture] < KNOWN_SECONDS { wanted[texture] - here } else { 0 };
							away = away.max(time - left);
						}
					}
				}
			}
			for &texture in last.iter().filter(|texture| shown.binary_search(texture).is_err()) {
				let there = match states[texture] {
					State::Shown(since, there) if there < wanted[texture] => there + ((wanted[texture] - there) as f64 * ((time - since) / BACK_SECONDS).min(1.0)) as u64,
					_ => wanted[texture],
				};
				if let State::Shown(since, _) = states[texture] {
					stood[texture] = stood[texture].max(time - since);
				}
				states[texture] = State::Out(time);
				kept.push_back(texture);
				held[texture] = there;
			}
			drop_over(&mut kept, &mut held, textures, &pixels);
			last = shown;
			if hardly > total(&again) / 2 {
				new.append(&mut again);
			}
			let (back, fresh) = (total(&again) >= LEAST_BYTES, at > 0 && total(&new) >= LEAST_BYTES);
			if fresh && !back && *came >= MAP_PARTS {
				out.returns.push(Return::new(time, true, time - start, *came, new, still, textures));
			} else if fresh {
				out.first_loads.push(FirstLoad { time, textures: new.len() as u64, bytes: total(&new) });
			}
			if back {
				out.returns.push(Return::new(time, false, away, *came, again, still, textures));
			}
		}
		let bytes = last.iter().map(|&texture| wanted[texture]).chain(kept.iter().map(|&texture| held[texture])).sum::<u64>();
		if out.held.last().is_none_or(|last| bytes.abs_diff(last.bytes) > last.bytes / 100) {
			out.held.push(Holding { time, bytes });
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
			let textures = format!("{} textures, {:.1} MB", back.textures, back.bytes as f64 / MB);
			let what = if back.first {
				format!("a map's first showing at t={:.2}s: {textures}", back.time)
			} else {
				let kept = back.kept_bytes as f64 / MB;
				let limit = loading.kept_limit_bytes >> 20;
				format!("loading again at t={:.2}s: {textures}, away {:.1} s ({kept:.1} MB more were still in memory: a client keeps {limit} MB of what has left)", back.time, back.away)
			};
			if back.frame_ms == 0.0 {
				return format!("{what}: too few parts came with them to slow the frames");
			}
			let mut line = format!(
				"{what}: {} ms of render CPU a frame for {:.1} s ({:.0} in all), single frames {:.0} to {:.0} ms longer; all there after {:.1} s",
				back.frame_ms, back.seconds, back.cpu_ms, back.worst_frame_ms[0], back.worst_frame_ms[1], back.back_seconds
			);
			if back.first {
				line += &format!(" (one the client had until the timeline began comes back at {FRAME_MS} ms a frame for {SECONDS:.1} s)");
			}
			line
		})
		.collect();
	if !loading.first_loads.is_empty() {
		let bytes: u128 = loading.first_loads.iter().map(|load| u128::from(load.bytes)).sum();
		out.push(format!(
			"shown for the first time after the start: {:.1} MB of textures at {} moments (not priced: they may have been loaded before)",
			bytes as f64 / MB,
			loading.first_loads.len()
		));
	}
	if let Some(most) = loading.held.iter().max_by_key(|held| held.bytes).filter(|most| most.bytes > 0) {
		out.push(format!("textures a client holds: {:.1} MB at most, at t={:.2}s", most.bytes as f64 / MB, most.time));
	}
	out
}

#[cfg(test)]
mod tests {
	use super::*;

	fn whole(name: &str, images: Vec<u64>) -> Loaded {
		Loaded { name: name.into(), steps: vec![(0.0, images)] }
	}

	fn textures(megabytes: &[f64]) -> Vec<Loaded> {
		megabytes.iter().enumerate().map(|(at, size)| whole(&format!("t{at:02}"), vec![(size * MB) as u64])).collect()
	}

	fn moments(steps: &[(f64, std::ops::Range<usize>)]) -> Moments {
		let (mut out, mut last) = (Moments::default(), 0..0);
		for (time, shown) in steps {
			// (ten parts for each of a map's images)
			out.add(*time, shown.clone().collect(), shown.clone().filter(|image| !last.contains(image)).count() * 10);
			last = shown.clone();
		}
		out
	}

	#[test]
	fn invalid_samples_do_not_block_the_next_moment() {
		let mut seen = Moments::default();
		for time in [f64::NAN, f64::INFINITY, f64::NEG_INFINITY] {
			seen.size(time, 0, f32::INFINITY);
			seen.add(time, vec![0], 1);
		}
		seen.size(0.0, 0, f32::NAN);
		assert!(seen.at.is_empty() && seen.sizes.is_empty() && seen.largest.is_empty());
		seen.size(1.0, 0, 50.0);
		seen.add(1.0, vec![0], 1);
		seen.size(2.0, 0, f32::INFINITY);
		let image = Loaded { name: "image".into(), steps: vec![(0.0, vec![8]), (100.0, vec![64])] };
		assert_eq!(report(&seen, &[image]).held, [Holding { time: 1.0, bytes: 8 }, Holding { time: 2.0, bytes: 64 }]);
	}

	/// A battle map's 36 looks of 2.67 MB out of client 0.751's world ten times, for 1 to 8 s: 32 MB loaded again each time.
	#[test]
	fn a_map_loads_again_what_is_over_the_64_mb_a_client_keeps() {
		let map = textures(&[8.0 / 3.0; 36]);
		for away in [2.0, 4.0, 8.0] {
			let loading = report(&moments(&[(0.0, 0..36), (5.0, 0..0), (5.0 + away, 0..36)]), &map);
			assert_eq!(loading.returns.len(), 1);
			let back = &loading.returns[0];
			assert_eq!((back.time, back.away, back.first), (5.0 + away, away, false));
			assert!((back.bytes as f64 / MB - 32.0).abs() < 0.01 && (back.kept_bytes as f64 / MB - 64.0).abs() < 0.01, "{back:?}");
			// the client's 23 took 1,130 ms in the middle, and 4.32 s until all was back
			assert!((back.cpu_ms / 1130.0 - 1.0).abs() < 0.05 && (3.2..3.75).contains(&back.seconds) && (back.back_seconds / 4.32 - 1.0).abs() < 0.05, "{back:?}");
			let slowed = [away + 4.9, away + 5.0, away + 8.3, away + 8.5].map(|time| loading.frame_ms(time));
			assert_eq!(slowed, [0.0, FRAME_MS, FRAME_MS, 0.0]);
			let held: Vec<_> = loading.held.iter().map(|held| (held.time, (held.bytes as f64 / MB).round())).collect();
			assert_eq!(held, [(0.0, 96.0), (5.0, 64.0), (5.0 + away, 96.0)]);
		}
		// after one second four of four, and five plays of a recording with another map, were of the light kind
		let loading = report(&moments(&[(0.0, 0..36), (5.0, 0..0), (6.0, 0..36)]), &map);
		assert!(lines(&loading)[0].contains("12 textures, 32.0 MB, away 1.0 s"));
		assert_eq!((loading.returns[0].first, loading.frame_ms(6.1)), (false, LIGHT_FRAME_MS));
	}

	#[test]
	fn large_byte_comparisons_keep_their_strict_thresholds() {
		let bytes = 1u64 << 63;
		let map = [whole("large", vec![bytes])];
		let steps = [(0.0, 0..0), (1.0, 0..1), (1.0, 0..0), (2.0, 0..1)];
		let loading = report(&moments(&steps), &map);
		assert_eq!(loading.held.iter().map(|h| h.bytes).collect::<Vec<_>>(), [0, bytes, 0, bytes]);
		assert!(loading.returns.is_empty());
		assert_eq!(loading.first_loads.iter().map(|load| load.time).collect::<Vec<_>>(), [1.0, 2.0]);
		assert!(lines(&loading)[0].contains("17592186044416.0 MB"));

		let small = [whole("base", vec![100]), whole("one", vec![1]), whole("two", vec![1])];
		let loading = report(&moments(&[(0.0, 0..1), (1.0, 0..2), (2.0, 0..3)]), &small);
		assert_eq!(loading.held, [Holding { time: 0.0, bytes: 100 }, Holding { time: 2.0, bytes: 102 }]);
	}

	/// The recordings of an ultimate begin without the battle's map. On a PC with nothing else to do its first showing took .4 to 1.0 ms a frame
	/// more in all plays but two of about twenty, its second 5 in every one. What comes in without a map is only listed.
	#[test]
	fn a_maps_first_showing_takes_far_less_than_its_return() {
		let map = textures(&[8.0 / 3.0; 36]);
		let loading = report(&moments(&[(0.0, 0..0), (3.0, 0..36), (9.0, 0..0), (12.0, 0..36)]), &map);
		let returns: Vec<_> = loading.returns.iter().map(|back| (back.time, back.first, back.textures, back.parts, back.away)).collect();
		assert_eq!(returns, [(3.0, true, 36, 360, 3.0), (12.0, false, 12, 360, 3.0)]);
		assert!(loading.first_loads.is_empty());
		assert_eq!([2.9, 3.1, 7.2, 7.4, 12.1].map(|time| loading.frame_ms(time)), [0.0, LIGHT_FRAME_MS, LIGHT_FRAME_MS, 0.0, FRAME_MS]);
		assert!(lines(&loading)[0].starts_with("a map's first showing at t=3.00s: 36 textures, 96.0 MB: 0.6 ms"));
		let loading = report(&moments(&[(0.0, 0..0), (3.0, 0..15)]), &map);
		assert!(loading.returns.is_empty() && loading.first_loads.len() == 1 && loading.frame_ms(3.1) == 0.0);
	}

	/// A place that had stood for a second before it left took no more on its next showing than a first one does; two that had for 1.4 and 2.4 s,
	/// a third and half of them loaded, were of the dear kind in every play.
	#[test]
	fn a_map_that_had_hardly_been_there_comes_for_the_first_time() {
		let map = textures(&[8.0 / 3.0; 36]);
		let shown = |seconds: f64| report(&moments(&[(0.0, 0..0), (3.0, 0..36), (3.0 + seconds, 0..0), (13.0 + seconds, 0..36)]), &map);
		let returns = |loading: &LoadingReport| loading.returns.iter().map(|back| (back.first, (back.bytes as f64 / MB).round())).collect::<Vec<_>>();
		let loading = shown(1.0);
		assert_eq!(returns(&loading), [(true, 96.0), (true, 74.0)]);
		assert_eq!(loading.frame_ms(14.1), LIGHT_FRAME_MS);
		// a third and half of it there, all of that kept
		let loading = shown(BACK_SECONDS / 3.0);
		assert_eq!(returns(&loading), [(true, 96.0), (false, 64.0)]);
		assert_eq!(loading.frame_ms(14.5), FRAME_MS);
		assert_eq!(returns(&shown(BACK_SECONDS / 2.0)), [(true, 96.0), (false, 48.0)]);
		assert_eq!(returns(&shown(BACK_SECONDS)), [(true, 96.0), (false, 32.0)]);
	}

	/// Of a map a client holds no more than its views asked for, so little is over what it keeps.
	#[test]
	fn a_map_loads_again_what_the_views_had_asked_for() {
		let map: Vec<_> = (0..36).map(|at| Loaded { name: format!("t{at:02}"), steps: vec![(0.0, vec![2_744]), (100.0, vec![(2.0 * MB) as u64]), (400.0, vec![(8.0 * MB) as u64])] }).collect();
		// (which image, from when on, how many pixels large): all of them out of view, some seen, one looked at closely; then the map leaves and comes back
		let show = |sizes: &[(std::ops::Range<usize>, f64, f32)]| {
			let mut out = Moments::default();
			for (time, shown) in [(0.0, 0..36), (1.0, 0..36), (5.0, 0..0), (8.0, 0..36)] {
				for (texture, pixels) in sizes.iter().filter(|(_, from, _)| *from <= time).flat_map(|(these, _, pixels)| these.clone().map(|texture| (texture, *pixels))) {
					out.size(time, texture, pixels);
				}
				out.add(time, shown.clone().collect(), shown.len() * 10);
			}
			report(&out, &map)
		};
		let megabytes = |loading: &LoadingReport| loading.held.iter().map(|held| (held.time, (held.bytes as f64 / MB).round())).collect::<Vec<_>>();
		let loading = show(&[(0..36, 0.0, 0.0), (0..30, 1.0, 250.0)]);
		assert_eq!((loading.returns.len(), megabytes(&loading)), (0, vec![(0.0, 0.0), (1.0, 60.0)]), "all of it is kept");
		// (a size it once had it keeps, and one a hair larger is none)
		let loading = show(&[(0..36, 0.0, 0.0), (0..36, 1.0, 250.0), (0..36, 5.0, 90.0), (0..36, 8.0, 254.0)]);
		assert_eq!(megabytes(&loading), [(0.0, 0.0), (1.0, 72.0), (5.0, 64.0), (8.0, 72.0)]);
		assert_eq!((loading.returns[0].bytes, loading.returns[0].frame_ms), (8 << 20, LIGHT_FRAME_MS));
		let loading = show(&[(0..36, 0.0, 0.0), (0..36, 1.0, 250.0), (6..8, 1.0, 500.0)]);
		assert_eq!(megabytes(&loading), [(0.0, 0.0), (1.0, 84.0), (5.0, 64.0), (8.0, 84.0)]);
		assert_eq!((loading.returns[0].bytes, loading.returns[0].frame_ms), (20 << 20, FRAME_MS));
		// larger on its return than it ever was before: only that much more
		let loading = show(&[(0..10, 0.0, 250.0), (0..10, 8.0, 500.0)]);
		assert_eq!((loading.returns[0].bytes, loading.returns[0].kept_bytes >> 20), (60 << 20, 20));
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
		let mut map: Vec<_> = (0..17).map(|at| whole(&at.to_string(), look(1024))).collect();
		map.push(whole("last", vec![(95.057 * MB) as u64 - map.iter().map(|look| look.bytes(0.0)).sum::<u64>()]));
		let loading = report(&moments(&[(0.0, 0..18), (1.0, 0..0), (5.0, 0..18)]), &map);
		let back = &loading.returns[0];
		assert_eq!(back.bytes + back.kept_bytes, map.iter().map(|look| look.bytes(0.0)).sum::<u64>());
		let measured = [32.67, 31.10, 31.43, 31.43, 31.38, 31.01, 31.01, 31.43, 32.02, 31.43, 32.68, 31.06, 31.35, 32.35, 33.42, 32.00, 31.06, 31.43, 31.60, 31.84];
		let r3 = back.bytes as f64 / MB;
		assert!((r3 / 31.43 - 1.0).abs() < 0.02, "{r3}");
		assert_eq!(measured.into_iter().filter(|&mb| (r3 / mb - 1.0).abs() <= 0.05).count(), 19);
	}

	/// What is left of a look goes before what left after it.
	#[test]
	fn the_rest_of_a_look_leaves_first() {
		let look = |name: &str, images: &[f64]| whole(name, images.iter().map(|image| (image * MB) as u64).collect());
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
		assert!(loading.returns.is_empty() && loading.first_loads.is_empty());
		assert_eq!(lines(&loading), ["textures a client holds: 42.7 MB at most, at t=0.00s"]);
	}

	/// Three groups of 53 MB shown in turn: the last to leave is still there, the first is not.
	#[test]
	fn the_first_to_leave_is_dropped_first() {
		let groups = textures(&[16.0 / 3.0; 30]);
		let steps = [(0.0, 0..10), (10.0, 10..20), (20.0, 20..30), (30.0, 0..0), (40.0, 20..30)];
		let loading = report(&moments(&steps), &groups);
		assert!(loading.returns.is_empty(), "{:?}", loading.returns);
		assert_eq!(loading.first_loads.iter().map(|load| (load.time, load.textures)).collect::<Vec<_>>(), [(10.0, 10), (20.0, 10)]);
		let loading = report(&moments(&[&steps[..], &[(50.0, 0..10)]].concat()), &groups);
		assert_eq!((loading.returns[0].textures, loading.returns[0].time, loading.returns[0].away), (10, 50.0, 40.0));
	}
}
