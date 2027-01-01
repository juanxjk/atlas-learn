const [first, , third = "default", ...rest] = [1, 2, undefined, 4, 5];
console.log(first, third, JSON.stringify(rest));

const { a, b: renamed, c = 30, ...others } = { a: 1, b: 2, x: 8, y: 9 };
console.log(a, renamed, c, JSON.stringify(others));

const { p: { q = "deep" } = {}, list: [head] = ["none"] } = { p: {} };
console.log(q, head);

// Swap without a temporary, and destructuring in parameters.
let x = 1, y = 2;
[x, y] = [y, x];
console.log(x, y);
const area = ({ w, h = w }) => w * h;
console.log(area({ w: 3 }), area({ w: 3, h: 4 }));
for (const [k, v] of Object.entries({ one: 1, two: 2 })) console.log(k, v);

// Spread and computed keys.
const base = { a: 1, b: 2 };
const copy = { ...base, b: 3, ["c" + 1]: 4 };
console.log(JSON.stringify(copy), JSON.stringify([...[1, 2], ...[3]]));
console.log(Math.max(...[3, 9, 4]), JSON.stringify([..."hey"]));
const key = "dyn";
const shorthand = { key, [`${key}_2`]: 2, method() { return 1; } };
console.log(JSON.stringify(shorthand));

// Optional chaining and nullish operators.
const config = { server: { port: 0 }, list: null };
console.log(config.server?.port, config.client?.port, config.list?.[0], config.fn?.());
console.log(config.server.port || 8080, config.server.port ?? 8080);
let cache = null, label = "", ready = true;
cache ??= "filled";
label ||= "fallback";
ready &&= "still ready";
console.log(cache, label, ready);

// Other operators.
console.log(2 ** 10, (-2) ** 3, 7 % 3, -7 % 3, 5 / 2 | 0, ~5, 5 >> 1, -5 >>> 28);
console.log("a" in { a: 1 }, 1 in [5, 6], void 0, (1, 2, 3), typeof void 0);
let n = 5;
console.log(n++, ++n, n--, --n, n);
console.log(JSON.stringify([[] + [], [] + {}, 1 + "2", "3" - 1, +"4", +true, !!"x"]));
console.log(delete base.a, JSON.stringify(base), "z" in base);
const big = 5, small = 3;
console.log(big > small ? "big" : "small", big > 4 && small < 4, null ?? "n");
