local s = "Hello, Lua world"
print(#s, s:upper(), s:lower(), s:sub(1, 5), s:sub(-5), s:sub(8, -7))
print(("ab"):rep(3, "-"), s:reverse())
print(string.char(76, 117, 97), s:byte(1, 3))

-- find returns positions; a fourth argument makes the search plain text.
print(s:find("Lua"), s:find("l+"), s:find(",", 1, true))
print(s:match("(%a+), (%a+)"))
print(("key = value"):match("^(%w+)%s*=%s*(%w+)$"))

-- gmatch walks over every match.
local joined = ""
for word in ("one two  three"):gmatch("%a+") do
  joined = joined .. "[" .. word .. "]"
end
print(joined)
for k, v in ("a=1, b=2, c=3"):gmatch("(%w+)=(%w+)") do
  print(k, v)
end

-- gsub with a string, a table and a function.
print(("hello world"):gsub("o", "0"))
print(("$name is $age"):gsub("%$(%w+)", { name = "Ana", age = 30 }))
print(("1 2 3"):gsub("%d", function(d) return d * d end))
print(("abc"):gsub("", "-"))

-- Anchors, balanced matches and frontiers.
print(("(a(b)c) d"):match("%b()"))
print(("THE (quick) fox"):find("%f[%a]%a+%f[%A]", 5))
print(("  trim me  "):match("^%s*(.-)%s*$") .. "|")

-- string.format
print(string.format("%d|%5d|%-5d|%05d", 42, 42, 42, 42))
print(string.format("%5.2f|%e|%g", 3.14159, 12345.678, 0.0001))
print(string.format("%x %X %o %c", 255, 255, 8, 65))
print(string.format("%q", 'say "hi"\n'))
print(string.format("%s %s %10s|%-10s|", nil, true, "right", "left"))

-- Escapes and concatenation.
print("tab:\t| hex:\x41 | unicode:\u{48}\u{49} | decimal:\65")
print("a\z
       b", "line one" .. "\n" .. "line two")
print(#"\0abc", ("x"):rep(0) == "")
