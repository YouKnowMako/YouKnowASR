import type { OverlayStyle } from "../types";

export interface OverlayMeta {
  id: OverlayStyle;
  num: string;
  name: string;
  width: number;
  height: number;
  hasLiveText: boolean;
}

/**
 * Transparent padding reserved around every overlay card so outer shadows
 * and subtle glows never touch the window edge (>= offset + blur * 1.5 + 8px).
 */
export const OVERLAY_PAD_X = 26;
export const OVERLAY_PAD_Y = 26;
export const OVERLAY_MAX_WIDTH = 620;
export const OVERLAY_MAX_HEIGHT = 460;

export const OVERLAY_CATALOG: OverlayMeta[] = [
  { id: "hex_hud", num: "01", name: "Hex Dot Scope", width: 136, height: 56, hasLiveText: true },
  { id: "handy_pill", num: "02", name: "Handy Pill", width: 392, height: 156, hasLiveText: true },
  { id: "hex_classic", num: "03", name: "Hex Classic", width: 136, height: 56, hasLiveText: true },
  { id: "frosted_glass_pill", num: "04", name: "Frosted Glass Pill", width: 272, height: 96, hasLiveText: false },
  { id: "titanium_orb", num: "05", name: "Titanium Orb", width: 140, height: 140, hasLiveText: false },
];

export const FIXED_OVERLAY_STYLES: OverlayStyle[] = [
  "hex_hud",
  "hex_classic",
  "handy_pill",
];

export function isFixedOverlay(style: OverlayStyle): boolean {
  return FIXED_OVERLAY_STYLES.includes(style);
}

export function getOverlayMeta(style: OverlayStyle): OverlayMeta {
  return OVERLAY_CATALOG.find((o) => o.id === style) ?? OVERLAY_CATALOG[0];
}
