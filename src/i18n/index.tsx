import { createContext, useContext, useMemo, type ReactNode } from "react";
import { APP_LANGUAGES, languageMeta } from "./languages";
import locale_ar from "./locales/ar.json";
import locale_bg from "./locales/bg.json";
import locale_ca from "./locales/ca.json";
import locale_cs from "./locales/cs.json";
import locale_da from "./locales/da.json";
import locale_de from "./locales/de.json";
import locale_en from "./locales/en.json";
import locale_es from "./locales/es.json";
import locale_fr from "./locales/fr.json";
import locale_he from "./locales/he.json";
import locale_hi from "./locales/hi.json";
import locale_hu from "./locales/hu.json";
import locale_hy from "./locales/hy.json";
import locale_id from "./locales/id.json";
import locale_it from "./locales/it.json";
import locale_ja from "./locales/ja.json";
import locale_ko from "./locales/ko.json";
import locale_ne from "./locales/ne.json";
import locale_nl from "./locales/nl.json";
import locale_pl from "./locales/pl.json";
import locale_pt from "./locales/pt.json";
import locale_ru from "./locales/ru.json";
import locale_sv from "./locales/sv.json";
import locale_th from "./locales/th.json";
import locale_tr from "./locales/tr.json";
import locale_uk from "./locales/uk.json";
import locale_vi from "./locales/vi.json";
import locale_zh from "./locales/zh.json";
import locale_zh_TW from "./locales/zh-TW.json";
import custom_ar from "./custom/ar.json";
import custom_bg from "./custom/bg.json";
import custom_ca from "./custom/ca.json";
import custom_cs from "./custom/cs.json";
import custom_da from "./custom/da.json";
import custom_de from "./custom/de.json";
import custom_en from "./custom/en.json";
import custom_es from "./custom/es.json";
import custom_fr from "./custom/fr.json";
import custom_he from "./custom/he.json";
import custom_hi from "./custom/hi.json";
import custom_hu from "./custom/hu.json";
import custom_hy from "./custom/hy.json";
import custom_id from "./custom/id.json";
import custom_it from "./custom/it.json";
import custom_ja from "./custom/ja.json";
import custom_ko from "./custom/ko.json";
import custom_ne from "./custom/ne.json";
import custom_nl from "./custom/nl.json";
import custom_pl from "./custom/pl.json";
import custom_pt from "./custom/pt.json";
import custom_ru from "./custom/ru.json";
import custom_sv from "./custom/sv.json";
import custom_th from "./custom/th.json";
import custom_tr from "./custom/tr.json";
import custom_uk from "./custom/uk.json";
import custom_vi from "./custom/vi.json";
import custom_zh from "./custom/zh.json";
import custom_zh_TW from "./custom/zh-TW.json";

type Messages = Record<string, unknown>;

const LOCALES: Record<string, Messages> = {
  "ar": locale_ar as Messages,
  "bg": locale_bg as Messages,
  "ca": locale_ca as Messages,
  "cs": locale_cs as Messages,
  "da": locale_da as Messages,
  "de": locale_de as Messages,
  "en": locale_en as Messages,
  "es": locale_es as Messages,
  "fr": locale_fr as Messages,
  "he": locale_he as Messages,
  "hi": locale_hi as Messages,
  "hu": locale_hu as Messages,
  "hy": locale_hy as Messages,
  "id": locale_id as Messages,
  "it": locale_it as Messages,
  "ja": locale_ja as Messages,
  "ko": locale_ko as Messages,
  "ne": locale_ne as Messages,
  "nl": locale_nl as Messages,
  "pl": locale_pl as Messages,
  "pt": locale_pt as Messages,
  "ru": locale_ru as Messages,
  "sv": locale_sv as Messages,
  "th": locale_th as Messages,
  "tr": locale_tr as Messages,
  "uk": locale_uk as Messages,
  "vi": locale_vi as Messages,
  "zh": locale_zh as Messages,
  "zh-TW": locale_zh_TW as Messages,
};

const CUSTOM: Record<string, Messages> = {
  "ar": custom_ar as Messages,
  "bg": custom_bg as Messages,
  "ca": custom_ca as Messages,
  "cs": custom_cs as Messages,
  "da": custom_da as Messages,
  "de": custom_de as Messages,
  "en": custom_en as Messages,
  "es": custom_es as Messages,
  "fr": custom_fr as Messages,
  "he": custom_he as Messages,
  "hi": custom_hi as Messages,
  "hu": custom_hu as Messages,
  "hy": custom_hy as Messages,
  "id": custom_id as Messages,
  "it": custom_it as Messages,
  "ja": custom_ja as Messages,
  "ko": custom_ko as Messages,
  "ne": custom_ne as Messages,
  "nl": custom_nl as Messages,
  "pl": custom_pl as Messages,
  "pt": custom_pt as Messages,
  "ru": custom_ru as Messages,
  "sv": custom_sv as Messages,
  "th": custom_th as Messages,
  "tr": custom_tr as Messages,
  "uk": custom_uk as Messages,
  "vi": custom_vi as Messages,
  "zh": custom_zh as Messages,
  "zh-TW": custom_zh_TW as Messages,
};

function isObject(value: unknown): value is Messages {
  return Boolean(value) && typeof value === "object" && !Array.isArray(value);
}

function deepMerge(base: Messages, override: Messages): Messages {
  const out: Messages = { ...base };
  for (const [key, value] of Object.entries(override)) {
    const existing = out[key];
    if (isObject(existing) && isObject(value)) {
      out[key] = deepMerge(existing, value);
    } else if (value !== undefined) {
      out[key] = value;
    }
  }
  return out;
}

const BASE: Messages = deepMerge(LOCALES.en ?? {}, CUSTOM.en ?? {});
const MESSAGES: Record<string, Messages> = {};

for (const lang of APP_LANGUAGES) {
  const locale = LOCALES[lang.code] ?? {};
  const custom = CUSTOM[lang.code] ?? {};
  MESSAGES[lang.code] = deepMerge(deepMerge(BASE, locale), custom);
}

function lookup(messages: Messages, key: string): string | undefined {
  let current: unknown = messages;
  for (const part of key.split(".")) {
    if (!isObject(current)) return undefined;
    current = current[part];
  }
  return typeof current === "string" ? current : undefined;
}

export type Translate = (key: string, vars?: Record<string, string | number>) => string;

export function createTranslator(language: string): { t: Translate; dir: "ltr" | "rtl"; language: string } {
  const meta = languageMeta(language);
  const messages = MESSAGES[meta.code] ?? BASE;
  const t: Translate = (key, vars) => {
    let text = lookup(messages, key) ?? lookup(BASE, key) ?? key;
    if (vars) {
      for (const [name, value] of Object.entries(vars)) {
        text = text.split(`{{${name}}}`).join(String(value));
      }
    }
    return text;
  };
  return { t, dir: meta.direction ?? "ltr", language: meta.code };
}

const I18nContext = createContext<{ t: Translate; dir: "ltr" | "rtl"; language: string }>({
  t: (key) => key,
  dir: "ltr",
  language: "en",
});

export function I18nProvider({ language, children }: { language: string; children: ReactNode }) {
  const value = useMemo(() => createTranslator(language), [language]);
  return <I18nContext.Provider value={value}>{children}</I18nContext.Provider>;
}

export function useT() {
  return useContext(I18nContext);
}

export { APP_LANGUAGES };
