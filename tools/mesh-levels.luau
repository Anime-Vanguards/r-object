-- The levels of detail Roblox draws a place's meshes at, for `r-object cost --mesh-levels`.
--
-- Some meshes, mostly old ones, step down to about half and a quarter of their triangles from 250 and 500 studs although their
-- file holds one level: Roblox makes those levels itself, and only drawing the mesh shows which have them. Press Play, run this in
-- the client's command bar and save the last line of the Output as a file. Copies at RenderFidelity Performance step by levels of
-- their own, which stand under "<id> Performance". It takes some twenty seconds a hundred meshes, moves
-- the camera to the open sky and gives it back. Only documented counters are read (Stats.SceneTriangleCount).
local ContentProvider = game:GetService("ContentProvider")
local HttpService = game:GetService("HttpService")
local RunService = game:GetService("RunService")
local Stats = game:GetService("Stats")

local SPOT = CFrame.new(0, 40000, 0)
local DISTANCES = { 100, 300, 600, 2100, 3100 }

local camera = workspace.CurrentCamera
local kind, was, fov = camera.CameraType, camera.CFrame, camera.FieldOfView
camera.CameraType, camera.CFrame, camera.FieldOfView = Enum.CameraType.Scriptable, SPOT, 70

local function frames(count)
	for _ = 1, count do
		RunService.PreRender:Wait()
	end
end

local names = { [Enum.RenderFidelity.Automatic] = "%s", [Enum.RenderFidelity.Performance] = "%s Performance" }
local copies, seen = {}, {}
for _, part in game:GetDescendants() do
	if part:IsA("MeshPart") and names[part.RenderFidelity] then
		local id = string.match(part.MeshId, "%d%d%d+")
		local name = id and string.format(names[part.RenderFidelity], id)
		if name and not seen[name] then
			seen[name] = true
			local copy = part:Clone()
			copy:ClearAllChildren()
			copy.Anchored, copy.CanCollide, copy.CastShadow = true, false, false
			copy.Transparency, copy.Material = 0, Enum.Material.SmoothPlastic
			copy.Name = name
			table.insert(copies, copy)
		end
	end
end
ContentProvider:PreloadAsync(copies)

frames(10)
local base = Stats.SceneTriangleCount
local levels = {}
for _, copy in copies do
	local size = copy.Size / math.max(copy.Size.X, copy.Size.Y, copy.Size.Z)
	copy.Parent = workspace
	local found = {}
	for index, distance in DISTANCES do
		-- a fifth of the distance large, so it is never too small to draw, with its near face at the distance
		copy.Size = size * distance * 0.2
		copy.CFrame = SPOT * CFrame.new(0, 0, -distance - copy.Size.Z / 2)
		frames(5)
		-- (a mesh is drawn some frames after its file is here, the first time up to some seconds)
		local waited = 0
		while index == 1 and Stats.SceneTriangleCount <= base and waited < 900 do
			frames(1)
			waited += 1
		end
		found[index] = math.max(Stats.SceneTriangleCount - base, 0)
	end
	copy:Destroy()
	if found[1] > 0 then
		levels[copy.Name] = found
	else
		warn("not drawn, left out:", copy.Name)
	end
end

camera.CameraType, camera.CFrame, camera.FieldOfView = kind, was, fov
print(HttpService:JSONEncode(levels))
