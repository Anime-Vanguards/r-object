//! Pacing requests by what Roblox says of its rate limits: the ones made with an Open Cloud API key
//! (documented as 1000 requests a minute per key owner) by one [`RateLimit`], all others by another.
//! Every request waits its turn here.
//!
//! - A reply's `x-ratelimit-remaining` and `x-ratelimit-reset` (seconds) say what is left of the
//!   window and when it starts again; each request sent counts against what is left until the next
//!   reply says otherwise, and none goes while nothing is left before the reset.
//! - A 429, or a 503 with a `Retry-After`, holds back every request until its `Retry-After`, else the
//!   window's reset, else for 1 s and some jitter, doubling with each one in a row; the request is then
//!   sent again ([`crate::http`]'s retries). Refusals of requests sent before the pause count as one.
//! - A wait no `Retry-After` asked for is a window (60 s) at most.
//! - The download ahead keeps a pause to its end. A window's requests wait [`PROBE_AFTER`] at most:
//!   then one of them goes (a probe) while the others wait for its answer. Another 429 pauses them
//!   again the same way; any other answer lets the window's requests go, while the pause still
//!   holds the download ahead. A pause cut short this way is told of once (on stderr).
//!
//! The state changes only through [`RateLimit::admit`] and [`RateLimit::observe`], which take the
//! time as an argument, so the rules are tested without waiting.
//!
//! The requests without a key share one [`RateLimit`] in a process ([`RateLimit::shared`]): every
//! [`crate::Assets`] made for Roblox's own services, and any other downloader in the program that asks
//! asset delivery or the CDN (r-interface's), so a limit one of them meets holds all of them.

use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, OnceLock};
use std::time::{Duration, Instant};

use parking_lot::Mutex;

/// The rate limit's window: the longest wait no `Retry-After` asked for.
pub(crate) const WINDOW: Duration = Duration::from_secs(60);
/// The longest `Retry-After` taken at its word.
const DAY: Duration = Duration::from_secs(24 * 3600);
/// The longest a window's request waits for a pause before one of them asks again: a long `Retry-After`
/// must not keep a game's assets away for an hour.
pub const PROBE_AFTER: Duration = Duration::from_secs(60);
/// A probe not answered in this long is taken as lost (its request failed): another may go.
const PROBE_LOST: Duration = Duration::from_secs(30);
/// How often a window's request looks whether the probe has been answered.
const PROBE_POLL: Duration = Duration::from_millis(100);

/// Whether a reply says to come back later.
pub(crate) fn limited(status: u16, retry_after: Option<Duration>) -> bool {
	status == 429 || (status == 503 && retry_after.is_some())
}

/// What a reply said of the rate limit.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct Headers {
	/// `x-ratelimit-remaining`: requests left in the window
	pub remaining: Option<u64>,
	/// `x-ratelimit-reset`: how long until the window starts again
	pub reset: Option<Duration>,
}

impl Headers {
	/// From a reply's headers (`header` answers one by its lowercase name). A value's leading number
	/// counts (`999`, `999, 1000;w=60`, `12.5`); anything else is not known.
	pub(crate) fn parse(header: impl Fn(&str) -> Option<String>) -> Headers {
		let leading = |value: String| -> Option<f64> {
			let value = value.trim().to_string();
			let end = value.find(|c: char| !(c.is_ascii_digit() || c == '.')).unwrap_or(value.len());
			value[..end].parse::<f64>().ok().filter(|number| number.is_finite() && *number >= 0.0)
		};
		Headers {
			remaining: header("x-ratelimit-remaining").and_then(leading).map(|number| number as u64),
			reset: header("x-ratelimit-reset").and_then(leading).map(|seconds| Duration::from_secs_f64(seconds.min(WINDOW.as_secs_f64()))),
		}
	}
}

#[derive(Debug, Default)]
struct State {
	/// No request before this (a 429)
	paused_until: Option<Instant>,
	/// Requests left in the window, as last said and counted down since
	remaining: Option<u64>,
	/// When the window starts again
	reset_at: Option<Instant>,
	/// 429s in a row
	refused: u32,
	/// When the last of them came: the refusal of a request sent before is the same burst
	refused_at: Option<Instant>,
	/// When a window's request may go as the probe during the pause
	probe_at: Option<Instant>,
	/// The probe on its way, since
	probing: Option<Instant>,
	/// The probe was answered with no limit: a window's requests go while the pause lasts
	through: bool,
}

/// The pace requests share.
#[derive(Debug)]
pub struct RateLimit {
	state: Mutex<State>,
	/// Requests that wait for a limit to pass, or were sent again after one ([`RateLimit::waiting`])
	waiting: AtomicUsize,
	/// [`PROBE_AFTER`] (shorter in tests)
	probe_after: Duration,
}

impl Default for RateLimit {
	fn default() -> Self {
		Self { state: Mutex::default(), waiting: AtomicUsize::new(0), probe_after: PROBE_AFTER }
	}
}

/// A request counted as waiting for a rate limit while this lives ([`RateLimit::waiting`]).
#[derive(Debug)]
pub struct Waiting<'a>(&'a AtomicUsize);

impl Drop for Waiting<'_> {
	fn drop(&mut self) {
		self.0.fetch_sub(1, Ordering::AcqRel);
	}
}

impl RateLimit {
	/// The process's pace of the requests to Roblox without an API key, public or with the account.
	/// One whose window's requests probe a pause after `probe_after` rather than [`PROBE_AFTER`].
	#[cfg(test)]
	pub(crate) fn probing_after(probe_after: Duration) -> Self {
		Self { probe_after, ..Self::default() }
	}

	/// One whose every pause is waited out to its end: the API key's, whose limit is its own quota.
	pub(crate) fn never_probed() -> Self {
		Self { probe_after: DAY, ..Self::default() }
	}

	pub fn shared() -> Arc<RateLimit> {
		static SHARED: OnceLock<Arc<RateLimit>> = OnceLock::new();
		SHARED.get_or_init(Arc::default).clone()
	}

	/// Counts a request as waiting for a limit until the guard drops: one that met a limit and is not yet
	/// answered. Background downloads hold back while any is ([`RateLimit::awaited`]).
	pub fn waiting(&self) -> Waiting<'_> {
		self.waiting.fetch_add(1, Ordering::AcqRel);
		Waiting(&self.waiting)
	}

	/// Whether a request that met a limit is still to be answered.
	pub fn awaited(&self) -> bool {
		self.waiting.load(Ordering::Acquire) > 0
	}

	/// [`RateLimit::observe`] of a reply whose `x-ratelimit-*` headers are not read: a 429, or a 503
	/// with a `Retry-After`, pauses every request; any other answer ends a run of them.
	pub fn observe_status(&self, sent: Instant, now: Instant, status: u16, retry_after: Option<Duration>, jitter: f64) {
		self.observe(sent, now, status, &Headers::default(), retry_after, jitter);
	}

	/// How long a request at `now` must wait first; `None`: it may go now, and is counted against what
	/// is left of the window. `ahead`: one of the download ahead, which waits a pause out to its end; a
	/// window's waits [`PROBE_AFTER`] at most, and may be the probe.
	pub fn admit(&self, now: Instant, ahead: bool) -> Option<Duration> {
		let mut state = self.state.lock();
		if let Some(wait) = state.wait(now, ahead) {
			return Some(wait);
		}
		if state.paused_until.is_some_and(|until| until > now) {
			// a window's request in a pause: the probe, unless one went through
			if !state.through {
				state.probing = Some(now);
			}
		} else {
			(state.paused_until, state.probe_at, state.probing, state.through) = (None, None, None, false);
		}
		if state.remaining == Some(0) {
			// a new window: what is left of it is not known until a reply says
			(state.remaining, state.reset_at) = (None, None);
		}
		if let Some(remaining) = state.remaining.as_mut() {
			*remaining -= 1;
		}
		None
	}

	/// Whether a request at `now` would have to wait (`ahead`: one of the download ahead, [`RateLimit::admit`]).
	pub fn paused(&self, now: Instant, ahead: bool) -> bool {
		self.state.lock().wait(now, ahead).is_some()
	}

	/// Takes in what a reply with `status` received at `now`, to a request sent at `sent`, said
	/// ([`Headers`], `Retry-After`). `jitter` (0 to 1) lengthens a pause whose end it did not say by up
	/// to a quarter.
	pub(crate) fn observe(&self, sent: Instant, now: Instant, status: u16, headers: &Headers, retry_after: Option<Duration>, jitter: f64) {
		let mut state = self.state.lock();
		if let Some(remaining) = headers.remaining {
			state.remaining = Some(remaining);
			// nothing left and no reset said: try again in a second (a 429 then backs off further)
			let reset = headers.reset.or((remaining == 0).then_some(Duration::from_secs(1)));
			state.reset_at = reset.map(|reset| now + reset.min(WINDOW));
		}
		let same_burst = state.refused_at.is_some_and(|at| sent < at);
		let limited = limited(status, retry_after);
		if !same_burst {
			state.refused = if limited { state.refused + 1 } else { 0 };
			state.refused_at = if limited { Some(now) } else { state.refused_at };
		}
		if !limited {
			// the probe's answer: the window's requests go
			if state.probing.is_some_and(|since| sent >= since) {
				(state.probing, state.through) = (None, true);
			}
			return;
		}
		let wait = match retry_after.map(|wait| wait.min(DAY)).or(headers.reset) {
			Some(wait) => wait,
			// the burst's first refusal has set the pause
			None if same_burst => return,
			None => Duration::from_secs(1 << (state.refused - 1).min(6)).min(WINDOW).mul_f64(1.0 + jitter / 4.0),
		};
		let paused = state.paused_until.is_some_and(|until| until > now);
		if wait > self.probe_after && !paused {
			eprintln!(
				"r-object-assets: Roblox asked to wait {} s before more downloads (Retry-After); the download ahead waits it out, a window's files ask again after {} s",
				wait.as_secs(),
				self.probe_after.as_secs()
			);
		}
		let until = now + wait;
		state.paused_until = Some(state.paused_until.filter(|_| paused).map_or(until, |paused| paused.max(until)));
		(state.probe_at, state.probing, state.through) = (Some(now + wait.min(self.probe_after)), None, false);
	}
}

impl State {
	/// How long a request at `now` waits: for a pause (to its end ahead, else until the probe may go or has
	/// been answered), else for the window's reset.
	fn wait(&self, now: Instant, ahead: bool) -> Option<Duration> {
		let reset = self.reset_at.filter(|at| self.remaining == Some(0) && *at > now).map(|at| at - now);
		let paused = self.paused_until.filter(|until| *until > now).and_then(|until| match () {
			_ if ahead => Some(until - now),
			_ if self.through => None,
			_ => match (self.probe_at.filter(|at| *at > now), self.probing.filter(|since| now < *since + PROBE_LOST)) {
				(Some(at), _) => Some(at - now),
				(None, Some(since)) => Some(PROBE_POLL.min(since + PROBE_LOST - now)),
				(None, None) => None,
			},
		});
		paused.or(reset)
	}
}

#[cfg(test)]
mod tests {
	use super::*;

	/// [`RateLimit::observe`] of a request answered as it was sent, without jitter.
	fn observe(limit: &RateLimit, now: Instant, status: u16, headers: &Headers, retry_after: Option<Duration>) {
		limit.observe(now, now, status, headers, retry_after, 0.0);
	}

	fn headers(remaining: Option<u64>, reset: Option<u64>) -> Headers {
		Headers { remaining, reset: reset.map(Duration::from_secs) }
	}

	#[test]
	fn reads_the_leading_number() {
		let parse = |remaining: &str, reset: &str| {
			let (remaining, reset) = (remaining.to_string(), reset.to_string());
			Headers::parse(move |name| match name {
				"x-ratelimit-remaining" => Some(remaining.clone()),
				"x-ratelimit-reset" => Some(reset.clone()),
				_ => None,
			})
		};
		assert_eq!(parse("999", "37"), headers(Some(999), Some(37)));
		assert_eq!(parse(" 12, 1000;w=60", "2.5"), Headers { remaining: Some(12), reset: Some(Duration::from_millis(2500)) });
		// a reset beyond the window (or a timestamp) is a window at most
		assert_eq!(parse("0", "1763560000"), headers(Some(0), Some(60)));
		assert_eq!(parse("many", "-1"), Headers::default());
		assert_eq!(Headers::parse(|_| None), Headers::default());
	}

	#[test]
	fn nothing_left_waits_for_the_reset() {
		let limit = RateLimit::default();
		let t0 = Instant::now();
		// nothing said yet: every request goes
		assert_eq!(limit.admit(t0, true), None);
		assert_eq!(limit.admit(t0, true), None);
		// two left for 10 s: two go, the third waits for the reset
		observe(&limit, t0, 200, &headers(Some(2), Some(10)), None);
		assert_eq!(limit.admit(t0, true), None);
		assert_eq!(limit.admit(t0 + Duration::from_secs(1), true), None);
		assert_eq!(limit.admit(t0 + Duration::from_secs(4), true), Some(Duration::from_secs(6)));
		// a new window: requests go until a reply says what is left
		assert_eq!(limit.admit(t0 + Duration::from_secs(10), true), None);
		assert_eq!(limit.admit(t0 + Duration::from_secs(10), true), None);
		// nothing left and no reset said: a second
		observe(&limit, t0, 200, &headers(Some(0), None), None);
		assert_eq!(limit.admit(t0, true), Some(Duration::from_secs(1)));
		// a reply saying more is left lets requests go again
		observe(&limit, t0, 200, &headers(Some(500), Some(30)), None);
		assert_eq!(limit.admit(t0, true), None);
	}

	#[test]
	fn a_long_pause_holds_the_download_ahead_to_its_end_and_a_window_for_a_minute_and_a_probe() {
		let limit = RateLimit::default();
		let t0 = Instant::now();
		let at = |seconds: u64| t0 + Duration::from_secs(seconds);
		observe(&limit, t0, 429, &Headers::default(), Some(Duration::from_secs(3600)));
		assert_eq!((limit.admit(at(1), true), limit.admit(at(1), false)), (Some(Duration::from_secs(3599)), Some(Duration::from_secs(59))));
		// a minute on: one of the window's requests goes, the others wait for its answer
		assert_eq!(limit.admit(at(60), false), None);
		assert_eq!(limit.admit(at(60), false), Some(PROBE_POLL));
		assert!(limit.paused(at(60), false) && limit.paused(at(60), true));
		// another 429: the window waits a minute more, then probes again
		limit.observe(at(60), at(61), 429, &Headers::default(), Some(Duration::from_secs(3600)), 0.0);
		assert_eq!(limit.admit(at(62), false), Some(Duration::from_secs(59)));
		assert_eq!(limit.admit(at(121), false), None);
		// its answer lets the window's requests go; the download ahead waits to the pause's end
		limit.observe(at(121), at(122), 200, &Headers::default(), None, 0.0);
		assert_eq!((limit.admit(at(122), false), limit.admit(at(122), false)), (None, None));
		assert!(!limit.paused(at(122), false));
		assert_eq!(limit.admit(at(122), true), Some(Duration::from_secs(3661 - 122)));
		assert_eq!(limit.admit(at(3661), true), None);
		// a probe whose answer never comes: another goes once it is taken as lost
		let lost = RateLimit::default();
		observe(&lost, t0, 429, &Headers::default(), Some(Duration::from_secs(3600)));
		assert_eq!(lost.admit(at(60), false), None);
		assert_eq!(lost.admit(at(89), false), Some(PROBE_POLL));
		assert_eq!(lost.admit(at(90), false), None);
		// a short one is the same for both
		let short = RateLimit::default();
		observe(&short, t0, 429, &Headers::default(), Some(Duration::from_secs(5)));
		assert_eq!((short.admit(at(1), false), short.admit(at(1), true)), (Some(Duration::from_secs(4)), Some(Duration::from_secs(4))));
		assert_eq!((short.admit(at(5), false), short.admit(at(5), false), short.admit(at(5), true)), (None, None, None));
	}

	#[test]
	fn a_429_holds_every_request_back() {
		let limit = RateLimit::default();
		let t0 = Instant::now();
		// Retry-After first
		observe(&limit, t0, 429, &headers(Some(0), Some(20)), Some(Duration::from_secs(5)));
		assert_eq!(limit.admit(t0 + Duration::from_secs(1), true), Some(Duration::from_secs(4)));
		// then the reset of the window (nothing left until then)
		assert_eq!(limit.admit(t0 + Duration::from_secs(5), true), Some(Duration::from_secs(15)));
		assert_eq!(limit.admit(t0 + Duration::from_secs(20), true), None);

		// with neither: 1 s, doubling with each 429 in a row, a window at most
		let limit = RateLimit::default();
		let mut now = t0;
		for (refusal, wait) in [1, 2, 4, 8, 16, 32, 60, 60].into_iter().enumerate() {
			observe(&limit, now, 429, &Headers::default(), None);
			assert_eq!(limit.admit(now, true), Some(Duration::from_secs(wait)), "429 number {}", refusal + 1);
			now += Duration::from_secs(wait);
			assert_eq!(limit.admit(now, true), None);
		}
		// an answer ends the run
		observe(&limit, now, 200, &Headers::default(), None);
		observe(&limit, now, 429, &Headers::default(), None);
		assert_eq!(limit.admit(now, true), Some(Duration::from_secs(1)));
		// a later, shorter pause never shortens one already set
		observe(&limit, now, 429, &Headers::default(), Some(Duration::ZERO));
		assert_eq!(limit.admit(now, true), Some(Duration::from_secs(1)));
		// a Retry-After beyond the window is kept too
		let limit = RateLimit::default();
		observe(&limit, t0, 429, &Headers::default(), Some(Duration::from_secs(3600)));
		assert_eq!(limit.admit(t0, true), Some(Duration::from_secs(3600)));
		assert!(limit.paused(t0, true) && !limit.paused(t0 + Duration::from_secs(3600), true));
	}

	#[test]
	fn a_burst_of_429s_is_one() {
		let limit = RateLimit::default();
		let t0 = Instant::now();
		let (second, none) = (Duration::from_secs(1), Headers::default());
		// sixteen requests sent together, all refused: a second's pause, not a minute's
		for reply in 0..16 {
			limit.observe(t0, t0 + Duration::from_millis(100 + reply), 429, &none, None, 0.0);
		}
		assert_eq!(limit.admit(t0 + Duration::from_millis(100), true), Some(second));
		// one of them answered late ends nothing: the next refusal doubles the pause
		limit.observe(t0, t0 + second, 200, &none, None, 0.0);
		let t1 = t0 + 2 * second;
		limit.observe(t1, t1, 429, &none, None, 1.0);
		assert_eq!(limit.admit(t1, true), Some(Duration::from_millis(2500)), "doubled, and a quarter longer at most");
		// a Retry-After in the burst is kept, though another reply had none
		limit.observe(t0, t1, 429, &none, Some(9 * second), 0.0);
		assert_eq!(limit.admit(t1, true), Some(9 * second));
		// a refusal that comes after a later request was answered
		let t2 = t1 + 10 * second;
		limit.observe(t2, t2, 200, &none, None, 0.0);
		limit.observe(t0, t2, 429, &none, None, 0.0);
		assert_eq!(limit.admit(t2, true), None);
		// a 503 is a rate limit when it says when to come back
		let limit = RateLimit::default();
		limit.observe(t0, t0, 503, &none, None, 0.0);
		assert_eq!(limit.admit(t0, true), None);
		limit.observe(t0, t0, 503, &none, Some(second), 0.0);
		assert_eq!(limit.admit(t0, true), Some(second));
	}
}
