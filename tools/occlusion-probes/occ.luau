-- occ.luau: synthetic scenes for occlusion culling, measured by Studio's Stats counters. The loaded map moves to
-- ServerStorage while a case runs; everything is built in workspace.OccProbe.
local RS = game:GetService("RunService")
local SS = game:GetService("ServerStorage")
local Stats = game:GetService("Stats")
local OCC = {}
local cam = workspace.CurrentCamera
cam.CameraType = Enum.CameraType.Scriptable
cam.FieldOfView = 70

function OCC.hideMap()
	local map = workspace:FindFirstChild("RObjectCapture")
	if map then map.Parent = SS end
end
function OCC.showMap()
	local map = SS:FindFirstChild("RObjectCapture")
	if map then map.Parent = workspace end
end

function OCC.reset()
	local old = workspace:FindFirstChild("OccProbe")
	if old then old:Destroy() end
	local f = Instance.new("Folder")
	f.Name = "OccProbe"
	f.Parent = workspace
	OCC.folder = f
	return f
end

local template = Instance.new("Part")
template.Anchored = true
template.CastShadow = false
template.Size = Vector3.new(1, 1, 1)
template.TopSurface = Enum.SurfaceType.Smooth
template.BottomSurface = Enum.SurfaceType.Smooth

-- a part (Size, CFrame, extra props) into the probe folder, built in a holder and parented at once
function OCC.parts(list, parent)
	local holder = Instance.new("Model")
	for _, spec in list do
		local p = template:Clone()
		for k, v in spec do p[k] = v end
		p.Parent = holder
	end
	holder.Parent = parent or OCC.folder
	return holder
end

-- n cubes of `size` in a grid on the plane z = z0, spread over `width` studs
function OCC.grid(n, size, z0, width, props)
	local side = math.max(1, math.ceil(math.sqrt(n)))
	local step = width / side
	local list = {}
	for i = 0, n - 1 do
		local x, y = i % side, i // side
		local spec = { Size = Vector3.one * size, CFrame = CFrame.new((x - side / 2 + 0.5) * step, (y - side / 2 + 0.5) * step + 50, z0) }
		if props then for k, v in props do spec[k] = v end end
		table.insert(list, spec)
	end
	return OCC.parts(list)
end

-- the camera at the origin's +z side looking at -z
function OCC.look(eye, at)
	cam.CFrame = CFrame.lookAt(eye or Vector3.new(0, 50, 100), at or Vector3.new(0, 50, 0))
end

-- what is drawn of what is built now, by Studio's Stats counters after the given frames
function OCC.measure(frames)
	for _ = 1, frames or 30 do RS.RenderStepped:Wait() end
	return {
		draws = Stats.SceneDrawcallCount,
		tris = Stats.SceneTriangleCount,
		prims = Stats.PrimitivesCount,
	}
end

function OCC.line(label, m)
	return string.format("%-50s draws %4d  tris %7d  primitives %6d", label, m.draws, m.tris, m.prims)
end
