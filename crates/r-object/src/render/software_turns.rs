//! Windows' software renderer draws for one device of the process at a time.
//!
//! On a PC without a graphics card Direct3D 12 draws on the processor (WARP, `d3d10warp.dll`), and compiles a pipeline's
//! shaders when something is first drawn with it. When two command queues of one process each have shaders compiled at
//! the same time, that compiler can read outside its memory, which ends the process (0xc0000005 in `d3d10warp.dll`). A
//! program of Direct3D 12 calls alone ends so within seconds. One queue never did, however many threads filled it, but
//! each of wgpu's devices has a queue of its own: a second renderer in the process is enough, or a host's own device
//! beside r-object's.
//!
//! Direct3D 12 has one device per adapter and process, which wgpu's devices share, so one fence can order their queues:
//! a submission waits on its queue for the last one of any other. No thread waits for that, and a process with one device
//! waits for nothing it didn't wait for before.

#[cfg(windows)]
use ordered::Place;

/// A device's place among the ones Windows' software renderer draws for. On a graphics card and on other systems it does
/// nothing. A host that submits on a device itself, r-object's or its own, does it through [`SoftwareTurns::submit`].
/// Declared before the queue in a struct that holds both: it lets the queue finish before wgpu closes it.
#[derive(Default)]
pub struct SoftwareTurns {
	#[cfg(windows)]
	place: Option<Place>,
}

impl SoftwareTurns {
	/// The place of `device`, made on `adapter`.
	pub fn of(adapter: &wgpu::AdapterInfo, device: &wgpu::Device) -> Self {
		#[cfg(windows)]
		if adapter.backend == wgpu::Backend::Dx12 && adapter.device_type == wgpu::DeviceType::Cpu {
			return Self { place: Place::of(device) };
		}
		let _ = (adapter, device);
		Self::default()
	}

	/// `queue.submit(buffers)`, `queue` being the device's, drawn after everything submitted so before it.
	pub fn submit(&self, queue: &wgpu::Queue, buffers: impl IntoIterator<Item = wgpu::CommandBuffer>) -> wgpu::SubmissionIndex {
		#[cfg(windows)]
		if let Some(place) = &self.place {
			return place.submit(queue, buffers);
		}
		queue.submit(buffers)
	}
}

#[cfg(windows)]
mod ordered {
	use std::sync::atomic::{AtomicU64, Ordering};
	use std::sync::{Arc, Weak};

	use parking_lot::Mutex;
	use wgpu::hal::Device as _;
	use wgpu::hal::api::Dx12;

	/// The order of the process's software devices, while there is one
	static ORDER: Mutex<Weak<Order>> = Mutex::new(Weak::new());

	struct Order {
		fence: wgpu::hal::dx12::Fence,
		/// The submissions made, which is what the last of them sets the fence to
		submitted: Mutex<u64>,
	}

	pub(super) struct Place {
		order: Arc<Order>,
		device: wgpu::Device,
		/// What this device's last submission sets the fence to
		last: AtomicU64,
	}

	impl Place {
		/// `None` where the device can make no fence: it is out of memory or lost.
		pub(super) fn of(device: &wgpu::Device) -> Option<Self> {
			let mut kept = ORDER.lock();
			let order = match kept.upgrade() {
				Some(order) => order,
				None => {
					// SAFETY: the device is wgpu's own and lives through the call; the fence keeps Direct3D's device
					let fence = unsafe { device.as_hal::<Dx12>()?.create_fence() }.ok()?;
					let order = Arc::new(Order { fence, submitted: Mutex::new(0) });
					*kept = Arc::downgrade(&order);
					order
				}
			};
			Some(Self { order, device: device.clone(), last: AtomicU64::new(0) })
		}

		pub(super) fn submit(&self, queue: &wgpu::Queue, buffers: impl IntoIterator<Item = wgpu::CommandBuffer>) -> wgpu::SubmissionIndex {
			// SAFETY: only used to wait and to signal, which leaves wgpu's own state as it is
			let Some(raw) = (unsafe { queue.as_hal::<Dx12>() }) else { return queue.submit(buffers) };
			let fence = self.order.fence.raw_fence();
			// (held over the submission: one made between the wait and the signal would wait for neither)
			let mut submitted = self.order.submitted.lock();
			// SAFETY: the queue and the fence are the same Direct3D device's, and both live through the call. A removed
			// device refuses it and draws nothing more.
			let _ = unsafe { raw.as_raw().Wait(fence, *submitted) };
			let index = queue.submit(buffers);
			// SAFETY: as above
			if unsafe { raw.as_raw().Signal(fence, *submitted + 1) }.is_ok() {
				*submitted += 1;
				self.last.store(*submitted, Ordering::Relaxed);
			}
			index
		}
	}

	impl Drop for Place {
		/// Waits for the device's last turn: the others wait for its signal, and wgpu gives a closing queue six seconds
		/// before it panics, which the work before that turn can take.
		fn drop(&mut self) {
			// SAFETY: the fence is the same Direct3D device's
			if let Some(device) = unsafe { self.device.as_hal::<Dx12>() } {
				// SAFETY: as above
				let _ = unsafe { device.wait(&self.order.fence, self.last.load(Ordering::Relaxed), None) };
			}
		}
	}
}

#[cfg(all(test, windows))]
mod tests {
	use crate::render::gpu::Gpu;

	/// A second device's work, however short, is done after what the first was given before it.
	#[test]
	fn the_software_renderer_draws_for_one_device_at_a_time() {
		let [long, short] = [(); 2].map(|()| Gpu::software().expect("Windows' software renderer"));
		let module = long.device.create_shader_module(wgpu::ShaderModuleDescriptor {
			label: Some("long work"),
			source: wgpu::ShaderSource::Wgsl(
				"@group(0) @binding(0) var<storage, read_write> sums: array<f32>;
				@compute @workgroup_size(64) fn main(@builtin(global_invocation_id) at: vec3<u32>) {
					var sum = f32(at.x);
					for (var step = 0u; step < 40000u; step++) { sum = sin(sum + f32(step)); }
					sums[at.x] = sum;
				}"
				.into(),
			),
		});
		let pipeline = long.device.create_compute_pipeline(&wgpu::ComputePipelineDescriptor {
			label: Some("long work"),
			layout: None,
			module: &module,
			entry_point: None,
			compilation_options: Default::default(),
			cache: None,
		});
		let sums = long.device.create_buffer(&wgpu::BufferDescriptor { label: Some("sums"), size: 4 << 14, usage: wgpu::BufferUsages::STORAGE, mapped_at_creation: false });
		let bound = long.device.create_bind_group(&wgpu::BindGroupDescriptor {
			label: None,
			layout: &pipeline.get_bind_group_layout(0),
			entries: &[wgpu::BindGroupEntry { binding: 0, resource: sums.as_entire_binding() }],
		});
		let mut encoder = long.device.create_command_encoder(&Default::default());
		{
			let mut pass = encoder.begin_compute_pass(&Default::default());
			pass.set_pipeline(&pipeline);
			pass.set_bind_group(0, &bound, &[]);
			pass.dispatch_workgroups(1 << 8, 1, 1);
		}
		long.submit([encoder.finish()]);
		let after = short.submit([]);
		short.wait_for(after).expect("the second device's work");
		assert!(long.poll(wgpu::PollType::Poll).expect("a poll").is_queue_empty(), "the second device was drawn for while the first's work ran");
	}
}
