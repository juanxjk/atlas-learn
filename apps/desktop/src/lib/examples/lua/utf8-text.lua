local text = "café ñandú 日本語 😀"

-- # counts bytes; utf8.len counts characters.
print(#text, utf8.len(text))
print(utf8.len("abc\xFFdef"))
print(utf8.char(72, 233, 26085, 128512))
print(utf8.codepoint("é"), utf8.codepoint("日本語", 1, -1))

-- codes iterates over characters with their byte positions.
for pos, cp in utf8.codes("aé日") do
  print(pos, cp, utf8.char(cp))
end

-- offset converts a character number to a byte position.
local start = utf8.offset(text, 6)
print(start, text:sub(start, utf8.offset(text, 11) - 1))
print(utf8.offset(text, -1), utf8.offset("abc", 5))

-- charpattern matches one UTF-8 character; use it to split text.
local chars = {}
for ch in text:gmatch(utf8.charpattern) do chars[#chars + 1] = ch end
print(#chars, chars[1], chars[4], chars[#chars])

-- Reversing by character keeps the text valid.
local function reverse(s)
  local out = {}
  for _, cp in utf8.codes(s) do table.insert(out, 1, utf8.char(cp)) end
  return table.concat(out)
end
print(reverse("añb日😀"))
print(("añb"):reverse() == "añb")

-- Taking the first n characters.
local function take(s, n)
  local last = utf8.offset(s, n + 1)
  return last and s:sub(1, last - 1) or s
end
print(take(text, 4), take(text, 20))

-- string.upper only understands ASCII.
print(("café"):upper())
print(utf8.char(0x48, 0x69), "\u{1F600}" == utf8.char(0x1F600))
print(pcall(utf8.codepoint, "\xFF"))
