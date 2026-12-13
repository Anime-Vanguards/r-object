-- puts back the level lodon.luau found (none: lodon did not run, and the setting stays as it is)
if _G.ProbeDetail then settings().Rendering.MeshPartDetailLevel = _G.ProbeDetail end
settings().Rendering.EditQualityLevel = _G.ProbeQuality or settings().Rendering.EditQualityLevel
table.insert(P.out, "detail restored " .. tostring(settings().Rendering.MeshPartDetailLevel) .. ", quality " .. tostring(settings().Rendering.EditQualityLevel))
