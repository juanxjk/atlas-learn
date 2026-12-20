const n = 15;
if (n % 15 === 0) console.log("fizzbuzz");
else if (n % 3 === 0) console.log("fizz");
else console.log("other");

// switch uses ===, and cases fall through until a break.
function describe(x) {
  switch (x) {
    case 1:
    case 2:
      return "small";
    case "3":
      return "string three";
    case 3:
      return "number three";
    default:
      return "other";
  }
}
console.log([1, 2, 3, "3", 4].map(describe).join(", "));
let steps = "";
switch (2) {
  case 1: steps += "one ";
  case 2: steps += "two ";
  case 3: steps += "three "; break;
  case 4: steps += "four ";
}
console.log(steps.trim());

// Loops.
let out = [];
for (let i = 0; i < 5; i += 2) out.push(i);
for (const ch of "ab") out.push(ch);
for (const key in { x: 1, y: 2 }) out.push(key);
for (const index in ["p", "q"]) out.push(index);
let w = 3;
while (w > 0) out.push(w--);
do { out.push("once"); } while (false);
console.log(out.join(" "));

// Closures in for-let loops each get their own variable.
const fns = [];
for (let i = 0; i < 3; i++) fns.push(() => i);
console.log(fns.map((f) => f()).join(""));

// Labelled break and continue.
outer: for (let i = 1; i <= 3; i++) {
  for (let j = 1; j <= 3; j++) {
    if (j === 2) continue outer;
    if (i === 3) break outer;
    console.log("pair", i, j);
  }
}
block: {
  console.log("before");
  if (true) break block;
  console.log("never");
}
console.log("after");

// Short circuit and ternary.
const calls = [];
const t = () => (calls.push("t"), true);
const f = () => (calls.push("f"), false);
f() && t();
t() || f();
f() || t();
console.log(calls.join(""), n > 10 ? (n > 20 ? "huge" : "big") : "small");
try { for (const bad of 5) {} } catch (e) { console.log(e.name); }
