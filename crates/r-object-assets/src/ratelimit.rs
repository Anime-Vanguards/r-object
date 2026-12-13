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
}

/// The pace requests share.
#[derive(Debug, Default)]
pub struct RateLimit {
	state: Mutex<State>,
	/// Requests that wait for a limit to pass, or were sent again after one ([`RateLimit::waiting`])
	waiting: AtomicUsize,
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
	/// is left of the window.
	pub fn admit(&self, now: Instant) -> Option<Duration> {
		let mut state = self.state.lock();
		if let Some(wait) = state.pause(now) {
			return Some(wait);
		}
		state.paused_until = None;
		if state.remaining == Some(0) {
			// a new window: what is left of it is not known until a reply says
			(state.remaining, state.reset_at) = (None, None);
		}
		if let Some(remaining) = state.remaining.as_mut() {
			*remaining -= 1;
		}
		None
	}

	/// Whether a request at `now` would have to wait.
	pub fn paused(&self, now: Instant) -> bool {
		self.state.lock().pause(now).is_some()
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
			return;
		}
		let wait = match retry_after.map(|wait| wait.min(DAY)).or(headers.reset) {
			Some(wait) => wait,
			// the burst's first refusal has set the pause
			None if same_burst => return,
			None => Duration::from_secs(1 << (state.refused - 1).min(6)).min(WINDOW).mul_f64(1.0 + jitter / 4.0),
		};
		let until = now + wait;
		state.paused_until = Some(state.paused_until.map_or(until, |paused| paused.max(until)));
	}
}

impl State {
	fn pause(&self, now: Instant) -> Option<Duration> {
		let reset = self.reset_at.filter(|at| self.remaining == Some(0) && *at > now);
		let until = self.paused_until.filter(|until| *until > now).or(reset)?;
		Some(until - now)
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
		assert_eq!(limit.admit(t0), None);
		assert_eq!(limit.admit(t0), None);
		// two left for 10 s: two go, the third waits for the reset
		observe(&limit, t0, 200, &headers(Some(2), Some(10)), None);
		assert_eq!(limit.admit(t0), None);
		assert_eq!(limit.admit(t0 + Duration::from_secs(1)), None);
		assert_eq!(limit.admit(t0 + Duration::from_secs(4)), Some(Duration::from_secs(6)));
		// a new window: requests go until a reply says what is left
		assert_eq!(limit.admit(t0 + Duration::from_secs(10)), None);
		assert_eq!(limit.admit(t0 + Duration::from_secs(10)), None);
		// nothing left and no reset said: a second
		observe(&limit, t0, 200, &headers(Some(0), None), None);
		assert_eq!(limit.admit(t0), Some(Duration::from_secs(1)));
		// a reply saying more is left lets requests go again
		observe(&limit, t0, 200, &headers(Some(500), Some(30)), None);
		assert_eq!(limit.admit(t0), None);
	}

	#[test]
	fn a_429_holds_every_request_back() {
		let limit = RateLimit::default();
		let t0 = Instant::now();
		// Retry-After first
		observe(&limit, t0, 429, &headers(Some(0), Some(20)), Some(Duration::from_secs(5)));
		assert_eq!(limit.admit(t0 + Duration::from_secs(1)), Some(Duration::from_secs(4)));
		// then the reset of the window (nothing left until then)
		assert_eq!(limit.admit(t0 + Duration::from_secs(5)), Some(Duration::from_secs(15)));
		assert_eq!(limit.admit(t0 + Duration::from_secs(20)), None);

		// with neither: 1 s, doubling with each 429 in a row, a window at most
		let limit = RateLimit::default();
		let mut now = t0;
		for (refusal, wait) in [1, 2, 4, 8, 16, 32, 60, 60].into_iter().enumerate() {
			observe(&limit, now, 429, &Headers::default(), None);
			assert_eq!(limit.admit(now), Some(Duration::from_secs(wait)), "429 number {}", refusal + 1);
			now += Duration::from_secs(wait);
			assert_eq!(limit.admit(now), None);
		}
		// an answer ends the run
		observe(&limit, now, 200, &Headers::default(), None);
		observe(&limit, now, 429, &Headers::default(), None);
		assert_eq!(limit.admit(now), Some(Duration::from_secs(1)));
		// a later, shorter pause never shortens one already set
		observe(&limit, now, 429, &Headers::default(), Some(Duration::ZERO));
		assert_eq!(limit.admit(now), Some(Duration::from_secs(1)));
		// a Retry-After beyond the window is kept too
		let limit = RateLimit::default();
		observe(&limit, t0, 429, &Headers::default(), Some(Duration::from_secs(3600)));
		assert_eq!(limit.admit(t0), Some(Duration::from_secs(3600)));
		assert!(limit.paused(t0) && !limit.paused(t0 + Duration::from_secs(3600)));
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
		assert_eq!(limit.admit(t0 + Duration::from_millis(100)), Some(second));
		// one of them answered late ends nothing: the next refusal doubles the pause
		limit.observe(t0, t0 + second, 200, &none, None, 0.0);
		let t1 = t0 + 2 * second;
		limit.observe(t1, t1, 429, &none, None, 1.0);
		assert_eq!(limit.admit(t1), Some(Duration::from_millis(2500)), "doubled, and a quarter longer at most");
		// a Retry-After in the burst is kept, though another reply had none
		limit.observe(t0, t1, 429, &none, Some(9 * second), 0.0);
		assert_eq!(limit.admit(t1), Some(9 * second));
		// a refusal that comes after a later request was answered
		let t2 = t1 + 10 * second;
		limit.observe(t2, t2, 200, &none, None, 0.0);
		limit.observe(t0, t2, 429, &none, None, 0.0);
		assert_eq!(limit.admit(t2), None);
		// a 503 is a rate limit when it says when to come back
		let limit = RateLimit::default();
		limit.observe(t0, t0, 503, &none, None, 0.0);
		assert_eq!(limit.admit(t0), None);
		limit.observe(t0, t0, 503, &none, Some(second), 0.0);
		assert_eq!(limit.admit(t0), Some(second));
	}
}
