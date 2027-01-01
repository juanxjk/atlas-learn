const data = { name: "Ana", tags: ["a", "b"], nested: { ok: true, none: null }, skip: undefined, fn() {}, when: new Date(0) };
console.log(JSON.stringify(data));
console.log(JSON.stringify(data.nested, null, 2));
console.log(JSON.stringify(data.tags, null, "--"));
console.log(JSON.stringify(data, ["name", "tags"]));
console.log(JSON.stringify(data, (key, value) => (typeof value === "string" ? value.toUpperCase() : value), 1).length);

// What JSON cannot hold.
console.log(JSON.stringify([undefined, () => 1, Symbol("s"), NaN, Infinity, -0, 5n === 5n]));
console.log(JSON.stringify({ a: undefined, b: Symbol("x") }), JSON.stringify(undefined), JSON.stringify("q\"uote\n"));
try { JSON.stringify(5n); } catch (e) { console.log(e.name + ": BigInt"); }
const cycle = {}; cycle.self = cycle;
try { JSON.stringify(cycle); } catch (e) { console.log(e.name + ": cycle"); }

// toJSON customises one object.
class Temperature {
  constructor(c) { this.c = c; }
  toJSON() { return { celsius: this.c, fahrenheit: this.c * 9 / 5 + 32 }; }
}
console.log(JSON.stringify({ now: new Temperature(100) }));

// parse and revivers.
const parsed = JSON.parse('{"n":1,"list":[1,2,{"x":null}],"when":"2020-02-29T12:00:00.000Z"}');
console.log(parsed.n, parsed.list[2].x, typeof parsed.when);
const revived = JSON.parse('{"when":"2020-02-29T12:00:00.000Z","n":"7"}', (k, v) => (k === "when" ? new Date(v) : v));
console.log(revived.when.getUTCFullYear(), revived.when instanceof Date, revived.n);
console.log(JSON.stringify(JSON.parse("[1,2,3]", (k, v) => (Array.isArray(v) ? v : v * 2))));
for (const bad of ["{bad}", "[1,]", "", "{'a':1}", "undefined"]) {
  try { JSON.parse(bad); } catch (e) { console.log(JSON.stringify(bad), e.name); }
}

// Dates built only from fixed values, so the output never changes.
const epoch = new Date(0);
const moment = new Date(Date.UTC(2024, 1, 29, 13, 45, 30, 123));
console.log(epoch.toISOString(), moment.toISOString(), moment.getTime(), moment.valueOf() === +moment);
console.log(moment.getUTCFullYear(), moment.getUTCMonth(), moment.getUTCDate(), moment.getUTCDay(), moment.getUTCHours());
console.log(new Date("2024-03-10T08:00:00Z").toISOString(), new Date("2024-03-10T08:00:00+02:00").toISOString());
console.log(JSON.stringify(moment), moment.toJSON() === moment.toISOString());
const later = new Date(moment);
later.setUTCDate(later.getUTCDate() + 1);
console.log(later.toISOString().slice(0, 10), later - moment, Math.round((later - moment) / 3600000));
console.log(new Date(Date.UTC(2024, 0, 31) + 30 * 86400000).toISOString().slice(0, 10), new Date(NaN).getTime(), String(new Date("nope")));
console.log(Date.UTC(1970, 0, 2), new Date(8.64e15 + 1).getTime(), new Date(Date.UTC(2023, 1, 29)).toISOString().slice(0, 10));
const days = ["Sun", "Mon", "Tue", "Wed", "Thu", "Fri", "Sat"];
console.log(days[moment.getUTCDay()] + ":", new Date(Date.UTC(2000, 0, 1)).toUTCString());
