// Runs `make`, which makes pipelines on this page's GPU device, with each one started through the browser's asynchronous call in
// place of the plain one: those compile side by side and hold nothing up, where plain ones compile one after another in the way
// of the first frame. What `make` is given back are stand-ins it must not draw with. The promise is of the pipelines themselves:
// while something holds them, the browser answers a plain call for the same pipeline with the one it has.
export function side_by_side(make) {
	const device = GPUDevice.prototype;
	const { createRenderPipeline, createComputePipeline, createRenderPipelineAsync, createComputePipelineAsync } = device;
	const started = [];
	const starts = (call) => function (descriptor) {
		started.push(call.call(this, descriptor));
		return {};
	};
	device.createRenderPipeline = starts(createRenderPipelineAsync);
	device.createComputePipeline = starts(createComputePipelineAsync);
	try {
		make();
	} finally {
		Object.assign(device, { createRenderPipeline, createComputePipeline });
	}
	// (one that fails says so when a frame asks for it)
	return Promise.allSettled(started);
}
