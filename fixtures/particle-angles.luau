-- How far a ParticleEmitter's particle is turned on screen at birth, by its Rotation, RotSpeed and Lifetime and by its
-- Orientation (notes/render.md "Particles"). One group 500 studs up, seen from +Z (eye 48 studs off, field of view 50):
-- a black Neon wall behind and 16 emitters in a 4 x 4 grid, 10 studs apart, each with one particle of the arrow cursor
-- image (rbxasset://textures/ArrowCursor.png, read from the install at run time; its arrow is neither symmetric nor centred,
-- so the picture shows the turn and a mirror). Every emitter has Rate 0 and Speed 0 unless named; a probe emits each
-- one's `P5Count` attribute at once and freezes them in the same step (TimeScale 0), so each particle is drawn at age 0.
--
-- Rows from the top, columns from the left, (Rotation, RotSpeed, Lifetime):
--   1 FacingCamera: `ref` (0, 0, 1), `r30` (30, 0, 1), `rm60` (-60, 0, 1), `s90` (0, 90, 1)
--   2 FacingCamera: `s90l05` (0, 90, 0.5), `r30s90` (30, 90, 1), `sm90` (0, -90, 1), `s45l2` (0, 45, 2)
--   3 VelocityPerpendicular at 0.001 studs a second towards the camera: `vt` (0, 0, 1), `vtr30` (30, 0, 1),
--     `vts90` (0, 90, 1), `vtr30s90` (30, 90, 1)
--   4 the same moving away from the camera: `va`, `var30`, `vas90`, `var30s90`
--
-- Measured: each cell's picture against `ref`'s, turned and mirrored until they match best, gives the cell's turn in
-- degrees counterclockwise on screen and whether it is mirrored.
return function(Context)
	local Root = Instance.new("Model")
	Root.Name = "ParticleAngles"
	local ARROW = "rbxasset://textures/ArrowCursor.png"
	local Center = Vector3.new(0, 500, 0)
	local Constant = function(Value)
		return NumberSequence.new({ NumberSequenceKeypoint.new(0, Value), NumberSequenceKeypoint.new(1, Value) })
	end

	local Wall = Instance.new("Part")
	Wall.Name = "Backdrop"
	Wall.Anchored = true
	Wall.CastShadow = false
	Wall.Material = Enum.Material.Neon
	Wall.Color = Color3.new(0, 0, 0)
	Wall.Size = Vector3.new(400, 300, 1)
	Wall.CFrame = CFrame.new(Center + Vector3.new(0, 0, -30))
	Wall.Parent = Root

	local Cells = {}
	local function Emitter(Name, Column, Row, Rotation, RotSpeed, Lifetime, Moving)
		local Position = Center + Vector3.new((Column - 2.5) * 10, (2.5 - Row) * 10, 0)
		local Holder = Instance.new("Part")
		Holder.Name = `{Name}-holder`
		Holder.Anchored = true
		Holder.CanCollide = false
		Holder.CastShadow = false
		Holder.Transparency = 1
		Holder.Size = Vector3.new(0.2, 0.2, 0.2)
		Holder.CFrame = CFrame.new(Position)
		Holder.Parent = Root
		local At = Instance.new("Attachment")
		At.Name = "At"
		-- an attachment emits along its own up: towards the camera (+Z) or away from it (-Z)
		if Moving == "towards" then
			At.CFrame = CFrame.fromMatrix(Vector3.zero, Vector3.new(1, 0, 0), Vector3.new(0, 0, 1), Vector3.new(0, -1, 0))
		elseif Moving == "away" then
			At.CFrame = CFrame.fromMatrix(Vector3.zero, Vector3.new(1, 0, 0), Vector3.new(0, 0, -1), Vector3.new(0, 1, 0))
		end
		At.Parent = Holder
		local E = Instance.new("ParticleEmitter")
		E.Name = Name
		E.Rate = 0
		E.Texture = ARROW
		E.Size = Constant(3)
		E.Transparency = Constant(0)
		E.Color = ColorSequence.new(Color3.new(1, 1, 1))
		E.LightEmission = 0
		E.LightInfluence = 0
		E.Brightness = 1
		E.ZOffset = 0
		E.Drag = 0
		E.Acceleration = Vector3.zero
		E.SpreadAngle = Vector2.zero
		E.Lifetime = NumberRange.new(Lifetime, Lifetime)
		E.Rotation = NumberRange.new(Rotation, Rotation)
		E.RotSpeed = NumberRange.new(RotSpeed, RotSpeed)
		local Speed = if Moving then 0.001 else 0
		E.Speed = NumberRange.new(Speed, Speed)
		E.Orientation = if Moving then Enum.ParticleOrientation.VelocityPerpendicular else Enum.ParticleOrientation.FacingCamera
		E:SetAttribute("P5Count", 1)
		E.Parent = At
		Cells[Name] = { position = { Position.X, Position.Y, Position.Z }, rotation = Rotation, rot_speed = RotSpeed, lifetime = Lifetime, moving = Moving or "none" }
	end

	Emitter("ref", 1, 1, 0, 0, 1)
	Emitter("r30", 2, 1, 30, 0, 1)
	Emitter("rm60", 3, 1, -60, 0, 1)
	Emitter("s90", 4, 1, 0, 90, 1)
	Emitter("s90l05", 1, 2, 0, 90, 0.5)
	Emitter("r30s90", 2, 2, 30, 90, 1)
	Emitter("sm90", 3, 2, 0, -90, 1)
	Emitter("s45l2", 4, 2, 0, 45, 2)
	for Row, Moving in { [3] = "towards", [4] = "away" } do
		local Prefix = if Moving == "towards" then "vt" else "va"
		Emitter(Prefix, 1, Row, 0, 0, 1, Moving)
		Emitter(`{Prefix}r30`, 2, Row, 30, 0, 1, Moving)
		Emitter(`{Prefix}s90`, 3, Row, 0, 90, 1, Moving)
		Emitter(`{Prefix}r30s90`, 4, Row, 30, 90, 1, Moving)
	end

	Root.Parent = workspace
	return { cells = Cells, camera = { eye = { Center.X, Center.Y, Center.Z + 48 }, target = { Center.X, Center.Y, Center.Z }, fov = 50 } }
end
