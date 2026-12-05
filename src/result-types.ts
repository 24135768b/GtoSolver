export type Results = {
  currentPlayer: "oop" | "ip" | "chance" | "terminal";
  numActions: number;
  isEmpty: number;
  eqrBase: number[];
  weights: number[][];
  normalizer: number[][];
  equity: number[][];
  ev: number[][];
  eqr: number[][];
  strategy: number[];
  actionEv: number[];
};

export type ChanceReports = {
  currentPlayer: "oop" | "ip" | "terminal";
  numActions: number;
  status: number[];
  combos: number[][];
  equity: number[][];
  ev: number[][];
  eqr: number[][];
  strategy: number[];
};

export type SpotRoot = {
  type: "root";
  index: 0;
  player: "flop" | "turn" | "river";
  selectedIndex: -1;
  board: number[];
  pot: number;
  stack: number;
};

export type SpotChance = {
  type: "chance";
  index: number;
  player: "turn" | "river";
  selectedIndex: number;
  prevPlayer: "oop" | "ip";
  cards: {
    card: number;
    isSelected: boolean;
    isDead: boolean;
  }[];
  pot: number;
  stack: number;
};

export type SpotPlayer = {
  type: "player";
  index: number;
  player: "oop" | "ip";
  selectedIndex: number;
  actions: {
    index: number;
    name: string;
    amount: string;
    isSelected: boolean;
    color: string;
  }[];
};

export type SpotTerminal = {
  type: "terminal";
  index: number;
  player: "end";
  selectedIndex: -1;
  prevPlayer: "oop" | "ip";
  equityOop: number;
  pot: number;
};

export type Spot = SpotRoot | SpotChance | SpotPlayer | SpotTerminal;

export const displayModeList = [
  "basics",
  "graphs",
  // "scatter",
  "compare",
  "chance",
] as const;

export type DisplayMode = (typeof displayModeList)[number];

export const playerBasicsList = ["auto", "oop", "ip"] as const;
export const playerChanceList = ["auto", "oop", "ip"] as const;
export const barHeightList = ["normalized", "absolute", "full"] as const;
export const suitList = ["grouped", "individual"] as const;
export const strategyList = ["show", "none"] as const;
export const contentBasicsList = ["default", "eq", "ev", "eqr"] as const;
export const contentGraphsList = ["eq", "ev", "eqr"] as const;
export const chartChanceList = [
  "strategy-combos",
  "strategy",
  "eq",
  "ev",
  "eqr",
] as const;

export type DisplayOptions = {
  playerBasics: (typeof playerBasicsList)[number];
  playerChance: (typeof playerChanceList)[number];
  barHeight: (typeof barHeightList)[number];
  suit: (typeof suitList)[number];
  strategy: (typeof strategyList)[number];
  contentBasics: (typeof contentBasicsList)[number];
  contentGraphs: (typeof contentGraphsList)[number];
  chartChance: (typeof chartChanceList)[number];
};

export type HoverContent = {
  name: string;
  indices: number[];
};

export type TableMode = "basics" | "graphs" | "chance";

/* Turn / river aggregate reports */

export type AggregateNode = {
  /** Action labels as "Name:amount", e.g. "Check:0", "Bet:50". */
  actions: string[];
  freqs: number[];
  combos: number;
};

export type AggregateResult = {
  error: string | null;
  iterations: number;
  exploitability: number;
  equity: number[];
  ev: number[];
  combos: number[];
  /** OOP first action, IP vs check, IP vs bet, OOP vs check-bet. */
  nodes: AggregateNode[];
};

/* Node locking (flop only) */

/** A hand class (13x13 grid cell) locked to a mix. `cell` is 0..168, equal to
 * `row * 13 + col` from `cardPairCellIndex`. `mix[a]` is the frequency of
 * action `a` in engine order, in [0, 1], summing to 1. */
export type NodeLockClassMix = { cell: number; mix: number[] };

/** One combo frozen at a mix. `pair` is packed `card1 | (card2 << 8)` with
 * card1 < card2, as returned by `gamePrivateCards`. */
export type NodeLockComboMix = { pair: number; mix: number[] };

/** What `game_apply_node_locks` needs for one locked flop node. */
export type NodeLockInput = {
  /** Action indices from the flop root (no chance cards). */
  history: number[];
  /** Acting player at the node: 0 = OOP, 1 = IP. */
  player: number;
  /** Engine action labels at the node, e.g. "Check:0", "Bet:50", "Allin:200"
   * (the strings from `gameActionsAfter`, i.e. `${name}:${amount}`). */
  actions: string[];
  /** Explicitly locked hand classes. These win over `frozen`. */
  classes: NodeLockClassMix[];
  /** Combos frozen at their shown mix ("all hands" mode); empty otherwise. */
  frozen: NodeLockComboMix[];
};

/** Root EV (chips) and equity (0..1) of a solved game, for [OOP, IP]. */
export type RootSummary = {
  ev: number[];
  equity: number[];
};
