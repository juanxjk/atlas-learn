-- Lua has eight basic types. type() tells you which one a value has.
local samples = { nil, true, 42, 3.5, "text", {}, print, coroutine.create(function() end) }
for i = 1, 8 do
  print(i, type(samples[i]))
end

-- Only nil and false count as false. Zero and the empty string are true.
for _, v in ipairs({ 0, "", false, true }) do
  print("truthy:", tostring(v), v and "yes" or "no")
end
print("nil is falsy:", not nil)

-- tostring and tonumber convert; tonumber accepts a base from 2 to 36.
print(tostring(12) .. "!", tonumber("0x1F"), tonumber("ff", 16), tonumber("102", 2))
print(tonumber("abc"), tonumber("  7  "), tonumber("1e2"))

-- Strings and numbers coerce in arithmetic, but not in comparisons.
print("10" + 5, "3" * "4", 10 .. 20)
print(pcall(function() return 1 < "2" end))
print(1 == 1.0, "1" == 1)

-- Constants cannot be assigned again after they are declared.
local limit <const> = 100
print("limit is", limit)

-- Long strings keep line breaks and ignore escapes.
local poem = [[
roses\n are red
violets are blue]]
print(poem)
print(#poem)

--[[ A long comment
     can span several lines. ]]
print(select("#", nil, nil), #"héllo")
