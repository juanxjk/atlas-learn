-- Lua 5.4 has two number subtypes: integer and float.
print(math.type(3), math.type(3.0), math.type("3"))
print(7 // 2, 7.0 // 2, -7 // 2, 7 % 3, -7 % 3, 7 % -3)
print(7 / 2, 2 ^ 10, 10 / 2)

-- Integers wrap around instead of growing.
print(math.maxinteger, math.mininteger)
print(math.maxinteger + 1 == math.mininteger)
print(math.maxinteger + 1.0)

-- Converting between the two.
print(math.tointeger(8.0), math.tointeger(8.5), math.tointeger("8"))
print(3 | 0, 2^53 | 0)
print(pcall(function() return 1.5 | 0 end))

-- Rounding and friends.
print(math.floor(-2.5), math.ceil(-2.5), math.floor(2.5))
print(math.fmod(-7, 3), math.fmod(7, 3))
print(math.abs(-4), math.max(3, 9, 4), math.min(3, 9, 4))
print(math.sqrt(144), math.huge > 1e308, -math.huge < -1e308)
print(math.pi)
print(string.format("%.4f %.4f", math.sin(math.pi / 2), math.cos(0)))
print(math.ult(1, -1), 1 < -1)
print(0/0 ~= 0/0, math.huge > math.maxinteger)

-- Random numbers change on every run, so only check their range.
math.randomseed(42)
local r = math.random(1, 6)
print("die is in range:", r >= 1 and r <= 6)
local f = math.random()
print("float is in range:", f >= 0 and f < 1)

-- Bitwise operators work on integers.
local a, b = 0xF0, 0x3C
print(a & b, a | b, a ~ b, ~a)
print(1 << 8, 256 >> 4, -1 >> 60, 1 << 64)
print(string.format("%08x %d", a ~ b, 0xFF))
