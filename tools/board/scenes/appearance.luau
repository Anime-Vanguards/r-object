-- Plates with a SurfaceAppearance (tools/board/README.md): Context.plates become copies of a level square made as an EditableMesh, its u
-- towards -X and an image's up towards +Z. Each map is a colour, which becomes an EditableImage, or an uploaded image's URI, which no script
-- may write: board.py's map_sets gives it to Plate<n>.
local AssetService = game:GetService("AssetService")

local function image(rgb)
	local made, bytes = AssetService:CreateEditableImage({ Size = Vector2.new(8, 8) }), buffer.create(256)
	for texel = 0, 63 do
		for channel, value in { rgb[1], rgb[2], rgb[3], 255 } do
			buffer.writeu8(bytes, texel * 4 + channel - 1, value)
		end
	end
	made:WritePixelsBuffer(Vector2.zero, made.Size, bytes)
	return Content.fromObject(made)
end

local function square()
	local mesh = AssetService:CreateEditableMesh()
	local up, corners, uvs = mesh:AddNormal(Vector3.yAxis), {}, {}
	for corner, at in { Vector3.new(-0.5, 0, 0.5), Vector3.new(0.5, 0, 0.5), Vector3.new(0.5, 0, -0.5), Vector3.new(-0.5, 0, -0.5) } do
		corners[corner], uvs[corner] = mesh:AddVertex(at), mesh:AddUV(Vector2.new(0.5 - at.X, 0.5 - at.Z))
	end
	for _, k in { { 1, 2, 3 }, { 1, 3, 4 } } do
		local face = mesh:AddTriangle(corners[k[1]], corners[k[2]], corners[k[3]])
		mesh:SetFaceNormals(face, { up, up, up })
		mesh:SetFaceUVs(face, { uvs[k[1]], uvs[k[2]], uvs[k[3]] })
	end
	return AssetService:CreateMeshPartAsync(Content.fromObject(mesh))
end

return function(Context)
	board.world(Context)
	local plate = square()
	for n, spec in Context.plates do
		local part, maps = plate:Clone(), {}
		part.Name, part.Anchored = `Plate{n}`, true
		for _, pair in spec.props do
			(part :: any)[pair[1]] = board.value(pair[2])
		end
		for name, map in spec.maps do
			if type(map) ~= "string" then
				maps[name] = image(map)
			end
		end
		local appearance = if next(maps) then AssetService:CreateSurfaceAppearanceAsync(maps) else Instance.new("SurfaceAppearance")
		if spec.tint then
			appearance.Color = Color3.new(spec.tint[1], spec.tint[2], spec.tint[3])
		end
		appearance.Parent = part
		part.Parent = workspace
	end
end
