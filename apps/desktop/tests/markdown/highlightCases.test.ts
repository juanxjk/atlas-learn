import { describe, expect, it } from "vitest";
import cases from "../../../../testdata/highlightCases.json";
import randomCases from "../../../../testdata/highlightRandomCases.json";
import { parseMarkers, stripIds } from "$lib/markdown/highlightSyntax";

// The same cases are checked against the Rust core (crates/core/src/notes/highlights.rs), so both read
// highlights the same way.
describe("shared highlight cases", () => {
  it("has enough cases", () => {
    expect(cases.length).toBeGreaterThanOrEqual(50);
  });

  for (const c of cases) {
    it(c.name, () => {
      const markers = parseMarkers(c.body);
      expect(markers.map((m) => ({ text: c.body.slice(m.textFrom, m.textTo), color: m.color, id: m.id }))).toEqual(
        c.markers,
      );
      let plain = "";
      let at = 0;
      for (const m of markers) {
        plain += c.body.slice(at, m.from) + c.body.slice(m.textFrom, m.textTo);
        at = m.to;
      }
      expect(plain + c.body.slice(at)).toBe(c.plain);
      expect(stripIds(c.body)).toBe(c.stripped);
    });
  }

  it("reads every case the same with CRLF and CR line ends", () => {
    for (const c of cases)
      for (const eol of ["\r\n", "\r"]) {
        const body = c.body.replace(/\r\n/g, "\n").replace(/\n/g, eol);
        expect(parseMarkers(body).length, `${c.name} ${JSON.stringify(eol)}`).toBe(parseMarkers(c.body).length);
      }
  });

  it("reads the generated cases as recorded", () => {
    for (const c of randomCases)
      expect(
        parseMarkers(c.body).map((m) => ({ text: c.body.slice(m.textFrom, m.textTo), color: m.color, id: m.id })),
        JSON.stringify(c.body),
      ).toEqual(c.markers);
  });
});
