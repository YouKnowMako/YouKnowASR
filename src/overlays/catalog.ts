import type { OverlayStyle } from "../types";

export interface OverlayMeta {
  id: OverlayStyle;
  num: string;
  name: string;
  width: number;
  height: number;
  hasLiveText: boolean;
}

export const OVERLAY_PAD_X = 26;
export const OVERLAY_PAD_Y = 26;
export const OVERLAY_MAX_WIDTH = 620;
export const OVERLAY_MAX_HEIGHT = 460;

export const OVERLAY_CATALOG: OverlayMeta[] = [
  { id: "hex_hud", num: "01", name: "Hex Dot Scope", width: 136, height: 56, hasLiveText: true },
  { id: "handy_pill", num: "02", name: "Handy Pill", width: 392, height: 156, hasLiveText: true },
];

export const FIXED_OVERLAY_STYLES: OverlayStyle[] = ["hex_hud", "handy_pill"];

export function isFixedOverlay(style: OverlayStyle): boolean {
  return FIXED_OVERLAY_STYLES.includes(style);
}

export function getOverlayMeta(style: OverlayStyle): OverlayMeta {
  return OVERLAY_CATALOG.find((o) => o.id === style) ?? OVERLAY_CATALOG[0];
}
