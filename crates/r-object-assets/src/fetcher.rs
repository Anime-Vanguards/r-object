//! Downloads for a window that is drawing ([`Fetcher`]): what [`Assets::warm`] does for a list known
//! beforehand, for requests that keep coming, each told of as soon as its own files are there.
//!
//! Waiting files are located together, up to [`BATCH`] in one request, and downloaded side by side (up
//! to [`crate::AssetConfig::max_concurrent_downloads`]), the ones its caller ranks highest first. A file
//! that a rate limit holds back goes on waiting, and is asked for again once the limit has passed.

use std::collections::{HashMap, HashSet};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use parking_lot::{Condvar, Mutex};

use crate::Assets;
use crate::warm::{Download, Item, Outcome, Place, WarmReport, batch_limit};

/// How long a lookup waits for more files to ask for with it when idle: a frame asks for its assets one by one.
const GATHER: Duration = Duration::from_millis(3);
/// Quiet wait for a partial lookup batch while another lookup or several downloads are already active,
/// letting follow-up transcode packs coalesce into full `BATCH`-sized POSTs.
const GATHER_BUSY_QUIET: Duration = Duration::from_millis(40);
/// Hard cap on how long a partial lookup batch waits while busy, preventing trickle starvation.
const GATHER_BUSY_MAX: Duration = Duration::from_millis(180);
/// Minimum active downloads considered busy enough to gather follow-up items before locating.
const BUSY_DOWNLOADS: usize = 8;
/// Lookups in flight at once. While these are out, further files gather for the next. The download
/// ahead's go one at a time, [`crate::ratelimit::AHEAD_APART`] apart at least.
const LOOKUPS: usize = 3;
/// How often a fetcher looks whether what holds it back has passed: a rate limit, or for a background one
/// a window that waits for a download.
const YIELD: Duration = Duration::from_millis(50);

/// `R_OBJECT_FETCHER_BUSY_GATHER=1`: opt into busy-gather coalescing of partial follow-up lookup
/// batches while other lookups or downloads are active (off by default).
fn busy_gather_env() -> bool {
	std::env::var("R_OBJECT_FETCHER_BUSY_GATHER").as_deref() == Ok("1")
}

/// Reads from a transcode's pack 0 how many packs it has (as [`Assets::warm`] takes it).
pub type Packs = fn(&[u8]) -> u32;

/// Downloads into the disk cache on threads of its own. Dropping it drops what has not started.
pub struct Fetcher<T> {
	shared: Arc<Shared<T>>,
}

/// When a job's window last asked for it ([`Fetcher::request`]): the latest goes first.
type Rank<T> = Box<dyn Fn(&T) -> Option<Instant> + Send + Sync>;

struct Shared<T> {
	assets: Assets,
	packs: Packs,
	rank: Rank<T>,
	done: Box<dyn Fn(T) + Send + Sync>,
	background: bool,
	busy_gather: AtomicBool,
	totals: Mutex<WarmReport>,
	state: Mutex<State<T>>,
	wake: Condvar,
}

struct State<T> {
	/// Requests with files still to come, by number.
	jobs: HashMap<u64, Job<T>>,
	next: u64,
	/// Every file on its way, by cache key: the jobs waiting for it.
	files: HashMap<String, Vec<u64>>,
	/// Pack 0 cache keys for which at least one waiting job requested full-chain expansion.
	follow_all: HashSet<String>,
	waiting: Vec<Item>,
	located: Vec<(Item, Place)>,
	lookups: usize,
	active_downloads: usize,
	/// When `waiting` became non-empty (cleared once drained).
	first_waiting: Option<Instant>,
	/// When a file last joined `waiting`.
	joined: Instant,
	closed: bool,
}

struct Job<T> {
	ticket: T,
	left: usize,
}

enum Work {
	Locate(Vec<Item>),
	Download(Item, Place),
}

impl<T: Send + 'static> Fetcher<T> {
	/// `done` is told of each request once nothing more is coming for it, downloaded or not: a fetch then
	/// finds the files on disk, or says why one is not to be had. `rank` is when a request was
	/// last wanted: the latest goes first.
	pub fn new(assets: &Assets, packs: Packs, rank: impl Fn(&T) -> Option<Instant> + Send + Sync + 'static, done: impl Fn(T) + Send + Sync + 'static) -> Self {
		Self::start(assets, packs, assets.config().max_concurrent_downloads.clamp(1, 64), false, rank, done)
	}

	/// One for what may be wanted later, with `threads` downloads at once: it starts nothing while a
	/// [`Fetcher::new`] of the same [`Assets`] has requests left, or a request that met a rate limit is
	/// still to be answered. It asks the public route alone: what that refuses is left to a window.
	pub fn background(assets: &Assets, packs: Packs, threads: usize, done: impl Fn(T) + Send + Sync + 'static) -> Self {
		Self::start(assets, packs, threads, true, |_| None, done)
	}

	fn start(assets: &Assets, packs: Packs, threads: usize, background: bool, rank: impl Fn(&T) -> Option<Instant> + Send + Sync + 'static, done: impl Fn(T) + Send + Sync + 'static) -> Self {
		let state = State {
			jobs: HashMap::new(),
			next: 0,
			files: HashMap::new(),
			follow_all: HashSet::new(),
			waiting: Vec::new(),
			located: Vec::new(),
			lookups: 0,
			active_downloads: 0,
			first_waiting: None,
			joined: Instant::now(),
			closed: false,
		};
		let assets = assets.given_back_when_limited();
		let assets = if background { assets.ahead() } else { assets };
		let shared = Arc::new(Shared {
			assets,
			packs,
			rank: Box::new(rank),
			done: Box::new(done),
			background,
			busy_gather: AtomicBool::new(busy_gather_env()),
			totals: Mutex::default(),
			state: Mutex::new(state),
			wake: Condvar::new(),
		});
		for _ in 0..threads {
			let shared = shared.clone();
			let _ = std::thread::Builder::new().name("r-object-fetch".into()).spawn(move || shared.run());
		}
		Self { shared }
	}

	/// The requests, files on their way, waiting and located files it holds: none once every request is told of.
	#[cfg(test)]
	pub(crate) fn held(&self) -> [usize; 4] {
		let state = self.shared.state.lock();
		[state.jobs.len(), state.files.len(), state.waiting.len(), state.located.len()]
	}

	/// Enables or disables busy-gather coalescing of partial follow-up lookup batches while other
	/// lookups or downloads are active (off by default unless `R_OBJECT_FETCHER_BUSY_GATHER=1`).
	pub fn set_busy_gather(&self, enabled: bool) {
		self.shared.busy_gather.store(enabled, Ordering::Relaxed);
		self.shared.wake.notify_all();
	}

	/// What it has downloaded so far.
	pub fn report(&self) -> WarmReport {
		self.shared.totals.lock().clone()
	}

	/// Downloads what `downloads` lacks on disk, then tells `done` of `ticket`: at once when there is nothing.
	/// Reads the disk, so not for a thread that draws.
	pub fn request(&self, ticket: T, downloads: &[Download]) {
		let shared = &self.shared;
		let mut items = Vec::new();
		if !shared.assets.offline() {
			shared.assets.queue_downloads(downloads, &shared.packs, &mut HashSet::new(), &mut items, &mut WarmReport::default());
		}
		if items.is_empty() {
			(shared.done)(ticket);
			return;
		}
		let mut state = shared.state.lock();
		let job = state.next;
		state.next += 1;
		state.jobs.insert(job, Job { ticket, left: 0 });
		shared.awaited(1, 0);
		state.add(&[job], items);
		drop(state);
		shared.wake.notify_all();
	}
}

impl<T> Drop for Fetcher<T> {
	fn drop(&mut self) {
		let mut state = self.shared.state.lock();
		state.closed = true;
		self.shared.awaited(0, state.jobs.len());
		state.jobs.clear();
		drop(state);
		self.shared.wake.notify_all();
	}
}

impl<T> State<T> {
	/// Has `jobs` wait for `items`, downloading the ones that are not on their way already.
	fn add(&mut self, jobs: &[u64], items: Vec<Item>) {
		for item in items {
			for job in jobs {
				if let Some(job) = self.jobs.get_mut(job) {
					job.left += 1;
				}
			}
			if item.follow_packs {
				self.follow_all.insert(item.key.clone());
			}
			match self.files.get_mut(&item.key) {
				Some(waiting) => waiting.extend_from_slice(jobs),
				None => {
					if self.waiting.is_empty() {
						self.first_waiting = Some(Instant::now());
					}
					self.files.insert(item.key.clone(), jobs.to_vec());
					self.waiting.push(item);
					self.joined = Instant::now();
				}
			}
		}
	}
}

impl<T> Shared<T> {
	fn run(&self) {
		loop {
			match self.next() {
				None => return,
				Some(Work::Locate(items)) => {
					let places = self.assets.locate(&items);
					let mut state = self.state.lock();
					state.lookups -= 1;
					state.located.extend(items.into_iter().zip(places));
					drop(state);
					self.wake.notify_all();
				}
				Some(Work::Download(item, place)) => {
					match self.assets.download_item(&item, place, &self.packs, &self.totals) {
						// (looked up again too: its location may no longer hold by then)
						Outcome::Limited => {
							let mut state = self.state.lock();
							state.active_downloads -= 1;
							if state.waiting.is_empty() {
								state.first_waiting = Some(Instant::now());
							}
							state.waiting.insert(0, item);
							state.joined = Instant::now();
							drop(state);
							self.wake.notify_all();
						}
						outcome => self.finish(&item, outcome),
					}
				}
			}
		}
	}

	/// Counts this window's requests for the background fetchers (under the lock of `state`, as `jobs` changes).
	fn awaited(&self, more: usize, fewer: usize) {
		if !self.background {
			let awaited = &self.assets.inner.awaited;
			awaited.fetch_add(more, Ordering::AcqRel);
			awaited.fetch_sub(fewer, Ordering::AcqRel);
		}
	}

	/// The next thing to do: a located file first, else a lookup for what is waiting. `None` once closed.
	fn next(&self) -> Option<Work> {
		let mut state = self.state.lock();
		loop {
			if state.closed {
				return None;
			}
			let idle = state.located.is_empty() && state.waiting.is_empty();
			let client = &self.assets.inner.client;
			let yields = || self.background && (self.assets.inner.awaited.load(Ordering::Acquire) > 0 || client.awaits_limit());
			if !idle && yields() {
				self.wake.wait_for(&mut state, YIELD);
				continue;
			}
			// a limit holds back the lookups or the downloads, each its own: a paused assetdelivery does not keep a
			// located file from the CDN
			let (lookups_held, downloads_held) = (client.lookups_limited(self.background), client.downloads_limited(self.background));
			if !state.located.is_empty() && !downloads_held {
				let best = (0..state.located.len()).max_by_key(|&index| (self.rank(&state, &state.located[index].0), std::cmp::Reverse(index)))?;
				let (item, place) = state.located.remove(best);
				state.active_downloads += 1;
				return Some(Work::Download(item, place));
			}
			let lookups_full = state.lookups == if self.background { 1 } else { LOOKUPS };
			if state.waiting.is_empty() || lookups_full || lookups_held {
				// held back by a limit: look again soon; else until woken
				if (!state.located.is_empty() && downloads_held) || (!state.waiting.is_empty() && !lookups_full && lookups_held) {
					self.wake.wait_for(&mut state, YIELD);
				} else {
					self.wake.wait(&mut state);
				}
				continue;
			}
			let batch = batch_limit();
			if state.waiting.len() < batch {
				let quiet = state.joined.elapsed();
				let busy = !self.background && self.busy_gather.load(Ordering::Relaxed) && (state.lookups > 0 || state.active_downloads >= BUSY_DOWNLOADS);
				let wait = if busy {
					let quiet_left = GATHER_BUSY_QUIET.saturating_sub(quiet);
					let max_left = state.first_waiting.map_or(Duration::ZERO, |first| GATHER_BUSY_MAX.saturating_sub(first.elapsed()));
					quiet_left.min(max_left)
				} else {
					GATHER.saturating_sub(quiet)
				};
				if !wait.is_zero() {
					self.wake.wait_for(&mut state, wait);
					continue;
				}
			}
			// the download ahead's lookups keep to their pace, its files gathering meanwhile
			if self.background
				&& let Some(wait) = client.lookup_ahead()
			{
				self.wake.wait_for(&mut state, wait);
				continue;
			}
			let mut waiting = std::mem::take(&mut state.waiting);
			if waiting.len() > batch {
				waiting.sort_by_cached_key(|item| std::cmp::Reverse(self.rank(&state, item)));
				state.waiting = waiting.split_off(batch);
				state.first_waiting = Some(Instant::now());
			} else {
				state.first_waiting = None;
			}
			state.lookups += 1;
			return Some(Work::Locate(waiting));
		}
	}

	fn rank(&self, state: &State<T>, item: &Item) -> Option<Instant> {
		state.files.get(&item.key)?.iter().filter_map(|job| (self.rank)(&state.jobs.get(job)?.ticket)).max()
	}

	/// Has the jobs waiting for `item` wait for what `outcome` leads to, and tells of the ones with nothing left.
	fn finish(&self, item: &Item, outcome: Outcome) {
		let should_follow = item.follow_packs || self.state.lock().follow_all.remove(&item.key);
		let mut effective = item.clone();
		effective.follow_packs = should_follow;
		let mut follow = Vec::new();
		// (a transcode still being made, with nothing to stand in for it: left to a fetch, which waits for it)
		self.assets.follow(&effective, outcome, &self.packs, &mut HashSet::new(), &mut follow, &mut WarmReport::default());
		let mut finished = Vec::new();
		{
			let mut state = self.state.lock();
			state.active_downloads -= 1;
			let jobs = state.files.remove(&item.key).unwrap_or_default();
			state.add(&jobs, follow);
			for number in jobs {
				let Some(job) = state.jobs.get_mut(&number) else { continue };
				job.left -= 1;
				if job.left == 0 {
					finished.extend(state.jobs.remove(&number));
				}
			}
			self.awaited(0, finished.len());
		}
		self.wake.notify_all();
		for job in finished {
			(self.done)(job.ticket);
		}
	}
}
