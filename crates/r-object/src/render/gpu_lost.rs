//! What the GPU was given when its device was lost (a driver reset, the driver out of memory): the last submissions of
//! the process, each with the thread and the code that made it, whether the GPU had finished it, and what that thread
//! said it was drawing ([`label`]). A device's loss prints them ([`super::gpu::Gpu`]'s lost callback), so the log of a
//! run that lost its device names the work the GPU was on.
//!
//! Every submission of r-object's is noted by [`super::gpu::Gpu::submit`]; a host that submits on the same device
//! notes its own with [`note`].

use std::cell::RefCell;
use std::collections::VecDeque;
use std::panic::Location;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Instant;

use parking_lot::Mutex;

/// Submissions kept: the ones a lost device had in flight are among the last few dozen
const KEPT: usize = 48;
/// Finished submissions printed with the unfinished ones (what came just before)
const FINISHED_SHOWN: usize = 4;

struct Entry {
	seq: u64,
	at: Instant,
	thread: String,
	site: &'static Location<'static>,
	what: Option<String>,
	buffers: usize,
	uploads: u64,
	done: Arc<AtomicBool>,
}

struct Log {
	seq: u64,
	entries: VecDeque<Entry>,
}

static LOG: Mutex<Log> = Mutex::new(Log { seq: 0, entries: VecDeque::new() });
/// Whether any device of the process was lost ([`quiet_panics_after_loss`])
static ANY_LOST: AtomicBool = AtomicBool::new(false);

thread_local! {
	static WORK: RefCell<Option<String>> = const { RefCell::new(None) };
}

/// What this thread's submissions draw until the guard drops ("window frame 5371", "GUI atlas 2048x1024"): printed
/// with them if the device is lost.
pub struct Labelled(Option<String>);

impl Drop for Labelled {
	fn drop(&mut self) {
		let previous = self.0.take();
		WORK.with(|work| *work.borrow_mut() = previous);
	}
}

/// Names this thread's work for the submissions it makes until the guard drops.
pub fn label(what: impl Into<String>) -> Labelled {
	Labelled(WORK.with(|work| work.borrow_mut().replace(what.into())))
}

/// Notes a submission a host just made on `queue` (one not made through [`super::gpu::Gpu::submit`]), from the
/// calling line.
#[track_caller]
pub fn note(queue: &wgpu::Queue, buffers: usize) {
	let done = record(Location::caller(), buffers, 0);
	queue.on_submitted_work_done(move || done.store(true, Ordering::Release));
}

/// Notes a submission about to be made from `site`; its flag is set once the GPU has run it.
pub(crate) fn record(site: &'static Location<'static>, buffers: usize, uploads: u64) -> Arc<AtomicBool> {
	let done = Arc::new(AtomicBool::new(false));
	let thread = std::thread::current().name().unwrap_or("unnamed").to_string();
	let what = WORK.with(|work| work.borrow().clone());
	let mut log = LOG.lock();
	log.seq += 1;
	let seq = log.seq;
	if log.entries.len() == KEPT {
		log.entries.pop_front();
	}
	log.entries.push_back(Entry { seq, at: Instant::now(), thread, site, what, buffers, uploads, done: done.clone() });
	done
}

/// The lines a lost device prints: every submission the GPU had not finished, oldest first, after the last few it had.
pub fn report() -> Vec<String> {
	lines(&LOG.lock().entries, Instant::now())
}

fn lines(entries: &VecDeque<Entry>, now: Instant) -> Vec<String> {
	let open: Vec<&Entry> = entries.iter().filter(|entry| !entry.done.load(Ordering::Acquire)).collect();
	let finished: Vec<&Entry> = entries.iter().filter(|entry| entry.done.load(Ordering::Acquire)).collect();
	let before = &finished[finished.len().saturating_sub(FINISHED_SHOWN)..];
	let line = |entry: &Entry, state: &str| {
		let what = entry.what.as_deref().map(|what| format!(", {what}")).unwrap_or_default();
		let uploads = if entry.uploads > 0 { format!(", {} KB written before it", entry.uploads / 1024) } else { String::new() };
		format!(
			"  #{} {state}, made {:.0} ms ago on '{}' at {}:{}: {} command buffer(s){uploads}{what}",
			entry.seq,
			now.duration_since(entry.at).as_secs_f64() * 1000.0,
			entry.thread,
			entry.site.file(),
			entry.site.line(),
			entry.buffers
		)
	};
	let mut out: Vec<String> = before.iter().map(|entry| line(entry, "done")).collect();
	if open.is_empty() {
		out.push("  (every submission noted was done)".into());
	}
	out.extend(open.iter().map(|entry| line(entry, "NOT DONE")));
	out
}

/// Why the first lost device of the process was lost
static WHY: Mutex<Option<String>> = Mutex::new(None);

/// Marks that a device of the process was lost, and `why`: [`quiet_panics_after_loss`]'s hook speaks for the threads
/// that then stop.
pub(crate) fn mark_lost(why: &str) {
	WHY.lock().get_or_insert_with(|| why.to_string());
	ANY_LOST.store(true, Ordering::Release);
}

/// Whether a device of the process was lost.
pub fn any_lost() -> bool {
	ANY_LOST.load(Ordering::Acquire)
}

/// Why the first lost device of the process was lost (wgpu's reason and the driver's message), once one was.
pub fn lost_reason() -> Option<String> {
	WHY.lock().clone()
}

/// A panic once a device is lost (a thread's next GPU call: wgpu panics on a poll of a lost device) prints one line
/// naming the thread, instead of the panic's message and backtrace; before that, the hook that was installed.
pub fn quiet_panics_after_loss() {
	static INSTALLED: std::sync::Once = std::sync::Once::new();
	INSTALLED.call_once(|| {
		let previous = std::panic::take_hook();
		std::panic::set_hook(Box::new(move |info| {
			if !any_lost() {
				return previous(info);
			}
			let message = info.payload().downcast_ref::<String>().map(String::as_str).or_else(|| info.payload().downcast_ref::<&str>().copied()).unwrap_or("panic");
			let first = message.lines().next().unwrap_or(message);
			let thread = std::thread::current().name().unwrap_or("unnamed").to_string();
			eprintln!("r-object: thread '{thread}' stopped after the GPU device was lost ({first})");
		}));
	});
}

#[cfg(test)]
mod tests {
	use super::*;

	fn entry(seq: u64, done: bool, buffers: usize, uploads: u64, what: &str) -> Entry {
		Entry { seq, at: Instant::now(), thread: "t".into(), site: Location::caller(), what: Some(what.into()), buffers, uploads, done: Arc::new(AtomicBool::new(done)) }
	}

	#[test]
	fn the_report_puts_what_the_gpu_had_not_finished_after_the_last_it_had() {
		let entries: VecDeque<Entry> = (1..=5).map(|seq| entry(seq, true, 1, 0, "before")).chain([entry(7, false, 2, 4096, "frame 7"), entry(8, true, 1, 0, "late")]).collect();
		let out = lines(&entries, Instant::now());
		assert_eq!(out.len(), 5, "{out:#?}");
		assert!(out[..4].iter().all(|line| line.contains(" done,")), "{out:#?}");
		assert!(out[0].starts_with("  #3 "), "the last four finished: {out:#?}");
		assert!(out[4].starts_with("  #7 NOT DONE") && out[4].contains("2 command buffer(s), 4 KB written before it, frame 7"), "{out:#?}");
		let all_done: VecDeque<Entry> = [entry(1, true, 1, 0, "a")].into_iter().collect();
		assert!(lines(&all_done, Instant::now()).last().unwrap().contains("every submission noted was done"));
	}

	#[test]
	fn a_noted_submission_is_in_the_log_with_its_label() {
		let _named = label("noted by the test");
		let done = record(Location::caller(), 3, 0);
		assert!(LOG.lock().entries.iter().any(|entry| entry.what.as_deref() == Some("noted by the test") && entry.buffers == 3 && Arc::ptr_eq(&entry.done, &done)));
		done.store(true, Ordering::Release);
	}

	#[test]
	fn a_label_holds_until_its_guard_drops() {
		{
			let _outer = label("outer");
			{
				let _inner = label("inner");
				assert_eq!(WORK.with(|work| work.borrow().clone()).as_deref(), Some("inner"));
			}
			assert_eq!(WORK.with(|work| work.borrow().clone()).as_deref(), Some("outer"));
		}
		assert_eq!(WORK.with(|work| work.borrow().clone()), None);
	}
}
