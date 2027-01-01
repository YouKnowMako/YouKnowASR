import type { CatalogItemView } from "../types";

export const LANGUAGE_NAMES: Record<string, string> = {
  en: "English",
  ml: "Malayalam",
  ta: "Tamil",
  te: "Telugu",
  kn: "Kannada",
  hi: "Hindi",
  bn: "Bengali",
  ur: "Urdu",
  mr: "Marathi",
  gu: "Gujarati",
  pa: "Punjabi",
  es: "Spanish",
  fr: "French",
  de: "German",
  it: "Italian",
  pt: "Portuguese",
  nl: "Dutch",
  sv: "Swedish",
  no: "Norwegian",
  da: "Danish",
  fi: "Finnish",
  pl: "Polish",
  cs: "Czech",
  sk: "Slovak",
  hu: "Hungarian",
  ro: "Romanian",
  bg: "Bulgarian",
  el: "Greek",
  tr: "Turkish",
  ru: "Russian",
  uk: "Ukrainian",
  be: "Belarusian",
  sr: "Serbian",
  hr: "Croatian",
  bs: "Bosnian",
  sl: "Slovenian",
  mk: "Macedonian",
  sq: "Albanian",
  lt: "Lithuanian",
  lv: "Latvian",
  et: "Estonian",
  ar: "Arabic",
  fa: "Persian",
  he: "Hebrew",
  am: "Amharic",
  sw: "Swahili",
  ha: "Hausa",
  yo: "Yoruba",
  ig: "Igbo",
  zu: "Zulu",
  af: "Afrikaans",
  zh: "Chinese",
  ja: "Japanese",
  ko: "Korean",
  vi: "Vietnamese",
  th: "Thai",
  id: "Indonesian",
  ms: "Malay",
  tl: "Filipino",
  my: "Burmese",
  km: "Khmer",
  lo: "Lao",
  ne: "Nepali",
  si: "Sinhala",
  kk: "Kazakh",
  uz: "Uzbek",
  az: "Azerbaijani",
  ka: "Georgian",
  hy: "Armenian",
  mn: "Mongolian",
};

export function languageName(code: string): string {
  const key = code.toLowerCase();
  return LANGUAGE_NAMES[key] ?? code.toUpperCase();
}

export function formatLanguages(codes: string[]): string {
  return codes.map(languageName).join(" · ");
}

export function otherLanguageForPack(
  pack: CatalogItemView | undefined,
  primary: string,
): string | null {
  if (!pack) return null;
  const key = primary.toLowerCase();
  return pack.languages.find((l) => l.toLowerCase() !== key) ?? null;
}

export function formatBytes(bytes: number): string {
  if (bytes >= 1024 * 1024) {
    return `${(bytes / (1024 * 1024)).toFixed(1)} MiB`;
  }
  return `${Math.max(1, Math.round(bytes / 1024))} KiB`;
}

export function formatTimestamp(ms: number): string {
  const date = new Date(ms);
  if (Number.isNaN(date.getTime())) return "";
  const now = new Date();
  const time = date.toLocaleTimeString([], { hour: "2-digit", minute: "2-digit" });
  const sameDay =
    date.getFullYear() === now.getFullYear() &&
    date.getMonth() === now.getMonth() &&
    date.getDate() === now.getDate();
  if (sameDay) return `Today, ${time}`;
  const yesterday = new Date(now);
  yesterday.setDate(now.getDate() - 1);
  const isYesterday =
    date.getFullYear() === yesterday.getFullYear() &&
    date.getMonth() === yesterday.getMonth() &&
    date.getDate() === yesterday.getDate();
  if (isYesterday) return `Yesterday, ${time}`;
  const day = date.toLocaleDateString([], {
    month: "short",
    day: "numeric",
    year: date.getFullYear() === now.getFullYear() ? undefined : "numeric",
  });
  return `${day}, ${time}`;
}
