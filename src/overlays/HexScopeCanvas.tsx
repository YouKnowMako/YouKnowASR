import { useEffect, useRef } from "react";
import type { OverlayMode } from "./OverlayRenderer";
import {
  DEFAULT_HEX_TUNING,
  HexScope,
  hexDemoLoudness,
  hexLoudnessFromLevel,
  hexPalette,
  type HexFrame,
  type HexPose,
  type HexStage,
} from "./hexScope";

const CANVAS_W = 136;
const CANVAS_H = 56;

function sstep(edge0: number, edge1: number, x: number): number {
  const t = Math.min(1, Math.max(0, (x - edge0) / (edge1 - edge0)));
  return t * t * (3 - 2 * t);
}

function roundedBox(
  px: number,
  py: number,
  hx: number,
  hy: number,
  radius: number,
): number {
  const qx = Math.abs(px) - hx + radius;
  const qy = Math.abs(py) - hy + radius;
  const ox = Math.max(qx, 0);
  const oy = Math.max(qy, 0);
  return (
    Math.sqrt(ox * ox + oy * oy) + Math.min(Math.max(qx, qy), 0) - radius
  );
}

function coverage(distance: number, softness: number): number {
  return sstep(softness, -softness, distance);
}

function stageForMode(mode: OverlayMode): HexStage {
  switch (mode) {
    case "recording":
      return "recording";
    case "processing":
    case "loading":
      return "processing";
    case "done":
      return "done";
    case "canceled":
    case "error":
      return "failed";
    default:
      return "recording";
  }
}

function drawScope(
  ctx: CanvasRenderingContext2D,
  scope: HexScope,
  dpr: number,
  reduceMotion: boolean,
) {
  const pose: HexPose = scope.pose();
  const palette = hexPalette(true, pose, scope.tuning.saturation);
  const W = Math.round(CANVAS_W * dpr);
  const H = Math.round(CANVAS_H * dpr);
  if (ctx.canvas.width !== W || ctx.canvas.height !== H) {
    ctx.canvas.width = W;
    ctx.canvas.height = H;
  }
  const img = ctx.createImageData(W, H);
  const data = img.data;
  const n = W * H;
  const pr = new Float32Array(n);
  const pg = new Float32Array(n);
  const pb = new Float32Array(n);
  const pa = new Float32Array(n);
  const shapeArr = new Float32Array(n);
  const scale = Math.max(pose.scale, 0.001);
  const pixel = 1 / (dpr * scale);
  const softness = Math.max(pose.softness, 0);
  const aa = pixel * 0.75 + softness * 0.72;
  const halfW = pose.width / 2;
  const halfH = pose.height / 2;
  const radius = Math.min(Math.max(pose.height / 2, 0), pose.height / 2);
  const cols = scope.columns;
  const rows = scope.rows;
  const pitch = scope.tuning.spacing;
  const centerOffsetX = (cols - 1) / 2;
  const centerOffsetY = (rows - 1) / 2;
  const shift = pose.shift;
  const unlit = 0.07;
  const full = 0.96;
  const curve = 0.9;
  const presence = 0.5 + 0.5 * Math.max(pose.live, pose.cool);
  const dotHalfHx = halfW;
  const dotHalfHy = halfH;

  const composite = (
    idx: number,
    r: number,
    g: number,
    b: number,
    alphaIn: number,
  ) => {
    const alpha = Math.min(1, Math.max(0, alphaIn));
    if (alpha <= 0) return;
    const inv = 1 - alpha;
    pr[idx] = r * alpha + pr[idx] * inv;
    pg[idx] = g * alpha + pg[idx] * inv;
    pb[idx] = b * alpha + pb[idx] * inv;
    pa[idx] = alpha + pa[idx] * inv;
  };

  const cx = W / 2;
  const cy = H / 2;

  for (let y = 0; y < H; y++) {
    const wy = (y + 0.5 - cy) / dpr;
    for (let x = 0; x < W; x++) {
      const idx = y * W + x;
      const wx = (x + 0.5 - cx) / dpr;
      const px = wx / scale;
      const py = wy / scale;
      const dist = roundedBox(px, py, halfW, halfH, radius);
      const shape = coverage(dist, aa);
      shapeArr[idx] = shape;
      // Shadow
      const shadowDist = roundedBox(px, py - 3.0, halfW, halfH, radius);
      const shadowAlpha =
        palette.shadow[3] * (0.5 - 0.5 * Math.tanh(shadowDist / 6.5));
      composite(
        idx,
        palette.shadow[0],
        palette.shadow[1],
        palette.shadow[2],
        shadowAlpha,
      );
      // Plate
      composite(
        idx,
        palette.plate[0],
        palette.plate[1],
        palette.plate[2],
        palette.plate[3] * shape,
      );
      // Rim
      const rimCov = coverage(Math.abs(dist) - 0.3, aa);
      composite(
        idx,
        palette.rim[0],
        palette.rim[1],
        palette.rim[2],
        palette.rim[3] * rimCov,
      );
      // Glow
      if (pose.glow > 0.01) {
        const reach = 34 + 20 * pose.glow;
        const len = Math.sqrt(px * px + py * py);
        const t = Math.min(1, Math.max(0, len / reach));
        const strength = 0.3 * 0.55 * Math.min(1, pose.glow);
        const mr = palette.base[0] + (palette.core[0] - palette.base[0]) * 0.5;
        const mg = palette.base[1] + (palette.core[1] - palette.base[1]) * 0.5;
        const mb = palette.base[2] + (palette.core[2] - palette.base[2]) * 0.5;
        composite(
          idx,
          mr + (palette.base[0] - mr) * t,
          mg + (palette.base[1] - mg) * t,
          mb + (palette.base[2] - mb) * t,
          strength * (1 - t) * shape,
        );
      }
    }
  }

  // Dots
  for (let j = 0; j < rows; j++) {
    for (let i = 0; i < cols; i++) {
      const ddx = (i - centerOffsetX) * pitch + shift;
      const ddy = (j - centerOffsetY) * pitch;
      const cap = -roundedBox(
        ddx,
        ddy,
        dotHalfHx,
        dotHalfHy,
        radius,
      );
      const mask = sstep(1.4, 4.6, cap);
      if (mask <= 0) continue;
      const valueIdx = (j * cols + i) * 2;
      const power = Math.max(scope.dots[valueIdx] ?? 0, 1e-5);
      const fresh = scope.dots[valueIdx + 1] ?? 0;
      const rowRatio = Math.abs(ddy) / halfH;
      const floorAlpha =
        unlit * (1 - 0.7 * sstep(0.35, 0.95, rowRatio)) * presence * pose.grid;
      const alpha =
        floorAlpha +
        (full - floorAlpha) *
          Math.pow(power, curve * (1.4 + (1.0 - 1.4) * fresh));
      const dotRadius =
        (0.25 + 0.17 * Math.pow(power, 0.6)) *
        (1.0 + (0.82 + (1.0 - 0.82) * fresh - 1.0) * sstep(0.03, 0.2, power)) *
        pitch;
      const coreMix =
        Math.min(0.9, Math.max(0, power * power * 1.1)) *
        (0.3 + (1.0 - 0.3) * fresh);
      const cr =
        palette.base[0] + (palette.core[0] - palette.base[0]) * coreMix;
      const cg =
        palette.base[1] + (palette.core[1] - palette.base[1]) * coreMix;
      const cb =
        palette.base[2] + (palette.core[2] - palette.base[2]) * coreMix;
      const reachPx = (dotRadius * 2 + aa + 0.8) * dpr * scale;
      const dcx = cx + ddx * scale * dpr;
      const dcy = cy + ddy * scale * dpr;
      const x0 = Math.max(0, Math.floor(dcx - reachPx));
      const x1 = Math.min(W - 1, Math.ceil(dcx + reachPx));
      const y0 = Math.max(0, Math.floor(dcy - reachPx));
      const y1 = Math.min(H - 1, Math.ceil(dcy + reachPx));
      for (let y = y0; y <= y1; y++) {
        const wy = (y + 0.5 - cy) / dpr;
        const py = wy / scale;
        for (let x = x0; x <= x1; x++) {
          const wx = (x + 0.5 - cx) / dpr;
          const px = wx / scale;
          const idx = y * W + x;
          const shape = shapeArr[idx];
          if (shape <= 0) continue;
          const fromCenter = Math.hypot(px - ddx, py - ddy);
          if (power > 0.05) {
            const haloAlpha =
              0.132 *
              power *
              power *
              mask *
              shape *
              coverage(fromCenter - dotRadius * 2, aa);
            composite(idx, cr, cg, cb, haloAlpha);
          }
          const coreAlpha =
            alpha * mask * shape * coverage(fromCenter - dotRadius, aa);
          composite(idx, cr, cg, cb, coreAlpha);
        }
      }
    }
  }

  const opacity = pose.opacity;
  for (let i = 0; i < n; i++) {
    const a = pa[i] * opacity;
    if (a <= 0.0005) continue;
    const o = i * 4;
    const inv = 1 / Math.max(pa[i], 1e-6);
    data[o] = Math.min(255, Math.max(0, Math.round(pr[i] * inv * 255)));
    data[o + 1] = Math.min(255, Math.max(0, Math.round(pg[i] * inv * 255)));
    data[o + 2] = Math.min(255, Math.max(0, Math.round(pb[i] * inv * 255)));
    data[o + 3] = Math.min(255, Math.max(0, Math.round(a * 255)));
  }
  void reduceMotion;
  ctx.putImageData(img, 0, 0);
}

export default function HexScopeCanvas({
  mode,
  level,
  loudness,
  preview = false,
}: {
  mode: OverlayMode;
  level: number;
  loudness?: number;
  preview?: boolean;
}) {
  const canvasRef = useRef<HTMLCanvasElement | null>(null);
  const propsRef = useRef({ mode, level, loudness, preview });
  propsRef.current = { mode, level, loudness, preview };

  useEffect(() => {
    const canvas = canvasRef.current;
    if (!canvas) return;
    const ctx = canvas.getContext("2d");
    if (!ctx) return;
    const dpr = Math.min(window.devicePixelRatio || 1, 2.5);
    const scope = new HexScope(DEFAULT_HEX_TUNING);
    const reduceMotion =
      typeof window.matchMedia === "function" &&
      window.matchMedia("(prefers-reduced-motion: reduce)").matches;
    scope.restart(reduceMotion);
    let raf = 0;
    let last = performance.now();
    let startTime = performance.now();
    let lastMode: OverlayMode | null = null;

    const tick = (now: number) => {
      const p = propsRef.current;
      const dt = Math.min(Math.max((now - last) / 1000, 0), 0.25);
      last = now;
      const elapsed = (now - startTime) / 1000;
      if (lastMode !== null && p.mode !== lastMode) {
        if (p.mode === "recording" && lastMode !== "recording") {
          scope.restart(reduceMotion);
        }
      }
      if (lastMode === null) {
        lastMode = p.mode;
      } else if (p.mode !== lastMode) {
        lastMode = p.mode;
      }
      const stage = stageForMode(p.mode);
      const visible =
        p.mode === "recording" ||
        p.mode === "processing" ||
        p.mode === "loading" ||
        p.mode === "done" ||
        p.mode === "canceled" ||
        p.mode === "error";
      const loud = p.preview
        ? hexDemoLoudness(elapsed)
        : stage === "recording"
          ? (p.loudness ?? hexLoudnessFromLevel(p.level))
          : -120;
      const frame: HexFrame = {
        stage,
        visible,
        loudness: loud,
        reduceMotion,
      };
      scope.advance(dt, frame);
      drawScope(ctx, scope, dpr, reduceMotion);
      raf = window.requestAnimationFrame(tick);
    };
    raf = window.requestAnimationFrame(tick);
    return () => window.cancelAnimationFrame(raf);
  }, []);

  return (
    <canvas
      ref={canvasRef}
      style={{
        width: CANVAS_W,
        height: CANVAS_H,
        display: "block",
      }}
      aria-hidden="true"
    />
  );
}
