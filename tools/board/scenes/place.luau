-- A scene that is a place file (tools/board/places, a case's `place`): the place's own Workspace is the scene, made as the place
-- loads it, so this builder makes nothing and leaves the Workspace's parts alone. Everything else is reset as board.reset does:
-- the Camera's and the Terrain's children, Lighting and MaterialService, the base material overrides and the board's Lighting.
-- r-object draws the place file itself (board.py render_case).
local function clear(parent)
	for _, child in parent:GetChildren() do
		child:Destroy()
	end
end

return function(Context)
	local Lighting = game:GetService("Lighting")
	local MaterialService = game:GetService("MaterialService")
	if workspace.CurrentCamera then
		clear(workspace.CurrentCamera)
	end
	clear(Lighting)
	clear(MaterialService)
	pcall(function()
		MaterialService.Use2022Materials = true
	end)
	for _, name in board.MATERIAL_OVERRIDES do
		pcall(board.override, name, "")
	end
	local terrain = workspace:FindFirstChildOfClass("Terrain")
	if terrain then
		clear(terrain)
		pcall(function()
			terrain:Clear()
		end)
	end
	for name, value in board.LIGHTING do
		Lighting[name] = value
	end
	pcall(function()
		Lighting.LightingStyle = Enum.LightingStyle.Realistic
	end)
	pcall(function()
		Lighting.PrioritizeLightingQuality = true
	end)
	pcall(function()
		(Lighting :: any).Technology = Enum.Technology.Future
	end)
end
