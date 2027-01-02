const text = "Order #123 shipped on 2024-03-15, order #456 on 2024-04-02.";

console.log(/\d+/.test(text), text.match(/#(\d+)/)[1], text.match(/#\d+/g).join());
console.log(text.search(/\d{4}/), "a.b".split(/\./).length, /^abc$/i.test("ABC"));

// Named groups and the d flag (match indices).
const date = /(?<year>\d{4})-(?<month>\d{2})-(?<day>\d{2})/d.exec(text);
console.log(date.groups.year, date.groups.month, date.groups.day, date.index, date.indices[0].join("-"));
console.log(JSON.stringify(date.groups));

// matchAll and replace with a function or with named references.
for (const m of text.matchAll(/#(?<id>\d+)/g)) console.log("id", m.groups.id, "at", m.index);
console.log(text.replace(/(?<y>\d{4})-(?<m>\d{2})-(?<d>\d{2})/g, "$<d>/$<m>/$<y>"));
console.log("a1b22".replace(/\d+/g, (digits) => `[${digits.length}]`), "x-y".replace(/(\w)-(\w)/, "$2-$1"));
console.log("aaa".replace(/a/, "b"), "aaa".replace(/a/g, "$&$&"), "price".replace("price", "$$5"));

// Lookahead, lookbehind and backreferences.
console.log("100px 200em".match(/\d+(?=px)/)[0], "$40 and 50".match(/(?<=\$)\d+/)[0], "x1 y2".match(/(?<!x)\d/)[0]);
console.log("abc123".match(/[a-z]+(?!\d)/)[0], /(\w)\1/.test("hello"), /(?<q>['"]).*?\k<q>/.exec(`say "hi" now`)[0]);

// Flags.
console.log("a\nb".match(/^b$/m)[0], /a.b/s.test("a\nb"), /a.b/.test("a\nb"), "Aa".match(/a/gi).length);
console.log(/\u{1F600}/u.test("😀"), "😀".match(/./gu).length, "😀".match(/./g).length);
console.log("héllo wörld 日本".match(/\p{L}+/gu).join("|"), /\p{Lu}/u.test("É"), /\p{Script=Han}/u.test("日"));

// Sticky matching and lastIndex.
const sticky = /\d/y;
sticky.lastIndex = 2;
console.log(sticky.test("ab1"), sticky.lastIndex, sticky.test("ab1"), sticky.lastIndex);
const global = /a/g;
console.log(global.test("aa"), global.lastIndex, global.test("aa"), global.test("aa"), global.lastIndex);
console.log(/a/g.test("aa") === /a/g.test("aa"));

// split, building a regex from text, and greedy against lazy.
console.log("a1b2c3".split(/\d/).join("|"), "one, two;three".split(/[,;]\s*/).join("|"), "a1b".split(/(\d)/).join("|"));
const escaped = "a.b*c".replace(/[.*+?^${}()|[\]\\]/g, "\\$&");
console.log(escaped, new RegExp(escaped).test("a.b*c"), new RegExp("^" + escaped + "$").test("axb*c"));
console.log("<a><b>".match(/<.+>/)[0], "<a><b>".match(/<.+?>/)[0], /(a+)+b/.exec("aaab")[1]);
console.log(String(/x\/y/gi), /x/gi.flags, /x/y.sticky, new RegExp("a", "dgimsuy").flags);
