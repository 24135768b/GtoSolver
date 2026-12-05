// Flop node locking: the lock list, the spot the locks belong to, and the root
// EV/equity of the baseline (last unlocked solve) and of the locked solve.
//
// Persisted in localStorage under its own key so the locks survive a restart.
// Expanding hand classes to combos and validating the nodes against the tree
// happens in the backend (`game_apply_node_locks`).

import { defineStore } from "pinia";
import {
  Results,
  NodeLockInput,
  NodeLockComboMix,
  RootSummary,
} from "./result-types";
import { cardPairCellIndex, convertBetString } from "./utils";
import { useStore } from "./store";
import * as invokes from "./invokes";

const STORAGE_KEY = "node-locks-v1";

export type NodeLockMode = "selected" | "all";

/** One locked flop node. The `NodeLockInput` fields are what the backend
 * needs; the rest is for the UI. */
export type NodeLock = NodeLockInput & {
  /** `history.join(",")`; "" is the flop root. Unique within the list. */
  key: string;
  /** Readable line, e.g. "OOP Check, IP Bet 50" ("Flop root" at the root). */
  pathLabel: string;
  /** "selected": only `classes` are locked; every other hand stays free.
   * "all": every other combo that reaches the node is frozen at `frozen`. */
  mode: NodeLockMode;
  /** Which solve the frozen mixes were taken from. */
  source: "gto" | "locked";
};

/** The tree inputs of a solve: the tmpConfig / savedConfig shape. */
export type SpotConfig = {
  board: number[];
  startingPot: number;
  effectiveStack: number;
  rakePercent: number;
  rakeCap: number;
  donkOption: boolean;
  oopFlopBet: string;
  oopFlopRaise: string;
  oopTurnBet: string;
  oopTurnRaise: string;
  oopTurnDonk: string;
  oopRiverBet: string;
  oopRiverRaise: string;
  oopRiverDonk: string;
  ipFlopBet: string;
  ipFlopRaise: string;
  ipTurnBet: string;
  ipTurnRaise: string;
  ipRiverBet: string;
  ipRiverRaise: string;
  addAllInThreshold: number;
  forceAllInThreshold: number;
  mergingThreshold: number;
  expectedBoardLength: number;
  addedLines: string;
  removedLines: string;
};

const SPOT_NUMBER_KEYS = [
  "startingPot",
  "effectiveStack",
  "rakePercent",
  "rakeCap",
  "addAllInThreshold",
  "forceAllInThreshold",
  "mergingThreshold",
  "expectedBoardLength",
] as const;

const SPOT_STRING_KEYS = [
  "oopFlopBet",
  "oopFlopRaise",
  "oopTurnBet",
  "oopTurnRaise",
  "oopTurnDonk",
  "oopRiverBet",
  "oopRiverRaise",
  "oopRiverDonk",
  "ipFlopBet",
  "ipFlopRaise",
  "ipTurnBet",
  "ipTurnRaise",
  "ipRiverBet",
  "ipRiverRaise",
  "addedLines",
  "removedLines",
] as const;

/** Everything needed to rebuild a solved game: tree inputs, both ranges as
 * read by `game_init`, and whether the bunching effect was applied. */
export type SpotSnapshot = {
  config: SpotConfig;
  /** `rangeToString(0)`, `rangeToString(1)`: canonical, exact. */
  ranges: [string, string];
  bunching: boolean;
  /** `store.bunchingId` of the data applied (null without bunching). */
  bunchingId: number | null;
};

/** Plain copy of the SpotConfig fields of any config-shaped object (e.g. the
 * tmpConfig or savedConfig store). */
export const copySpotConfig = (src: SpotConfig): SpotConfig => {
  const ret = { board: [...src.board], donkOption: Boolean(src.donkOption) };
  for (const key of SPOT_NUMBER_KEYS) {
    (ret as Record<string, unknown>)[key] = Number(src[key]);
  }
  for (const key of SPOT_STRING_KEYS) {
    (ret as Record<string, unknown>)[key] = String(src[key]);
  }
  return ret as SpotConfig;
};

/** Arguments of `invokes.gameInit`, converted exactly as RunSolver does. */
export const gameInitArgs = (
  c: SpotConfig
): Parameters<typeof invokes.gameInit> => [
  [...c.board],
  c.startingPot,
  c.effectiveStack,
  c.rakePercent / 100,
  c.rakeCap,
  c.donkOption,
  convertBetString(c.oopFlopBet),
  convertBetString(c.oopFlopRaise),
  convertBetString(c.oopTurnBet),
  convertBetString(c.oopTurnRaise),
  c.donkOption ? convertBetString(c.oopTurnDonk) : "",
  convertBetString(c.oopRiverBet),
  convertBetString(c.oopRiverRaise),
  c.donkOption ? convertBetString(c.oopRiverDonk) : "",
  convertBetString(c.ipFlopBet),
  convertBetString(c.ipFlopRaise),
  convertBetString(c.ipTurnBet),
  convertBetString(c.ipTurnRaise),
  convertBetString(c.ipRiverBet),
  convertBetString(c.ipRiverRaise),
  c.addAllInThreshold / 100,
  c.forceAllInThreshold / 100,
  c.mergingThreshold / 100,
  c.addedLines,
  c.removedLines,
];

/** Two snapshots have the same board, tree settings and ranges iff their keys
 * are equal. Bunching is left out: it does not change the tree, and the Run
 * decides whether it is applied. */
export const spotKey = (s: SpotSnapshot) =>
  JSON.stringify([gameInitArgs(s.config), s.ranges]);

/** Snapshot of the spot that `game_init` is about to build from `config`.
 * Call right before `invokes.gameInit`, since it reads the live ranges. */
export const captureSpot = async (
  config: SpotConfig
): Promise<SpotSnapshot> => {
  const store = useStore();
  const bunching = store.isBunchingEnabled && store.bunchingFlop.length > 0;
  return {
    config: copySpotConfig(config),
    ranges: [await invokes.rangeToString(0), await invokes.rangeToString(1)],
    bunching,
    bunchingId: bunching ? store.bunchingId : null,
  };
};

/* Helpers for the lock editor */

/** 13x13 grid cell (0..168, `row * 13 + col`) of a packed card pair. */
export const pairCell = (pair: number) => {
  const { row, col } = cardPairCellIndex(pair & 0xff, pair >>> 8);
  return row * 13 + col;
};

/** Scales a mix to sum to 1, treating negative / NaN entries as 0. Returns
 * null if nothing is positive (the engine would leave such hands unlocked). */
export const normalizeMix = (values: number[]): number[] | null => {
  const clean = values.map((v) => (Number.isFinite(v) && v > 0 ? v : 0));
  const sum = clean.reduce((a, b) => a + b, 0);
  return sum > 0 ? clean.map((v) => v / sum) : null;
};

/** Current mix of the acting player's combos in `cells`, weighted by
 * `normalizer` like the grid and the table (unweighted if every normalizer is
 * 0). Null if none of those combos reaches this node. */
export const classMixFromResults = (
  results: Results,
  cards: number[][],
  player: number,
  cells: Iterable<number>
): number[] | null => {
  const set = new Set(cells);
  const hands = cards[player];
  const numHands = hands.length;
  const numActions = results.numActions;
  const weighted = Array<number>(numActions).fill(0);
  const plain = Array<number>(numActions).fill(0);
  let weightSum = 0;
  let count = 0;
  for (let i = 0; i < numHands; ++i) {
    if (!(results.weights[player][i] > 0)) continue;
    if (!set.has(pairCell(hands[i]))) continue;
    const n = results.normalizer[player][i];
    for (let a = 0; a < numActions; ++a) {
      const s = results.strategy[a * numHands + i];
      weighted[a] += s * n;
      plain[a] += s;
    }
    weightSum += n;
    count += 1;
  }
  if (count === 0) return null;
  return weightSum > 0
    ? weighted.map((v) => v / weightSum)
    : plain.map((v) => v / count);
};

/** Per-combo mix of every combo of the acting player that reaches this node
 * (weight > 0), as shown in `results`. Used to freeze "all hands". */
export const frozenFromResults = (
  results: Results,
  cards: number[][],
  player: number
): NodeLockComboMix[] => {
  const hands = cards[player];
  const numHands = hands.length;
  const ret: NodeLockComboMix[] = [];
  for (let i = 0; i < numHands; ++i) {
    if (!(results.weights[player][i] > 0)) continue;
    const mix = Array.from(
      { length: results.numActions },
      (_, a) => results.strategy[a * numHands + i]
    );
    const normalized = normalizeMix(mix);
    if (normalized) ret.push({ pair: hands[i], mix: normalized });
  }
  return ret;
};

/* Store */

export const useNodeLockStore = defineStore("nodeLock", {
  state: () => ({
    /** Locked flop nodes, at most one entry per node (`key`). */
    locks: [] as NodeLock[],
    /** Spot of the last finished unlocked solve: the spot the locks and the
     * baseline belong to, and what a locked re-solve rebuilds. */
    solvedSpot: null as SpotSnapshot | null,
    /** Spot of the tree built by the last "Build New Tree". Not persisted. */
    builtSpot: null as SpotSnapshot | null,
    /** Root summary of the last unlocked solve. */
    baseline: null as RootSummary | null,
    /** Root summary of the locked solve currently loaded. Not persisted. */
    lockedSummary: null as RootSummary | null,
    /** Keys of the locks applied in the currently loaded solve. Not persisted. */
    appliedKeys: [] as string[],
    /** Keys of `appliedKeys` whose lock was edited, deleted or re-created
     * since that solve: the results do not show them. Not persisted. */
    modifiedKeys: [] as string[],
    /** The currently loaded solve was a locked re-solve. Not persisted. */
    isLockedSolve: false,
    /** Set by the results page; RunSolver starts the locked re-solve and
     * resets it to null. */
    resolveRequest: null as { returnPath: number[] } | null,
    /** Node to open once the results page has (re)initialized; ResultNav
     * resets it to null after navigating. */
    pendingNavPath: null as number[] | null,
    /** Last refusal / notice for the lock panel ("" = none). */
    message: "",
  }),

  getters: {
    lockKeys: (s) => s.locks.map((l) => l.key),

    /** The lock of `key` is in the loaded locked solve, unchanged since. */
    isKeyApplied: (s) => (key: string) =>
      s.isLockedSolve &&
      s.appliedKeys.includes(key) &&
      !s.modifiedKeys.includes(key),
  },

  actions: {
    findLock(key: string): NodeLock | null {
      return this.locks.find((l) => l.key === key) ?? null;
    },

    /** Adds the lock, or replaces the lock of the same node. */
    upsertLock(lock: NodeLock) {
      const index = this.locks.findIndex((l) => l.key === lock.key);
      if (index === -1) {
        this.locks.push(lock);
      } else {
        this.locks.splice(index, 1, lock);
      }
      this.markModified(lock.key);
      this.message = "";
    },

    removeLock(key: string) {
      this.locks = this.locks.filter((l) => l.key !== key);
      this.markModified(key);
    },

    clearLocks() {
      this.locks = [];
      this.modifiedKeys = [...this.appliedKeys];
    },

    /** The lock of `key` no longer matches the loaded locked solve. */
    markModified(key: string) {
      if (this.appliedKeys.includes(key) && !this.modifiedKeys.includes(key)) {
        this.modifiedKeys.push(key);
      }
    },

    /** Backend payload for every lock in the list. */
    inputs(): NodeLockInput[] {
      return this.locks.map((l) => ({
        history: [...l.history],
        player: l.player,
        actions: [...l.actions],
        classes: l.classes.map((c) => ({ cell: c.cell, mix: [...c.mix] })),
        frozen: l.frozen.map((f) => ({ pair: f.pair, mix: [...f.mix] })),
      }));
    },

    /** "Build New Tree" built `spot`. Clears the locks and the baseline when
     * it has a different board, tree settings or ranges from the spot they
     * belong to (bunching alone does not count). */
    onTreeBuilt(spot: SpotSnapshot) {
      this.builtSpot = spot;
      // an older notice (a refusal, or locks cleared by an earlier build) no
      // longer describes the state
      this.message = "";
      this.isLockedSolve = false;
      this.appliedKeys = [];
      this.modifiedKeys = [];
      this.lockedSummary = null;
      if (this.solvedSpot && spotKey(spot) !== spotKey(this.solvedSpot)) {
        const hadLocks = this.locks.length > 0;
        this.locks = [];
        this.baseline = null;
        this.solvedSpot = null;
        this.message = hadLocks
          ? "Node locks were cleared because the board, ranges or tree settings changed."
          : "";
      }
    },

    /** A normal (unlocked) solve of `builtSpot` finished. */
    onUnlockedSolveFinished(summary: RootSummary | null) {
      if (this.builtSpot) this.solvedSpot = this.builtSpot;
      this.baseline = summary;
      this.isLockedSolve = false;
      this.appliedKeys = [];
      this.modifiedKeys = [];
      this.lockedSummary = null;
    },

    /** A locked re-solve is about to rebuild the game. */
    onLockedSolveStarted() {
      this.isLockedSolve = false;
      this.appliedKeys = [];
      this.modifiedKeys = [];
      this.lockedSummary = null;
      this.message = "";
    },

    /** A locked re-solve finished with the locks in `appliedKeys`. */
    onLockedSolveFinished(summary: RootSummary | null, appliedKeys: string[]) {
      this.lockedSummary = summary;
      this.appliedKeys = [...appliedKeys];
      this.modifiedKeys = [];
      this.isLockedSolve = true;
    },

    /** Asks RunSolver to re-solve with every lock, then return to
     * `returnPath`. Returns a one-line reason (also put in `message`) when
     * the re-solve is not possible, or null when it was requested. */
    async requestResolve(returnPath: number[]): Promise<string | null> {
      const store = useStore();
      const refuse = (reason: string) => {
        this.message = reason;
        return reason;
      };

      if (this.locks.length === 0) {
        return refuse("Add a node lock first.");
      }
      if (
        store.isSolverRunning ||
        store.isSolverPaused ||
        store.isFinalizing ||
        store.isBunchingRunning ||
        store.isReportRunning ||
        this.resolveRequest !== null
      ) {
        return refuse("Wait for the running solve or report to finish.");
      }
      const spot = this.solvedSpot;
      if (!spot) {
        return refuse("Run a normal solve of this spot first.");
      }
      if (spot.config.board.length !== 3) {
        return refuse("Node locking works on flop spots only.");
      }

      let ranges: string[];
      try {
        ranges = [
          await invokes.rangeToString(0),
          await invokes.rangeToString(1),
        ];
      } catch {
        return refuse("Could not read the ranges.");
      }
      if (ranges[0] !== spot.ranges[0] || ranges[1] !== spot.ranges[1]) {
        return refuse(
          "Ranges changed since the last solve. Change them back to re-solve with locks; a new normal solve clears the locks."
        );
      }

      if (spot.bunching) {
        const flop = spot.config.board.slice(0, 3);
        const bunchingFlop = store.bunchingFlop;
        const matches =
          store.isBunchingEnabled &&
          bunchingFlop.length >= 3 &&
          flop.every((card, i) => card === bunchingFlop[i]);
        if (!matches) {
          return refuse(
            "The last solve used bunching, but it is now off or has no data. Turn it back on, or run a normal solve first."
          );
        }
        // the same flop, but recomputed since (e.g. other fold ranges)
        if (spot.bunchingId === null || spot.bunchingId !== store.bunchingId) {
          return refuse(
            "Bunching data changed since the last solve. Run a normal solve first."
          );
        }
      }

      this.message = "";
      this.resolveRequest = { returnPath: [...returnPath] };
      store.navView = "solver";
      store.sideView = "run-solver";
      return null;
    },
  },
});

/* Persistence */

type Persisted = {
  version: 1;
  locks: NodeLock[];
  solvedSpot: SpotSnapshot | null;
  baseline: RootSummary | null;
};

const isNumberArray = (x: unknown): x is number[] =>
  Array.isArray(x) && x.every((v) => typeof v === "number" && isFinite(v));

const isStringArray = (x: unknown): x is string[] =>
  Array.isArray(x) && x.every((v) => typeof v === "string");

const isIndex = (x: unknown, max: number) =>
  typeof x === "number" && Number.isInteger(x) && x >= 0 && x <= max;

const isMixList = (x: unknown, keyName: "cell" | "pair", numActions: number) =>
  Array.isArray(x) &&
  x.every((e) => {
    if (typeof e !== "object" || e === null) return false;
    const r = e as Record<string, unknown>;
    return (
      isIndex(r[keyName], keyName === "cell" ? 168 : 0xffff) &&
      isNumberArray(r.mix) &&
      r.mix.length === numActions
    );
  });

const isLock = (x: unknown): x is NodeLock => {
  if (typeof x !== "object" || x === null) return false;
  const l = x as Record<string, unknown>;
  return (
    typeof l.key === "string" &&
    isNumberArray(l.history) &&
    l.history.every((v) => isIndex(v, 1000)) &&
    l.key === l.history.join(",") &&
    (l.player === 0 || l.player === 1) &&
    isStringArray(l.actions) &&
    l.actions.length > 0 &&
    isMixList(l.classes, "cell", l.actions.length) &&
    isMixList(l.frozen, "pair", l.actions.length) &&
    typeof l.pathLabel === "string" &&
    (l.mode === "selected" || l.mode === "all") &&
    (l.source === "gto" || l.source === "locked")
  );
};

// `bunchingId` is not checked here; loadNodeLockState normalizes it
const isSpot = (x: unknown): x is SpotSnapshot => {
  if (typeof x !== "object" || x === null) return false;
  const s = x as Record<string, unknown>;
  if (!isStringArray(s.ranges) || s.ranges.length !== 2) return false;
  if (typeof s.bunching !== "boolean") return false;
  if (typeof s.config !== "object" || s.config === null) return false;
  const c = s.config as Record<string, unknown>;
  return (
    isNumberArray(c.board) &&
    typeof c.donkOption === "boolean" &&
    SPOT_NUMBER_KEYS.every((k) => typeof c[k] === "number") &&
    SPOT_STRING_KEYS.every((k) => typeof c[k] === "string")
  );
};

const isSummary = (x: unknown): x is RootSummary => {
  if (typeof x !== "object" || x === null) return false;
  const s = x as Record<string, unknown>;
  return (
    isNumberArray(s.ev) &&
    s.ev.length === 2 &&
    isNumberArray(s.equity) &&
    s.equity.length === 2
  );
};

/** Restores the persisted locks. Call once at startup, before the session
 * restore and before `startNodeLockPersistence`. */
export const loadNodeLockState = () => {
  let data: Record<string, unknown> | null = null;
  try {
    const raw = localStorage.getItem(STORAGE_KEY);
    data = raw ? (JSON.parse(raw) as Record<string, unknown>) : null;
  } catch {
    data = null;
  }
  if (!data || data.version !== 1) return;

  const spot = isSpot(data.solvedSpot) ? data.solvedSpot : null;
  if (!spot) return; // locks are meaningless without their spot
  // bunching data does not survive a restart; a missing id never matches
  const id: unknown = spot.bunchingId;
  const solvedSpot: SpotSnapshot = {
    ...spot,
    bunchingId: typeof id === "number" && isFinite(id) ? id : null,
  };

  const seen = new Set<string>();
  const locks = (Array.isArray(data.locks) ? data.locks : []).filter(
    (l): l is NodeLock => {
      if (!isLock(l) || seen.has(l.key)) return false;
      seen.add(l.key);
      return true;
    }
  );

  useNodeLockStore().$patch({
    locks,
    solvedSpot,
    baseline: isSummary(data.baseline) ? data.baseline : null,
  });
};

/** Saves the locks on every change from now on. */
export const startNodeLockPersistence = () => {
  const lockStore = useNodeLockStore();
  const write = () => {
    const data: Persisted = {
      version: 1,
      locks: lockStore.locks,
      solvedSpot: lockStore.solvedSpot,
      baseline: lockStore.baseline,
    };
    try {
      localStorage.setItem(STORAGE_KEY, JSON.stringify(data));
    } catch {
      // storage full or unavailable: nothing useful to do
    }
  };
  lockStore.$subscribe(write, { detached: true });
};
