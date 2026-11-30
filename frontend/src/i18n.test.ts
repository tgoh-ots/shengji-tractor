import { dictionaries } from "./i18n";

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
