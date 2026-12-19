-- The rendering-tricks scenes (groups/tricks.py): the generic scene, then Context.special, values a Context cannot hold
-- (JSON has no NaN or infinity): { id, property, "nan" | "inf" | "-inf" } set on the built instance of that id.
local SPECIAL = { nan = 0 / 0, inf = math.huge, ["-inf"] = -math.huge }
return function(Context)
	local made = board.world(Context)
	for _, s in Context.special or {} do
		(made[s[1]] :: any)[s[2]] = SPECIAL[s[3]]
	end
end
