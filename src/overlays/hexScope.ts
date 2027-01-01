// Port of Hex's Dot scope simulation (`src/rune_hud/dot_scope/scope.rs`,
// `src/rune_hud/spring.rs`, `src/rune_hud/dot_scope.rs`) so YouKnowASR's Hex
// overlay animates exactly like Hex: the 240 Hz voice/trace simulation, the
// spring-morphed plate, the scanner entering, Flow processing, the done wipe
// and the coral failure state.

export type HexStage = "recording" | "processing" | "done" | "failed";

export interface HexFrame {
  stage: HexStage;
  visible: boolean;
  loudness: number;
  reduceMotion: boolean;
}

export type HexProcessing = "sweep" | "flow" | "pulse";

export interface HexTuning {
  columns: number;
  rows: number;
  spacing: number;
  width: number;
  processingWidth: number;
  height: number;
  braidSpeed: number;
  helixCycles: number;
  gain: number;
  response: number;
  release: number;
  historySpeed: number;
  phosphor: number;
  glow: number;
  saturation: number;
  shimmerPass: number;
  shimmer: number;
  transition: number;
  bounce: number;
  autoLevel: boolean;
  autoRelease: number;
  noiseFloor: number;
  processing: HexProcessing;
}

export const DEFAULT_HEX_TUNING: HexTuning = {
  columns: 43,
  rows: 9,
  spacing: 2.6,
  width: 112,
  processingWidth: 76,
  height: 26,
  braidSpeed: 1,
  helixCycles: 1.6,
  gain: 1,
  response: 6.5,
  release: 0.15,
  historySpeed: 150,
  phosphor: 0.6,
  glow: 1,
  saturation: 1,
  shimmerPass: 0.55,
  shimmer: 1,
  transition: 0.3,
  bounce: 0.15,
  autoLevel: true,
  autoRelease: 3,
  noiseFloor: -60,
  processing: "flow",
};

const PI = Math.PI;
const TAU = Math.PI * 2;
const STEP = 1 / 240;
const HISTORY = 512;
const SAMPLES_PER_COLUMN = 3;
const SPEEDS = [0.8, 1.25, 1.85, 2.6];
const BASE = [0.55, 0.42, 0.3, 0.2];
const SPATIAL = [1.4, 2.4, 3.8, 5.6];
const START_WIDTH = 30;
const ENTER = 0.42;
const LAND: Spec = { duration: 0.08, bounce: 0 };
const WIPE = 0.3;
const PASS_INSET = 9;
const PHOSPHOR_HEAD = 0.15;
const BREATH_PERIOD = 5.5;
const HIDDEN_SCALE = 0.9;
const HIDDEN_SOFTNESS = 3;
const WORK_HELIX = 2.6;
const FLOW_SPACING = 0.7;
const CARRIER_REST = 0.14;
const RING_BIRTH = 0.15;
const BEAM_FADE = 0.14;
const MORPH: Spec = { duration: 0.3, bounce: 0.15 };
const REDUCED_FADE: Spec = { duration: 0.16, bounce: 0 };

function clamp(v: number, lo: number, hi: number): number {
  return v < lo ? lo : v > hi ? hi : v;
}

function smoothstep(a: number, b: number, x: number): number {
  const t = clamp((x - a) / (b - a), 0, 1);
  return t * t * (3 - 2 * t);
}

function bump(d: number, w: number): number {
  const q = d / w;
  return Math.exp(-q * q);
}

function hermite(start: number, speed: number, end: number, t: number): number {
  const u = clamp(t, 0, 1);
  const u2 = u * u;
  const u3 = u2 * u;
  return (
    (2 * u3 - 3 * u2 + 1) * start +
    (u3 - 2 * u2 + u) * WIPE * speed +
    (3 * u2 - 2 * u3) * end
  );
}

function passPosition(p: number): number {
  return 0.5 - 0.5 * Math.cos(PI * clamp(p, 0, 1));
}

function remEuclid(a: number, b: number): number {
  const r = a % b;
  return r < 0 ? r + b : r;
}

export function hexDemoLevel(time: number): number {
  const PHRASE = 2.4;
  const SPOKEN = 1.7;
  const phrase = Math.floor(time / PHRASE);
  const t = time - phrase * PHRASE;
  if (t > SPOKEN) return 0.04;
  const shape = Math.pow(Math.sin((PI * t) / SPOKEN), 0.4);
  const rate = TAU * (4.3 + 0.6 * Math.sin(phrase * 1.7));
  const syllable = 0.5 + 0.5 * Math.sin(rate * t + phrase);
  const stress = 0.75 + 0.25 * Math.sin(TAU * 1.1 * t + 2 * phrase);
  return clamp(
    0.08 + 0.82 * shape * Math.pow(syllable, 1.6) * stress,
    0,
    1,
  );
}

export function hexDemoLoudness(time: number): number {
  return -58 + 28 * hexDemoLevel(time);
}

export function hexFixedLevel(loudness: number): number {
  return clamp((loudness + 40) / 30, 0, 1);
}

export function hexLoudnessFromLevel(level: number): number {
  const rms = Math.max(0, level) / 5;
  return 20 * Math.log10(Math.max(rms, 1e-6));
}

interface Spec {
  duration: number;
  bounce: number;
}

function specOmega(spec: Spec): number {
  return TAU / Math.max(spec.duration, 0.01);
}

function specZeta(spec: Spec): number {
  if (spec.bounce >= 0) return Math.max(1 - spec.bounce, 0);
  return 1 / Math.max(1 + spec.bounce, 0.01);
}

class Spring {
  x: number;
  v: number;
  target: number;

  constructor(x: number) {
    this.x = x;
    this.v = 0;
    this.target = x;
  }

  jump(x: number) {
    this.x = x;
    this.v = 0;
    this.target = x;
  }

  stepTo(target: number, spec: Spec, dt: number) {
    this.target = target;
    this.step(spec, dt);
  }

  private step(spec: Spec, dt: number) {
    if (dt <= 0 || !Number.isFinite(dt)) return;
    const omega = specOmega(spec);
    const zeta = specZeta(spec);
    const x0 = this.x - this.target;
    const v0 = this.v;
    if (zeta < 1 - 1e-4) {
      const decay = zeta * omega;
      const omegaD = omega * Math.sqrt(1 - zeta * zeta);
      const exp = Math.exp(-decay * dt);
      const sin = Math.sin(omegaD * dt);
      const cos = Math.cos(omegaD * dt);
      const sinOverD = sin / omegaD;
      this.x =
        this.target +
        exp * (x0 * (cos + decay * sinOverD) + v0 * sinOverD);
      this.v =
        exp * (-x0 * omega * omega * sinOverD + v0 * (cos - decay * sinOverD));
    } else if (zeta > 1 + 1e-4) {
      const root = Math.sqrt(zeta * zeta - 1);
      const rootSum = zeta + root;
      const slowRoot = -omega / rootSum;
      const fastRoot = -omega * rootSum;
      const denom = slowRoot - fastRoot;
      const slowExp = Math.exp(slowRoot * dt);
      const fastExp = Math.exp(fastRoot * dt);
      const p00 = (-fastRoot * slowExp + slowRoot * fastExp) / denom;
      const p01 = (slowExp - fastExp) / denom;
      const p10 = (slowRoot * fastRoot * (fastExp - slowExp)) / denom;
      const p11 = (slowRoot * slowExp - fastRoot * fastExp) / denom;
      this.x = this.target + p00 * x0 + p01 * v0;
      this.v = p10 * x0 + p11 * v0;
    } else {
      const exp = Math.exp(-omega * dt);
      const c = v0 + omega * x0;
      this.x = this.target + (x0 + c * dt) * exp;
      this.v = (v0 - omega * c * dt) * exp;
    }
  }
}

class AutoLevel {
  peak = -30;
  room = -55;

  step(loudness: number, h: number, release: number, noiseFloor: number): number {
    const db = Math.max(loudness, -120);
    const follow = (value: number, target: number, time: number) =>
      value + (target - value) * (1 - Math.exp(-h / Math.max(time, 1e-3)));
    const roomTime = db < this.room ? 0.3 : 6.0;
    this.room = follow(this.room, db, roomTime);
    const lowest = Math.max(this.room, noiseFloor) + 16.0;
    if (db > this.peak) {
      this.peak = follow(this.peak, db, 0.04);
    } else {
      this.peak = follow(this.peak, lowest, release);
    }
    this.peak = Math.max(this.peak, lowest);
    return this.level(db, noiseFloor);
  }

  level(loudness: number, noiseFloor: number): number {
    const low = Math.max(
      Math.max(this.room, noiseFloor) + 5.0,
      this.peak - 24.0,
    );
    return clamp((loudness - low) / Math.max(this.peak - low, 1.0), 0, 1);
  }
}

class Voice {
  level = 0;
  reservoir = 0;
  energy = 0;
  kick = 0;
  kickVelocity = 0;
  band = 0;

  step(raw: number, h: number) {
    const previous = this.level;
    let time = raw > this.level ? 0.035 : 0.095;
    this.level += (raw - this.level) * (1 - Math.exp(-h / time));
    const rise = Math.max((this.level - previous) / h, 0);
    this.reservoir += (1.75 * this.level * this.level - this.reservoir / 1.8) * h;
    this.energy = 1 - Math.exp(-this.reservoir * 1.45);
    const w = TAU * 1.3;
    const z = 0.22;
    this.kickVelocity +=
      (-w * w * this.kick -
        2 * z * w * this.kickVelocity +
        15 * rise +
        2.2 * this.level) *
      h;
    this.kick += this.kickVelocity * h;
    time = raw > this.band ? 0.025 : 0.14;
    this.band += (raw - this.band) * (1 - Math.exp(-h / time));
  }
}

class Trace {
  envelope = 0;
  amplitude = 0;
  amplitudeVelocity = 0;
  glowFast = 0;
  glowSpring = 0;
  glowSpringVelocity = 0;
  glowSlow = 0;
  glow = 0;
  phases: [number, number, number, number];
  history = new Float32Array(HISTORY * 5);
  head = 0;

  constructor(phases: [number, number, number, number]) {
    this.phases = phases;
  }

  tick(voice: Voice, live: number, speed: number, tuning: HexTuning, h: number) {
    const follow = (value: number, target: number, rise: number, fall: number) => {
      const time = target > value ? rise : fall;
      return value + (target - value) * (1 - Math.exp(-h / time));
    };
    this.envelope = follow(this.envelope, voice.level, 0.022, tuning.release);
    const w = TAU * tuning.response;
    const z = 0.52;
    this.amplitudeVelocity +=
      (-w * w * (this.amplitude - this.envelope) -
        2 * z * w * this.amplitudeVelocity) *
      h;
    this.amplitude += this.amplitudeVelocity * h;
    this.glowFast = follow(this.glowFast, voice.level, 0.045, 0.13);
    const gw = TAU * 3.6;
    const gz = 0.5;
    this.glowSpringVelocity +=
      (-gw * gw * (this.glowSpring - this.glowFast) -
        2 * gz * gw * this.glowSpringVelocity) *
      h;
    this.glowSpring += this.glowSpringVelocity * h;
    this.glowSlow = follow(this.glowSlow, voice.level, 0.15, 0.7);
    const swell =
      0.8 * Math.max(this.glowSpring - 0.25, 0) +
      0.04 * Math.max(voice.kick, -0.5);
    this.glow =
      Math.min(
        Math.max(swell, 0) + 0.42 * this.glowSlow + 0.2 * voice.energy,
        1.15,
      ) * live;
    const go = 0.6 + 1.1 * Math.min(this.envelope * 1.6, 1.0);
    for (let i = 0; i < 4; i++) {
      this.phases[i] =
        (this.phases[i] + h * TAU * SPEEDS[i] * go * speed) % TAU;
    }
    const emphasis =
      0.35 + 0.65 * Math.min(voice.band / (voice.band + 0.06), 2.0);
    const offset = this.head * 5;
    const amplitude = Math.max(this.amplitude, 0) * live;
    this.history[offset] = amplitude;
    for (let c = 0; c < 4; c++) {
      this.history[offset + 1 + c] = amplitude * BASE[c] * emphasis;
    }
    this.head = (this.head + 1) % HISTORY;
  }

  past(delay: number, channel: number): number {
    const d = Math.min(delay / STEP, HISTORY - 2);
    const i = Math.floor(d);
    const k = d - i;
    const a = (this.head + 2 * HISTORY - 1 - i) % HISTORY;
    const b = (a + HISTORY - 1) % HISTORY;
    return (
      this.history[a * 5 + channel] * (1 - k) +
      this.history[b * 5 + channel] * k
    );
  }
}

type Working =
  | { kind: "flow"; offset: number; spacing: number }
  | { kind: "pulse"; time: number; period: number; speed: number };

function workingLight(working: Working, x: number, halfWidth: number): number {
  if (working.kind === "flow") {
    const { offset, spacing } = working;
    const d = remEuclid(x - offset + spacing / 2, spacing) - spacing / 2;
    return bump(d, 7.0);
  }
  const d = Math.abs(x);
  let light = 0;
  let age = remEuclid(working.time, working.period);
  while (age * working.speed < halfWidth + 12 && age <= working.time + 1e-4) {
    const radius = age * working.speed;
    const fade =
      smoothstep(0, RING_BIRTH, age) *
      (1 - 0.6 * smoothstep(0.3 * halfWidth, halfWidth, radius));
    light += bump(d - radius, 6.0) * fade;
    age += working.period;
  }
  return Math.min(light, 1.0);
}

type Envelope =
  | { kind: "enter"; reach: number; head: number; unfold: number }
  | { kind: "process"; iron: number; front: number; head: number }
  | {
      kind: "work";
      working: Working;
      head: number;
      swell: number;
      halfWidth: number;
    }
  | {
      kind: "clear";
      front: number;
      head: number;
      beam: number;
      beamAt: number;
      field: number;
      working: Working;
      glow: number;
      swell: number;
      halfWidth: number;
    };

interface Scan {
  helix: number;
  decay: number;
  tail: number;
  grid: number;
  envelope: Envelope;
}

function scanAt(scan: Scan, x: number): [number, number, number] {
  const env = scan.envelope;
  switch (env.kind) {
    case "enter": {
      const d = Math.abs(x);
      const drawn =
        env.unfold *
        (1 -
          smoothstep(Math.max(env.reach - 14, 0), Math.max(env.reach, 0.001), d));
      const amplitude =
        drawn *
        (1 -
          smoothstep(
            Math.max(env.reach - 22, 0),
            Math.max(env.reach - 3, 0.001),
            d,
          ));
      const beam = env.head * bump(d - env.reach, 6.0);
      const swell =
        1.8 *
        env.unfold *
        (env.head / 2.8) *
        bump(d - Math.max(env.reach - 14, 0), 14.0);
      return [amplitude, amplitude + beam, swell];
    }
    case "process":
      return [
        env.iron,
        env.iron + env.head * bump(x - env.front, 5.0),
        0,
      ];
    case "work": {
      const light = workingLight(env.working, x, env.halfWidth);
      return [1.0, 1.0 + env.head * light, env.swell * light];
    }
    case "clear": {
      const d = Math.abs(x);
      const keep = env.field * smoothstep(env.front - 12, env.front - 2, d);
      const light = workingLight(env.working, x, env.halfWidth);
      return [
        keep,
        keep * (1 + env.glow * light) +
          env.head * bump(d - env.front, 6.0) +
          env.beam * bump(x - env.beamAt, 5.0),
        keep * env.swell * light,
      ];
    }
  }
}

export interface HexPose {
  width: number;
  height: number;
  opacity: number;
  scale: number;
  softness: number;
  cool: number;
  fail: number;
  glow: number;
  grid: number;
  live: number;
  reveal: number;
  level: number;
  clock: number;
  done: number;
  shift: number;
}

export interface HexPalette {
  base: [number, number, number];
  core: [number, number, number];
  plate: [number, number, number, number];
  rim: [number, number, number, number];
  shadow: [number, number, number, number];
}

function mix3(
  a: [number, number, number],
  b: [number, number, number],
  t: number,
): [number, number, number] {
  return [
    a[0] + (b[0] - a[0]) * t,
    a[1] + (b[1] - a[1]) * t,
    a[2] + (b[2] - a[2]) * t,
  ];
}

function saturate3(
  color: [number, number, number],
  amount: number,
): [number, number, number] {
  const luma = 0.2126 * color[0] + 0.7152 * color[1] + 0.0722 * color[2];
  return color.map((c) => clamp(luma + (c - luma) * amount, 0, 1)) as [
    number,
    number,
    number,
  ];
}

export function hexPalette(
  dark: boolean,
  pose: HexPose,
  saturation: number,
): HexPalette {
  const [you, youCore, agent, agentCore, coral, coralCore] = dark
    ? ([
        [0.86, 0.83, 0.77],
        [0.98, 0.96, 0.92],
        [0.7, 0.78, 0.9],
        [0.92, 0.95, 1.0],
        [1.0, 0.38, 0.31],
        [1.0, 0.66, 0.6],
      ] as [
        [number, number, number],
        [number, number, number],
        [number, number, number],
        [number, number, number],
        [number, number, number],
        [number, number, number],
      ])
    : ([
        [0.62, 0.53, 0.4],
        [0.47, 0.38, 0.26],
        [0.4, 0.47, 0.58],
        [0.24, 0.31, 0.43],
        [0.9, 0.27, 0.21],
        [0.7, 0.18, 0.13],
      ] as [
        [number, number, number],
        [number, number, number],
        [number, number, number],
        [number, number, number],
        [number, number, number],
        [number, number, number],
      ]);
  const base = mix3(mix3(you, agent, pose.cool), coral, pose.fail);
  const core = mix3(mix3(youCore, agentCore, pose.cool), coralCore, pose.fail);
  const plate: [number, number, number, number] = dark
    ? [17 / 255, 17 / 255, 20 / 255, 0.94]
    : [252 / 255, 251 / 255, 249 / 255, 0.96];
  const rim: [number, number, number, number] = dark
    ? [1, 1, 1, 0.11]
    : [0, 0, 0, 0.09];
  const shadow: [number, number, number, number] = dark
    ? [0, 0, 0, 0.5]
    : [20 / 255, 24 / 255, 40 / 255, 0.2];
  return {
    base: saturate3(base, saturation),
    core: saturate3(core, saturation),
    plate,
    rim,
    shadow,
  };
}

export class HexScope {
  tuning: HexTuning;
  stage: HexStage = "recording";
  elapsed = 0;
  speedAtDone = 0;
  doneFrom = 0;
  flowOffset = 0;
  flowTurn = 0;
  auto = new AutoLevel();
  level = 0;
  voices: [Voice, Voice] = [new Voice(), new Voice()];
  traces: [Trace, Trace] = [
    new Trace([0.1, 1.7, 3.3, 4.6]),
    new Trace([2.4, 0.6, 5.1, 1.9]),
  ];
  live = 0;
  carrier = 0;
  time = 0;
  steps = 0;
  pending = 0;
  reduceMotion = false;
  columns = 0;
  rows = 0;
  shift = 0;
  head: [Float32Array, Float32Array] = [new Float32Array(0), new Float32Array(0)];
  tail: [Float32Array, Float32Array] = [new Float32Array(0), new Float32Array(0)];
  dots = new Float32Array(0);
  ys: [Float32Array, Float32Array] = [new Float32Array(0), new Float32Array(0)];
  brightness: [Float32Array, Float32Array] = [
    new Float32Array(0),
    new Float32Array(0),
  ];
  grid = 0;
  width = new Spring(START_WIDTH);
  opacity = new Spring(0);
  scale = new Spring(HIDDEN_SCALE);
  softness = new Spring(HIDDEN_SOFTNESS);
  cool = new Spring(0);
  fail = new Spring(0);

  constructor(tuning: HexTuning = DEFAULT_HEX_TUNING) {
    this.tuning = { ...tuning };
    this.resize();
  }

  restart(reduceMotion: boolean) {
    const auto = this.auto;
    this.stage = "recording";
    this.elapsed = 0;
    this.speedAtDone = 0;
    this.doneFrom = 0;
    this.flowOffset = 0;
    this.flowTurn = 0;
    this.auto = auto;
    this.level = 0;
    this.voices = [new Voice(), new Voice()];
    this.traces = [
      new Trace([0.1, 1.7, 3.3, 4.6]),
      new Trace([2.4, 0.6, 5.1, 1.9]),
    ];
    this.live = 0;
    this.carrier = 0;
    this.time = 0;
    this.steps = 0;
    this.pending = 0;
    this.reduceMotion = false;
    this.columns = 0;
    this.rows = 0;
    this.shift = 0;
    this.head = [new Float32Array(0), new Float32Array(0)];
    this.tail = [new Float32Array(0), new Float32Array(0)];
    this.dots = new Float32Array(0);
    this.ys = [new Float32Array(0), new Float32Array(0)];
    this.brightness = [new Float32Array(0), new Float32Array(0)];
    this.grid = 0;
    this.width = new Spring(START_WIDTH);
    this.opacity = new Spring(0);
    this.scale = new Spring(HIDDEN_SCALE);
    this.softness = new Spring(HIDDEN_SOFTNESS);
    this.cool = new Spring(0);
    this.fail = new Spring(0);
    this.resize();
    if (reduceMotion) {
      this.scale.jump(1.0);
      this.softness.jump(0.0);
      this.width.jump(this.tuning.width);
    }
  }

  private resize() {
    const columns = Math.max(1, Math.round(this.tuning.columns));
    const rows = Math.max(1, Math.round(this.tuning.rows));
    if (columns === this.columns && rows === this.rows) return;
    const wasColumns = this.columns;
    const wasRows = this.rows;
    const across = Math.floor((columns - wasColumns) / 2);
    const down = Math.floor((rows - wasRows) / 2);
    const dots = columns * rows;
    const kept = (old: Float32Array) => {
      const next = new Float32Array(dots);
      if (old.length === 0) return next;
      for (let n = 0; n < dots; n++) {
        const i = (n % columns) - across;
        const j = Math.floor(n / columns) - down;
        if (i >= 0 && i < wasColumns && j >= 0 && j < wasRows) {
          next[n] = old[j * wasColumns + i];
        }
      }
      return next;
    };
    this.head = [kept(this.head[0]), kept(this.head[1])];
    this.tail = [kept(this.tail[0]), kept(this.tail[1])];
    const power = new Float32Array(dots);
    const fresh = new Float32Array(dots);
    for (let n = 0; n < dots; n++) {
      power[n] = this.dots[n * 2] ?? 0;
      fresh[n] = this.dots[n * 2 + 1] ?? 0;
    }
    const keptPower = kept(power);
    const keptFresh = kept(fresh);
    this.dots = new Float32Array(dots * 2);
    for (let n = 0; n < dots; n++) {
      this.dots[n * 2] = keptPower[n];
      this.dots[n * 2 + 1] = keptFresh[n];
    }
    this.columns = columns;
    this.rows = rows;
    const samples = (columns - 1) * SAMPLES_PER_COLUMN + 1;
    this.ys = [new Float32Array(samples), new Float32Array(samples)];
    this.brightness = [new Float32Array(samples), new Float32Array(samples)];
  }

  pose(): HexPose {
    return {
      width: Math.max(this.width.x, this.tuning.height),
      height: this.tuning.height,
      opacity: clamp(this.opacity.x, 0, 1),
      scale: Math.max(this.scale.x, 0.01),
      softness: clamp(this.softness.x, 0, HIDDEN_SOFTNESS),
      cool: clamp(this.cool.x, 0, 1),
      fail: clamp(this.fail.x, 0, 1),
      glow:
        ((this.traces[0].glow + this.traces[1].glow) / 2) * this.tuning.glow,
      grid: this.grid,
      live: this.live,
      reveal: Math.max((this.scale.x - HIDDEN_SCALE) / (1 - HIDDEN_SCALE), 0),
      level: clamp(this.voices[0].level, 0, 1),
      clock: this.reduceMotion ? 0 : this.elapsed,
      done: this.stage === "done" ? 1 : 0,
      shift: this.shift,
    };
  }

  advance(dt: number, frame: HexFrame) {
    if (frame.stage !== this.stage) {
      if (frame.stage === "done") this.armDone();
      if (frame.stage === "processing") {
        this.flowOffset = -this.width.x / 2 - 4;
      }
      this.stage = frame.stage;
      this.elapsed = 0;
    }
    this.reduceMotion = frame.reduceMotion;
    this.pending += clamp(dt, 0, 0.25);
    while (this.pending >= STEP) {
      this.pending -= STEP;
      this.step(frame);
    }
  }

  private step(frame: HexFrame) {
    const h = STEP;
    const tuning = this.tuning;
    const recording = this.stage === "recording" && frame.visible;
    let level = 0;
    if (recording) {
      this.level = tuning.autoLevel
        ? this.auto.step(
            frame.loudness,
            h,
            tuning.autoRelease,
            tuning.noiseFloor,
          )
        : hexFixedLevel(frame.loudness);
      level = clamp(this.level * tuning.gain, 0, 1);
    } else {
      this.level = 0;
    }
    this.voices[0].step(level, h);
    this.voices[1].step(level * 0.85, h);
    const liveTarget = recording ? 1 : 0;
    this.live += (liveTarget - this.live) * (1 - Math.exp(-h / 0.55));
    const speed = frame.reduceMotion ? 0 : tuning.braidSpeed;
    for (let k = 0; k < 2; k++) {
      this.traces[k].tick(this.voices[k], this.live, speed, tuning, h);
    }
    const energy = Math.max(this.voices[0].energy, this.voices[1].energy);
    const working = this.stage === "processing" || this.stage === "done";
    const flowing = working && tuning.processing === "flow";
    this.flowTurn +=
      ((flowing ? 1 : 0) - this.flowTurn) * (1 - Math.exp(-h / 0.25));
    if (working) {
      this.flowOffset += this.flowSpeed() * h;
    }
    const rest = CARRIER_REST + 0.22 * energy;
    const turn = rest + (this.flowTurnHz() - rest) * this.flowTurn;
    this.carrier = (this.carrier + h * TAU * turn * speed) % TAU;

    let width: number;
    if (this.stage === "recording") width = tuning.width;
    else if (this.stage === "processing" || this.stage === "done")
      width = tuning.processingWidth;
    else width = this.width.target;
    const cool =
      this.stage === "processing" || this.stage === "done" ? 1.0 : 0.0;
    const fail = this.stage === "failed" ? 1.0 : 0.0;
    const shown = frame.visible ? 1.0 : 0.0;
    const fade: Spec = { duration: tuning.transition, bounce: 0 };
    const bouncy: Spec = { duration: tuning.transition, bounce: tuning.bounce };
    if (frame.reduceMotion) {
      this.width.jump(width);
      this.scale.jump(1.0);
      this.softness.jump(0.0);
      this.opacity.stepTo(shown, REDUCED_FADE, h);
      this.cool.stepTo(cool, REDUCED_FADE, h);
      this.fail.stepTo(fail, REDUCED_FADE, h);
    } else {
      const lands =
        frame.visible && this.stage === "recording" && false; // crisp start is off in stock Hex
      const arrive = lands ? LAND : fade;
      const settle = lands ? LAND : bouncy;
      this.width.stepTo(width, bouncy, h);
      this.opacity.stepTo(shown, arrive, h);
      this.scale.stepTo(frame.visible ? 1.0 : HIDDEN_SCALE, settle, h);
      this.softness.stepTo(
        frame.visible ? 0.0 : HIDDEN_SOFTNESS,
        arrive,
        h,
      );
      this.cool.stepTo(cool, fade, h);
      this.fail.stepTo(fail, fade, h);
    }
    this.elapsed += h;
    this.time += h;
    this.steps += 1;
    if (this.steps % 2 === 0) {
      this.beam(2 * h);
    }
  }

  private workPeriod(): number {
    return 2 * Math.max(this.tuning.shimmerPass, 0.05);
  }

  private flowSpacing(): number {
    return FLOW_SPACING * this.tuning.processingWidth;
  }

  private flowSpeed(): number {
    return this.flowSpacing() / this.workPeriod();
  }

  private flowTurnHz(): number {
    return (
      (this.flowSpeed() * this.tuning.helixCycles) /
      Math.max(this.width.x, 1.0)
    );
  }

  private pulseSpeed(): number {
    return (
      (this.tuning.processingWidth / 2 + 12) / (1.4 * this.workPeriod())
    );
  }

  private working(time: number): Working {
    if (this.tuning.processing === "pulse") {
      return {
        kind: "pulse",
        time,
        period: this.workPeriod(),
        speed: this.pulseSpeed(),
      };
    }
    return {
      kind: "flow",
      offset: this.flowOffset,
      spacing: this.flowSpacing(),
    };
  }

  private armDone() {
    this.speedAtDone = 1.5 * this.pulseSpeed();
    this.doneFrom = this.stage === "processing" ? this.elapsed : 0;
  }

  private processHead(elapsed: number): number {
    const pass = Math.max(this.tuning.shimmerPass, 0.05);
    return (
      (2.2 + Math.abs(Math.sin(PI * (elapsed / pass + 0.5)))) *
      smoothstep(0, 0.14, elapsed) *
      this.tuning.shimmer
    );
  }

  private processFront(elapsed: number, width: number): number {
    const pass = Math.max(this.tuning.shimmerPass, 0.05);
    const position = 0.5 - 0.5 * Math.cos(PI * (elapsed / pass + 0.5));
    return -width / 2 + PASS_INSET + (width - 2 * PASS_INSET) * position;
  }

  private scan(width: number): Scan {
    const e = this.elapsed;
    const still = (helix: number): Scan => ({
      helix,
      decay: 1,
      tail: 1,
      grid: 1,
      envelope: { kind: "enter", reach: 1e4, head: 0, unfold: 1 },
    });
    if (this.stage === "failed" || this.reduceMotion) return still(1);
    if (this.stage === "recording") {
      return {
        helix: 1,
        decay: 1,
        tail: 1,
        grid: Math.min(e / 0.3, 1),
        envelope: {
          kind: "enter",
          reach: (width / 2 + 12) * passPosition(e / ENTER),
          head: 2.8 * (1 - smoothstep(0.08, ENTER, e)),
          unfold: smoothstep(0, 0.1, e),
        },
      };
    }
    if (this.stage === "processing") {
      if (this.tuning.processing !== "sweep") {
        const enter = smoothstep(0, 0.35, e);
        return {
          helix: 1 + (WORK_HELIX - 1) * enter,
          decay: 1,
          tail: 1,
          grid: 1,
          envelope: {
            kind: "work",
            working: this.working(e),
            head: 2.5 * smoothstep(0.05, 0.3, e) * this.tuning.shimmer,
            swell: 0.9 * enter,
            halfWidth: width / 2,
          },
        };
      }
      const iron = 1 - smoothstep(0, 0.28, e);
      const head = this.processHead(e);
      return {
        helix: iron,
        decay: 1,
        tail: 1,
        grid: 1,
        envelope: {
          kind: "process",
          iron,
          front: this.processFront(e, width),
          head,
        },
      };
    }
    const target = width / 2 + 8;
    const front = hermite(0, this.speedAtDone, target, e / WIPE);
    const sweep = this.tuning.processing === "sweep";
    return {
      helix: sweep ? 0 : WORK_HELIX,
      decay: 1 - 0.6 * smoothstep(0, 0.12, e),
      tail: 1 - smoothstep(0, 0.15, e),
      grid: 1 - smoothstep(0.2, 0.4, e),
      envelope: {
        kind: "clear",
        front,
        head:
          2.8 *
          smoothstep(0, 0.04, e) *
          (1 - smoothstep(0.22, 0.32, e)),
        beam:
          sweep && this.doneFrom > 0
            ? this.processHead(this.doneFrom + e) *
              (1 - smoothstep(0, BEAM_FADE, e))
            : 0,
        beamAt: this.processFront(this.doneFrom + e, width),
        field: sweep ? 0 : 1,
        working: this.working(this.doneFrom + e),
        glow: sweep
          ? 0
          : 2.5 * this.tuning.shimmer * (1 - smoothstep(0, 0.18, e)),
        swell: 0.9,
        halfWidth: width / 2,
      },
    };
  }

  private beam(hb: number) {
    const columns = this.columns;
    const rows = this.rows;
    const sub = SAMPLES_PER_COLUMN;
    const samples = (columns - 1) * sub + 1;
    const pitch = this.tuning.spacing;
    const width = Math.max(this.width.x, this.tuning.height);
    const scan = this.scan(width);
    this.grid = scan.grid;
    const mid = (rows - 1) / 2;
    const half = mid - 0.55;
    const breath = this.reduceMotion
      ? 0.5
      : 0.5 + 0.5 * Math.sin((this.time * TAU) / BREATH_PERIOD);
    const rest = (0.55 + 0.35 * breath) * (0.4 + 0.6 * this.live) * scan.helix;
    const halfWidth = width / 2;
    for (let k = 0; k < 2; k++) {
      const trace = this.traces[k];
      const sign = k === 0 ? 1 : -1;
      const ys = this.ys[k];
      const brightness = this.brightness[k];
      for (let s = 0; s < samples; s++) {
        const x =
          (s / sub - (columns - 1) / 2) * pitch + this.shift;
        if (Math.abs(x) > halfWidth) {
          ys[s] = mid;
          brightness[s] = 0;
          continue;
        }
        const [amplitude, bright, swell] = scanAt(scan, x);
        const own = Math.abs(x);
        const xn = (x + halfWidth) / width;
        const ends = Math.min(
          smoothstep(-halfWidth + 3, -halfWidth + 17, x),
          smoothstep(-halfWidth + 3, -halfWidth + 17, -x),
        );
        const reach = 1 - 0.8 * smoothstep(14, halfWidth, own);
        const delay = own / this.tuning.historySpeed;
        const a = trace.past(delay, 0);
        let spread = 0;
        for (let c = 0; c < 4; c++) {
          spread +=
            trace.past(delay, 1 + c) *
            Math.sin(TAU * SPATIAL[c] * xn - trace.phases[c]);
        }
        const helix =
          (rest + swell + half * 0.55 * a * reach) *
          Math.sin(TAU * this.tuning.helixCycles * xn - this.carrier);
        const y =
          half *
          Math.tanh((helix + half * 0.7 * spread * reach) / half) *
          ends *
          amplitude;
        ys[s] = mid - sign * y;
        const spatial =
          (0.3 + 0.7 * Math.min(a * 1.8, 1.0)) * (0.45 + 0.55 * ends);
        brightness[s] = spatial * amplitude + 0.36 * Math.max(bright - amplitude, 0);
      }
      for (let s = 0; s < samples; s++) {
        const slope =
          ((ys[Math.min(s + 1, samples - 1)] - ys[Math.max(s - 1, 0)]) * sub) /
          2;
        brightness[s] *=
          1 - 0.55 + 0.55 / Math.sqrt(1 + 0.22 * slope * slope);
      }
    }

    const headKeep = Math.exp(-hb / (PHOSPHOR_HEAD * scan.decay));
    const tailKeep = Math.exp(-hb / (this.tuning.phosphor * scan.decay));
    const dx = 1 / sub;
    const lit = [0, 0];
    for (let i = 0; i < columns; i++) {
      const s0 = Math.max(i - 3, 0) * sub;
      const s1 = Math.min((i + 3) * sub, samples - 1);
      for (let j = 0; j < rows; j++) {
        const n = j * columns + i;
        let now = 0;
        let total = 0;
        for (let k = 0; k < 2; k++) {
          const ys = this.ys[k];
          let best = Number.MAX_VALUE;
          let nearest = i * sub;
          for (let s = s0; s < s1; s++) {
            const ay = ys[s];
            const dy = ys[s + 1] - ay;
            const px = i - s * dx;
            const py = j - ay;
            const t = clamp(
              (px * dx + py * dy) / (dx * dx + dy * dy),
              0,
              1,
            );
            const ex = px - t * dx;
            const ey = py - t * dy;
            const d2 = ex * ex + ey * ey;
            if (d2 < best) {
              best = d2;
              nearest = s;
            }
          }
          const brightness = this.brightness[k][nearest];
          const onBeam = Math.exp(-best / 0.25);
          const instant =
            Math.min(
              onBeam + 0.5 * Math.exp(-Math.sqrt(best) / 0.8),
              1.2,
            ) * brightness;
          const core = onBeam * brightness;
          const headArr = this.head[k];
          headArr[n] = Math.max(headArr[n] * headKeep, core);
          const tailArr = this.tail[k];
          tailArr[n] = Math.max(tailArr[n] * tailKeep, core);
          const light = Math.max(
            instant,
            headArr[n],
            0.55 * scan.tail * tailArr[n],
          );
          lit[k] = light;
          now += instant;
          total += light;
        }
        const power =
          1 - (1 - Math.min(lit[0], 1)) * (1 - Math.min(lit[1], 1));
        this.dots[n * 2] = clamp(power, 0, 1);
        this.dots[n * 2 + 1] = Math.min(now / Math.max(total, 1e-4), 1);
      }
    }
  }
}

export { MORPH };
