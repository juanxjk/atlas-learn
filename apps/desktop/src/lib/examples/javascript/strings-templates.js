const name = "Ana";
const items = 3;
console.log(`Hello, ${name}! You have ${items} item${items === 1 ? "" : "s"}.`);
console.log(`line one
line two`);

// A tag function receives the text pieces and the values separately.
function shout(strings, ...values) {
  return strings.reduce((out, s, i) => out + s + (i < values.length ? String(values[i]).toUpperCase() : ""), "");
}
console.log(shout`hi ${name}, welcome to ${"atlas"}`);
console.log(String.raw`no escapes: \n \t ${1 + 1}`);

// Common methods.
const s = "  Hello, JavaScript  ";
console.log(JSON.stringify(s.trim()), s.trimStart().length, s.trimEnd().length);
console.log("abc".at(-1), "abc".padStart(6, "*"), "abc".padEnd(6, "-") + "|");
console.log("a-b-c".split("-").join("+"), "a1b2c3".split(/\d/).join(","));
console.log("one two one".replace("one", "1"), "one two one".replaceAll("one", "1"));
console.log("Hello".startsWith("He"), "Hello".endsWith("lo"), "Hello".includes("ell"));
console.log("Hello".indexOf("l"), "Hello".lastIndexOf("l"), "Hello".slice(-3), "Hello".substring(1, 3));
console.log("ab".repeat(3), "b".localeCompare("a") > 0, "abc" < "abd");
console.log(["pear", "Fig", "apple"].sort().join(), ["pear", "Fig", "apple"].sort((a, b) => a.toLowerCase() < b.toLowerCase() ? -1 : 1).join());

// Unicode: strings are UTF-16, so one emoji is two units but one code point.
const face = "a😀b";
console.log(face.length, [...face].length, face.codePointAt(1), face.charCodeAt(1));
console.log(String.fromCodePoint(128512) === "😀", "😀".split("").length);
console.log("é".length, "é".normalize("NFD").length, "e\u0301".normalize("NFC") === "é");
console.log("ab\uD800".isWellFormed(), "ab\uD800".toWellFormed().charCodeAt(2).toString(16));

// URLs and base64.
console.log(encodeURIComponent("a b&c=é"), decodeURIComponent("%C3%A9%20x"));
console.log(encodeURI("https://x.test/a b?q=é"));
console.log(btoa("Atlas"), atob("QXRsYXM="));
console.log("tab\there", "quote\"s", 'it\'s', "\u0041\x42");
console.log(typeof String(5), typeof new String("x"), new String("x") == "x");
