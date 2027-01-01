export interface AppLanguageMeta {
  code: string;
  name: string;
  nativeName: string;
  direction?: "ltr" | "rtl";
}

export const APP_LANGUAGES: AppLanguageMeta[] = [
  { code: "en", name: "English", nativeName: "English" },
  { code: "zh", name: "Simplified Chinese", nativeName: "简体中文" },
  { code: "zh-TW", name: "Traditional Chinese", nativeName: "繁體中文" },
  { code: "es", name: "Spanish", nativeName: "Español" },
  { code: "fr", name: "French", nativeName: "Français" },
  { code: "de", name: "German", nativeName: "Deutsch" },
  { code: "ja", name: "Japanese", nativeName: "日本語" },
  { code: "ko", name: "Korean", nativeName: "한국어" },
  { code: "vi", name: "Vietnamese", nativeName: "Tiếng Việt" },
  { code: "pl", name: "Polish", nativeName: "Polski" },
  { code: "it", name: "Italian", nativeName: "Italiano" },
  { code: "ru", name: "Russian", nativeName: "Русский" },
  { code: "uk", name: "Ukrainian", nativeName: "Українська" },
  { code: "pt", name: "Portuguese", nativeName: "Português" },
  { code: "cs", name: "Czech", nativeName: "Čeština" },
  { code: "tr", name: "Turkish", nativeName: "Türkçe" },
  { code: "ar", name: "Arabic", nativeName: "العربية", direction: "rtl" },
  { code: "he", name: "Hebrew", nativeName: "עברית", direction: "rtl" },
  { code: "sv", name: "Swedish", nativeName: "Svenska" },
  { code: "bg", name: "Bulgarian", nativeName: "Български" },
  { code: "nl", name: "Dutch", nativeName: "Nederlands" },
  { code: "ne", name: "Nepali", nativeName: "नेपाली" },
  { code: "hi", name: "Hindi", nativeName: "हिन्दी" },
  { code: "da", name: "Danish", nativeName: "Dansk" },
  { code: "ca", name: "Catalan", nativeName: "Català" },
  { code: "id", name: "Indonesian", nativeName: "Bahasa Indonesia" },
  { code: "th", name: "Thai", nativeName: "ไทย" },
  { code: "hu", name: "Hungarian", nativeName: "Magyar" },
  { code: "hy", name: "Armenian", nativeName: "Հայերեն" },
];

export function languageMeta(code: string): AppLanguageMeta {
  const normalized = code.replace("_", "-");
  const exact = APP_LANGUAGES.find(
    (l) => l.code.toLowerCase() === normalized.toLowerCase(),
  );
  if (exact) return exact;
  const base = normalized.split("-")[0].toLowerCase();
  return (
    APP_LANGUAGES.find((l) => l.code.toLowerCase() === base) ??
    APP_LANGUAGES[0]
  );
}
