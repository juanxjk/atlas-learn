// let, const and var differ in scope and in when they can be used.
let count = 1;
count += 1;
const fixed = [1, 2];
fixed.push(3); // the binding is constant, the array is not
console.log(count, JSON.stringify(fixed));

console.log(typeof hoisted, typeof notHoisted === "undefined");
var hoisted = "var is hoisted and starts as undefined";
function early() { return typeof late; }
console.log(early());
var late = 1;

{
  let blockScoped = "inside";
  var leaks = "var ignores blocks";
}
console.log(typeof blockScoped, leaks);

try {
  console.log(tooEarly);
  let tooEarly = 1;
} catch (e) {
  console.log(e.name + ": the temporal dead zone");
}
try {
  fixed = [];
} catch (e) {
  console.log(e.name + ": a const cannot be assigned again");
}

// typeof gives a string for every value, with one famous mistake.
const values = [undefined, null, true, 5, 5n, "s", Symbol("x"), {}, [], () => 1];
console.log(values.map((v) => typeof v).join(" "));

// Equality: == converts, === does not, Object.is is stricter still.
console.log(1 == "1", 1 === "1", null == undefined, null === undefined);
console.log(NaN === NaN, Object.is(NaN, NaN), 0 === -0, Object.is(0, -0));
console.log(1 / -0, Number.isNaN("x"), isNaN("x"));

// Falsy values: false, 0, -0, 0n, "", null, undefined, NaN.
const falsy = [false, 0, -0, 0n, "", null, undefined, NaN, "0", [], {}];
console.log(falsy.map((v) => (v ? "T" : "F")).join(""));

// Numbers.
console.log(1_000_000, 0xff, 0b101, 0o17, 1e3, 0.1 + 0.2);
console.log(0.1 + 0.2 === 0.3, Math.abs(0.1 + 0.2 - 0.3) < Number.EPSILON);
console.log(Number("42px"), Number(" 42 "), Number(""), Number(null), Number([5]));
console.log(parseInt("42px"), parseInt("ff", 16), parseFloat("3.14abc"), parseInt("x"));
console.log(Number.MAX_SAFE_INTEGER, Number.isInteger(5.0), (255).toString(2));
console.log((1234.5678).toFixed(2), (0.000123).toExponential(1), (255).toString(16));
