import { dictionaries, translateIn } from "./i18n";

const { en, zh } = dictionaries;

const placeholders = (value: string): string[] =>
  (value.match(/\{[A-Za-z]+\}/g) ?? []).sort();

// CJK ideographs plus CJK / full-width punctuation.
const CHINESE = /[\u3000-\u303f\u3400-\u9fff\uf900-\ufaff\uff00-\uffef]/;

describe("i18n dictionaries", () => {
  it("define exactly the same keys in en and zh", () => {
    expect(Object.keys(zh).sort()).toEqual(Object.keys(en).sort());
  });

  it("use the same {placeholders} in both languages", () => {
    Object.keys(en).forEach((key) => {
      expect([key, placeholders(zh[key] ?? "")]).toEqual([
        key,
        placeholders(en[key]),
      ]);
    });
  });

  it("have no empty strings", () => {
    [en, zh].forEach((dict) => {
      Object.entries(dict).forEach(([key, value]) => {
        expect([key, value.trim().length > 0]).toEqual([key, true]);
      });
    });
  });

  it("show no Chinese in English mode", () => {
    // The one exception is the language toggle, which names the OTHER
    // language in that language.
    const allowed = new Set(["toolbar.language"]);
    const offenders = Object.entries(en)
      .filter(([key, value]) => !allowed.has(key) && CHINESE.test(value))
      .map(([key]) => key);
    expect(offenders).toEqual([]);
  });
});

describe("translateIn", () => {
  it("fills placeholders", () => {
    expect(translateIn("en", "rooms.players", { n: 3 })).toBe("3 players");
    expect(translateIn("zh", "rooms.players", { n: 3 })).toBe("3 位玩家");
  });

  it("takes values literally, whatever a player chose to be called", () => {
    // `$&` and friends mean something to String.replace; a name is just a name.
    expect(translateIn("en", "reset.wants", { name: "$& $1 $$" })).toBe(
      "$& $1 $$ wants to reset the game",
    );
    // A value that looks like a placeholder is not filled in a second time.
    expect(translateIn("en", "points.willGoUp", { name: "{n}", n: 2 })).toBe(
      "{n}'s team will go up 2 level(s)",
    );
  });

  it("leaves a placeholder it was given no value for", () => {
    expect(translateIn("en", "rooms.players", {})).toBe("{n} players");
  });

  it("falls back to English, then to the key", () => {
    expect(translateIn("zh", "no.such.key")).toBe("no.such.key");
    expect(translateIn("en", "no.such.key", { n: 1 })).toBe("no.such.key");
  });
});
