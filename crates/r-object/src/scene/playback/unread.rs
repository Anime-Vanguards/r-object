//! The warnings of a playback's values that change nothing ([`super::moved_property`]): each once, the first [`SHOWN`] of them and
//! how many more there are. A live scene keeps one as long as an action that gives it, so its warnings are those of its recording
//! resolved anew.

use std::collections::HashMap;

/// How many a scene names.
const SHOWN: usize = 100;
/// The most characters of a value a warning quotes.
const QUOTED: usize = 80;
/// A tween's place among the actions: after them.
const TWEEN: usize = usize::MAX;

#[derive(Clone, Debug)]
#[doc(hidden)]
pub struct Unread {
	/// Each warning, with the actions that give it (by their index in the playback, in order)
	given: HashMap<String, Vec<usize>>,
	/// The action (or [`TWEEN`]) whose values are read now
	reading: usize,
	/// What the scene says ([`Unread::settle`])
	lines: Vec<String>,
	stale: bool,
}

impl Default for Unread {
	fn default() -> Self {
		Self { given: HashMap::new(), reading: TWEEN, lines: Vec::new(), stale: false }
	}
}

impl Unread {
	/// The values read from here on are those of the playback's action `index`, or a tween's.
	pub fn reading(&mut self, index: Option<usize>) {
		self.reading = index.unwrap_or(TWEEN);
	}

	/// `value` (as messages quote it) is none of the values of `property` (its instance's path and its name).
	pub fn add(&mut self, property: &str, value: &str) {
		let cut = value.char_indices().nth(QUOTED).map(|(at, _)| at);
		let (value, dots) = cut.map_or((value, ""), |at| (&value[..at], "..."));
		self.give(format!("playback: {property}: {value}{dots} is not one of its values, so it changes nothing"));
	}

	/// `property` can't be tweened, `other` can.
	pub fn add_tween(&mut self, property: &str, other: &str) {
		self.give(format!("playback: {property} can't be tweened, so the tween changes nothing: tween its {other}"));
	}

	fn give(&mut self, warning: String) {
		let actions = self.given.entry(warning).or_default();
		if let Err(at) = actions.binary_search(&self.reading) {
			actions.insert(at, self.reading);
			self.stale |= at == 0;
		}
	}

	/// The playback's actions are now at `now` (by their index before; None: forgotten), and the warnings only forgotten ones gave go.
	pub fn forgot(&mut self, now: &[Option<usize>]) {
		self.given.retain(|_, actions| {
			actions.retain_mut(|index| match now.get(*index) {
				Some(&Some(moved)) => {
					*index = moved;
					true
				}
				Some(None) => {
					self.stale = true;
					false
				}
				None => true,
			});
			!actions.is_empty()
		});
		self.settle();
	}

	/// Makes the lines anew where a warning came, went or changed places: in the order of the actions that give them first, one
	/// action's by their text.
	pub fn settle(&mut self) {
		if !std::mem::take(&mut self.stale) {
			return;
		}
		let mut given: Vec<(usize, &String)> = self.given.iter().map(|(warning, actions)| (actions[0], warning)).collect();
		let more = given.len().saturating_sub(SHOWN);
		if more > 0 {
			given.select_nth_unstable(SHOWN);
			given.truncate(SHOWN);
		}
		given.sort_unstable();
		self.lines = given.into_iter().map(|(_, warning)| warning.clone()).collect();
		if more > 0 {
			let more = if more == 1 { "1 more value like these changes".to_string() } else { format!("{more} more values like these change") };
			self.lines.push(format!("playback: {more} nothing"));
		}
	}

	pub fn lines(&self) -> &[String] {
		&self.lines
	}
}
