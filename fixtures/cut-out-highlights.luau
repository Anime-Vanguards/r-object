-- Where a Highlight shows on parts with holes in their picture, and what such parts hide of another part's Highlight, on a Roblox 0.751 client.
-- Only the row "pixel" counts: a MaterialVariant doesn't take the file of the install that the place gave "Ramp", so the other rows have no holes.
-- Row "variant": Parts under the place's MaterialVariant "Ramp" (AlphaMode Transparency, its ColorMap's alpha a ramp from top to bottom).
-- Row "pixel": MeshParts under a SurfaceAppearance in AlphaMode Transparency, ResampleMode Pixelated (the last two Default), 8 x 8 texels:
--   the upper four rows 0 and 255 in turn, the lower four one alpha a column.
-- Row "character": the variant's Parts again, each in a Model with a Humanoid.
-- Context.flip: columns from right to left and the rows swapped.
return function(Context)
	Context = Context or {}
	local AssetService = game:GetService("AssetService")
	local Root = Instance.new("Model")
	Root.Name = "HlCut"
	local W, H = 6, 8
	local LOWER = { 40, 64, 65, 80, 95, 96, 128, 255 }
	local Info = { cases = {}, notes = {} }
	local function Block(Name, Size, At, Color)
		local Part = Instance.new("Part")
		Part.Name = Name
		Part.Anchored = true
		Part.CastShadow = false
		Part.TopSurface = Enum.SurfaceType.Smooth
		Part.BottomSurface = Enum.SurfaceType.Smooth
		Part.Material = Enum.Material.SmoothPlastic
		Part.Color = Color
		Part.Size = Size
		Part.CFrame = CFrame.new(At)
		return Part
	end
	local function Red(Part, Mode)
		local Highlight = Instance.new("Highlight")
		Highlight.FillColor = Color3.new(1, 0, 0)
		Highlight.FillTransparency = 0
		Highlight.OutlineTransparency = 1
		Highlight.DepthMode = Enum.HighlightDepthMode[Mode]
		Highlight.Adornee = Part
		Highlight.Parent = Part
	end
	local Pixels = buffer.create(8 * 8 * 4)
	for Row = 0, 7 do
		for Column = 0, 7 do
			local At = (Row * 8 + Column) * 4
			buffer.writeu8(Pixels, At, 120)
			buffer.writeu8(Pixels, At + 1, 200)
			buffer.writeu8(Pixels, At + 2, 160)
			buffer.writeu8(Pixels, At + 3, if Row < 4 then (Column % 2) * 255 else LOWER[Column + 1])
		end
	end
	local Image = AssetService:CreateEditableImage({ Size = Vector2.new(8, 8) })
	Image:WritePixelsBuffer(Vector2.zero, Vector2.new(8, 8), Pixels)
	local function Card(Resample, At)
		local Mesh = AssetService:CreateEditableMesh()
		local P = { Mesh:AddVertex(Vector3.new(-W / 2, -H / 2, 0)), Mesh:AddVertex(Vector3.new(W / 2, -H / 2, 0)), Mesh:AddVertex(Vector3.new(W / 2, H / 2, 0)), Mesh:AddVertex(Vector3.new(-W / 2, H / 2, 0)) }
		local U = { Mesh:AddUV(Vector2.new(0, 1)), Mesh:AddUV(Vector2.new(1, 1)), Mesh:AddUV(Vector2.new(1, 0)), Mesh:AddUV(Vector2.new(0, 0)) }
		local N = Mesh:AddNormal(Vector3.zAxis)
		for _, Corners in { { 1, 2, 3 }, { 1, 3, 4 } } do
			local Face = Mesh:AddTriangle(P[Corners[1]], P[Corners[2]], P[Corners[3]])
			Mesh:SetFaceUVs(Face, { U[Corners[1]], U[Corners[2]], U[Corners[3]] })
			Mesh:SetFaceNormals(Face, { N, N, N })
		end
		local Part = AssetService:CreateMeshPartAsync(Content.fromObject(Mesh))
		Part.Anchored = true
		Part.CastShadow = false
		Part.Material = Enum.Material.SmoothPlastic
		Part.Color = Color3.new(1, 1, 1)
		Part.CFrame = CFrame.new(At)
		local Surface = AssetService:CreateSurfaceAppearanceAsync({ ColorMap = Content.fromObject(Image) })
		Surface.AlphaMode = Enum.AlphaMode.Transparency
		Surface.ResampleMode = Enum.ResamplerMode[Resample]
		Surface.Parent = Part
		return Part
	end
	local Ramp = game:GetService("MaterialService"):FindFirstChild("Ramp")
	Info.notes.ramp = Ramp ~= nil
	Info.notes.alpha = tostring(select(2, pcall(function() return Ramp.AlphaMode end)))
	Info.notes.map = tostring(select(2, pcall(function() return Ramp.ColorMap end)))
	local function Variant(At)
		local Part = Block("Ramp", Vector3.new(W, H, 0.2), At, Color3.new(1, 1, 1))
		Part.Material = Enum.Material.Plastic
		Part.MaterialVariant = "Ramp"
		return Part
	end
	-- a Model that counts as a character round `Part`
	local function Character(Part)
		local Rig = Instance.new("Model")
		Rig.Name = "Rig"
		local Middle = Block("HumanoidRootPart", Vector3.new(1, 1, 0.1), Part.Position, Color3.new(1, 1, 1))
		Middle.Transparency = 1
		Middle.Parent = Rig
		local Humanoid = Instance.new("Humanoid")
		Humanoid.RequiresNeck = false
		Humanoid.DisplayDistanceType = Enum.HumanoidDisplayDistanceType.None
		Humanoid.HealthDisplayType = Enum.HumanoidHealthDisplayType.AlwaysOff
		Humanoid.Parent = Rig
		Part.Parent = Rig
		return Rig
	end
	local COLUMNS = {
		variant = { "plain", "occluded", "ontop", "before", "solid", "box" },
		character = { "plain", "occluded", "ontop", "before" },
		pixel = { "plain", "occluded", "ontop", "before", "default-occluded", "default-before" },
	}
	for Row, Names in COLUMNS do
		for Index, Name in Names do
			local Side = if Context.flip then -1 else 1
			local At = Vector3.new((Index - 3.5) * 8 * Side, (if Row == "variant" then 9.2 elseif Row == "pixel" then -9.2 else 0) * Side, 0)
			table.insert(Info.cases, { name = `{Row}-{Name}`, x = At.X, y = At.Y, w = W, h = H })
			if Name == "before" or Name == "solid" or Name == "box" or Name == "default-before" then
				local Box = Block("Box", Vector3.new(W, H, 1), At - Vector3.new(0, 0, 2), Color3.fromRGB(60, 60, 200))
				Box.Parent = Root
				Red(Box, "Occluded")
			end
			local Part
			if Name == "solid" then
				Part = Block("Solid", Vector3.new(W / 2, H, 0.2), At, Color3.fromRGB(200, 200, 200))
			elseif Name ~= "box" then
				Part = if Row ~= "pixel" then Variant(At) else Card(if string.sub(Name, 1, 7) == "default" then "Default" else "Pixelated", At)
			end
			if Part then
				if Row == "character" then
					Character(Part).Parent = Root
				else
					Part.Parent = Root
				end
				if Name == "occluded" or Name == "default-occluded" then
					Red(Part, "Occluded")
				elseif Name == "ontop" then
					Red(Part, "AlwaysOnTop")
				end
			end
		end
	end
	Block("Back", Vector3.new(80, 50, 1), Vector3.new(0, 0, -8), Color3.fromRGB(40, 40, 40)).Parent = Root
	Root.Parent = workspace
	return Info
end
