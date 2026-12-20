// BigInt has no size limit, and the n suffix makes one.
const big = 2n ** 100n;
console.log(String(big), big * big % 1000007n, 7n / 2n, -7n % 3n, typeof big);
console.log(Number.MAX_SAFE_INTEGER + 2, BigInt(Number.MAX_SAFE_INTEGER) + 2n);
console.log(BigInt("123456789012345678901234567890") + 1n, BigInt.asUintN(8, 257n), BigInt.asIntN(8, 255n));
console.log(0n === 0, 0n == 0, 2n > 1, 10n.toString(2), BigInt(2 ** 53) === 2n ** 53n);
try { 1n + 1; } catch (e) { console.log(e.name + ": cannot mix BigInt and Number"); }
try { BigInt(1.5); } catch (e) { console.log(e.name); }
let fact = 1n;
for (let i = 1n; i <= 25n; i++) fact *= i;
console.log(String(fact), (fact).toString().length);

// Typed arrays are fixed-size views on raw bytes.
const buffer = new ArrayBuffer(8);
const bytes = new Uint8Array(buffer);
const shorts = new Int16Array(buffer);
bytes.set([1, 0, 255, 255, 0, 0, 0, 128]);
console.log(buffer.byteLength, bytes.join(), shorts.join(), shorts.length);

const clamped = new Uint8ClampedArray([300, -5, 1.5]);
const wrapped = new Uint8Array([300, -5, 1.5]);
console.log(clamped.join(), wrapped.join());
const floats = new Float32Array([0.1, 1 / 3]);
console.log(floats[0] === 0.1, floats[0].toFixed(8), Math.fround(0.1) === floats[0]);
const big64 = new BigInt64Array(2);
big64[0] = -1n; big64[1] = 2n ** 63n;
console.log(big64.join(), new BigUint64Array(big64.buffer).join());

// DataView controls byte order explicitly.
const view = new DataView(new ArrayBuffer(4));
view.setUint32(0, 0x01020304);
console.log(new Uint8Array(view.buffer).join(), view.getUint16(0), view.getUint16(0, true));
view.setFloat32(0, 1.5, true);
console.log(new Uint8Array(view.buffer).join(), view.getFloat32(0, true));

// Slices share memory; slice copies it.
const data = Uint8Array.from([10, 20, 30, 40, 50]);
const window = data.subarray(1, 4);
window[0] = 99;
console.log(data.join(), data.slice(1, 3).join(), window.length, window.byteOffset);
console.log(data.map((n) => n / 2).join(), [...data].sort((a, b) => b - a).join(), data.toSorted().at(-1));
console.log(Array.from(data.entries()).length, data.indexOf(30), Uint8Array.BYTES_PER_ELEMENT);
const ta = new Int32Array(new ArrayBuffer(8));
console.log(Atomics.add(ta, 0, 5), Atomics.load(ta, 0));

// Math.
console.log(Math.round(2.5), Math.round(-2.5), Math.trunc(-4.7), Math.sign(-3), Math.cbrt(27), Math.hypot(3, 4));
console.log(Math.clz32(1), Math.imul(65536, 65536), Math.log2(8), Math.max(), Math.min(), Math.fround(5.5));
console.log(Math.floor(-0.5), Math.expm1(0), Math.atan2(1, 1).toFixed(4), Math.PI.toFixed(5), Math.E.toFixed(3));
