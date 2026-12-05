<template>
  <div
    v-if="!store.isSolverFinished"
    class="flex w-full max-w-screen-xl mx-auto px-4 py-6 items-center"
  >
    <span
      v-if="store.isSolverRunning || store.isFinalizing"
      class="spinner inline-block mr-3"
    ></span>
    {{
      !store.hasSolverRun
        ? "Solver has not run."
        : store.isSolverRunning
        ? "Solver running..."
        : store.isFinalizing
        ? "Finalizing..."
        : store.isSolverError
        ? "Solver error."
        : "Solver paused."
    }}
  </div>

  <div v-else class="flex flex-col h-full">
    <ResultNav
      :is-handler-updated="isHandlerUpdated"
      :is-busy="isBusy || isResolving"
      :cards="cards"
      :dealt-card="dealtCard"
      @update:is-handler-updated="(value) => (isHandlerUpdated = value)"
      @update:is-busy="(value) => (isBusy = value)"
      @trigger-update="onUpdateSpot"
    />

    <ResultMiddle
      :display-mode="displayMode"
      :chance-mode="chanceMode"
      :auto-player-basics="autoPlayerBasics"
      :auto-player-chance="autoPlayerChance"
      :copy-success="copySuccess"
      :is-lock-panel-open="isLockPanelOpen"
      @update:display-mode="updateDisplayMode"
      @update:display-options="updateDisplayOptions"
      @copy-to-clipboard="copyRangeTextToClipboard"
      @reset-copy-success="resetCopySuccess"
      @update:is-lock-panel-open="(value) => (isLockPanelOpen = value)"
    />

    <div
      v-if="store.navView === 'results' && selectedSpot && results"
      class="flex flex-grow min-h-0"
    >
      <template v-if="displayMode === 'basics'">
        <ResultBasics
          style="flex: 4"
          :cards="cards"
          :selected-spot="selectedSpot"
          :selected-chance="selectedChance"
          :current-board="currentBoard"
          :total-bet-amount="totalBetAmount"
          :results="results"
          :display-options="displayOptions"
          :display-player="displayPlayerBasics"
          :is-compare-mode="false"
          :lock-edit-mode="isLockPanelOpen && lockable"
          :selected-cells="selectedCells"
          :lock-cells="lockCells"
          @update-hover-content="onUpdateHoverContent"
          @update:selected-cells="(cells) => (selectedCells = cells)"
        />

        <NodeLockPanel
          v-if="isLockPanelOpen"
          style="flex: 3"
          :lockable="lockable"
          :is-flop-node="isFlopNode"
          :is-busy="isBusy || isResolving"
          :selected-spot="selectedSpot"
          :history="history"
          :path-label="pathLabel"
          :results="results"
          :cards="cards"
          :selected-cells="selectedCells"
          @update:selected-cells="(cells) => (selectedCells = cells)"
          @resolve="onResolve"
        />

        <ResultTable
          v-else
          style="flex: 3"
          table-mode="basics"
          :cards="cards"
          :selected-spot="selectedSpot"
          :results="results"
          :display-player="displayPlayerBasics"
          :hover-content="basicsHoverContent"
        />
      </template>

      <template v-else-if="displayMode === 'graphs'">
        <ResultGraphs
          :cards="cards"
          :selected-spot="selectedSpot"
          :selected-chance="selectedChance"
          :results="results"
          :chance-reports="chanceReports"
          :display-options="displayOptions"
          :display-player="displayPlayerBasics"
        />
      </template>

      <template v-else-if="displayMode === 'compare'">
        <ResultBasics
          style="flex: 5"
          :cards="cards"
          :selected-spot="selectedSpot"
          :selected-chance="selectedChance"
          :current-board="currentBoard"
          :total-bet-amount="totalBetAmount"
          :results="results"
          :display-options="displayOptions"
          display-player="oop"
          :is-compare-mode="true"
        />

        <ResultCompare
          style="flex: 2"
          :selected-spot="selectedSpot"
          :selected-chance="selectedChance"
          :results="results"
        />

        <ResultBasics
          style="flex: 5"
          :cards="cards"
          :selected-spot="selectedSpot"
          :selected-chance="selectedChance"
          :current-board="currentBoard"
          :total-bet-amount="totalBetAmount"
          :results="results"
          :display-options="displayOptions"
          display-player="ip"
          :is-compare-mode="true"
        />
      </template>

      <template v-else-if="displayMode === 'chance' && selectedChance">
        <ResultChance
          :selected-spot="selectedSpot"
          :selected-chance="selectedChance"
          :chance-reports="chanceReports"
          :display-options="displayOptions"
          :display-player="displayPlayerChance"
          @deal-card="onDealCard"
        />
      </template>
    </div>
  </div>
</template>

<script setup lang="ts">
import { computed, ref } from "vue";
import { useStore, useSavedConfigStore } from "../store";
import { useNodeLockStore, pairCell } from "../node-lock";
import * as invokes from "../invokes";
import { ranks, suitLetters } from "../utils";

import {
  Results,
  ChanceReports,
  Spot,
  SpotChance,
  SpotPlayer,
  DisplayMode,
  DisplayOptions,
  HoverContent,
} from "../result-types";

import ResultNav from "./ResultNav.vue";
import ResultMiddle from "./ResultMiddle.vue";
import ResultBasics from "./ResultBasics.vue";
import ResultTable from "./ResultTable.vue";
import ResultCompare from "./ResultCompare.vue";
import ResultGraphs from "./ResultGraphs.vue";
import ResultChance from "./ResultChance.vue";
import NodeLockPanel from "./NodeLockPanel.vue";

const store = useStore();
const savedConfig = useSavedConfigStore();
const nodeLock = useNodeLockStore();

/* Navigation */

const isHandlerUpdated = ref(false);
// a navigation step is running in ResultNav
const isBusy = ref(false);

const cards = ref<number[][]>([[], []]);
const dealtCard = ref(-1);

const selectedSpot = ref<Spot | null>(null);
const selectedChance = ref<SpotChance | null>(null);
const currentBoard = ref<number[]>([]);
const results = ref<Results | null>(null);
const chanceReports = ref<ChanceReports | null>(null);
const totalBetAmount = ref([0, 0]);
// selected actions (and dealt cards) before the selected spot
const history = ref<number[]>([]);
const pathLabel = ref("");
// hand classes (0..168) selected in the node lock editor
const selectedCells = ref<number[]>([]);

const isSolverFinished = ref(false);
store.$subscribe(async (_, store) => {
  if (isSolverFinished.value !== store.isSolverFinished) {
    if ((isSolverFinished.value = store.isSolverFinished)) {
      await init();
    } else {
      clear();
    }
  }
});

const init = async () => {
  const newCards = await invokes.gamePrivateCards();
  // a new solve (e.g. a locked re-solve) may have started meanwhile
  if (!isSolverFinished.value) return;
  cards.value = newCards;
  isHandlerUpdated.value = true;
};

const clear = () => {
  cards.value = [[], []];
  selectedSpot.value = null;
  selectedChance.value = null;
  results.value = null;
  chanceReports.value = null;
  history.value = [];
  pathLabel.value = "";
  selectedCells.value = [];
  isBusy.value = false;
  isHandlerUpdated.value = false;
  // a "Go" deferred while busy belongs to the closed results; a locked
  // re-solve sets its return path only once it has finished
  nodeLock.pendingNavPath = null;
};

const onUpdateSpot = (
  newSelectedSpot: Spot | null,
  newSelectedChance: SpotChance | null,
  newCurrentBoard: number[],
  newResults: Results,
  newChanceReports: ChanceReports | null,
  newTotalBetAmount: number[],
  newHistory: number[],
  newPathLabel: string
) => {
  dealtCard.value = -1;
  selectedSpot.value = newSelectedSpot;
  selectedChance.value = newSelectedChance;
  currentBoard.value = newCurrentBoard;
  results.value = newResults;
  chanceReports.value = newChanceReports;
  totalBetAmount.value = newTotalBetAmount;
  history.value = newHistory;
  pathLabel.value = newPathLabel;
  selectedCells.value = [];
  isBusy.value = false;

  chanceMode.value = newSelectedChance?.player ?? "";
};

/* Middle Bar */

const displayMode = ref<DisplayMode>("basics");
const chanceMode = ref("");

const displayOptions = ref<DisplayOptions>({
  playerBasics: "auto",
  playerChance: "auto",
  barHeight: "normalized",
  suit: "grouped",
  strategy: "show",
  contentBasics: "default",
  contentGraphs: "eq",
  chartChance: "strategy-combos",
});

const copySuccess = ref(0);

const updateDisplayMode = (mode: DisplayMode) => {
  displayMode.value = mode;
};

const updateDisplayOptions = (options: DisplayOptions) => {
  displayOptions.value = options;
};

// Format a per-combo weight (0..1) with at most four decimals, trimming
// trailing zeros so "0.8530" becomes "0.853" and "0.5000" becomes "0.5".
const formatWeight = (weight: number) => {
  return weight.toFixed(4).replace(/\.?0+$/, "");
};

// A card pair is packed as `card1 | (card2 << 8)`; each card is `rank << 2 | suit`.
const comboText = (pair: number) => {
  const cardStr = (card: number) => ranks[card >>> 2] + suitLetters[card & 3];
  return cardStr(pair >>> 8) + cardStr(pair & 0xff);
};

// Build a weighted range string for the currently displayed player at the
// selected spot, using each combo's reach weight at this node. The format
// (e.g. "AhKs,QdQc:0.5") is accepted by the range editor's text box.
const buildRangeText = (): string | null => {
  const res = results.value;
  if (!res || res.isEmpty) return null;

  const playerIndex = displayPlayerBasics.value === "oop" ? 0 : 1;
  const combos = cards.value[playerIndex];
  const weights = res.weights[playerIndex];
  if (!combos || !weights) return null;

  const entries: string[] = [];
  for (let i = 0; i < combos.length; ++i) {
    const weight = weights[i];
    if (!(weight > 0)) continue;
    const combo = comboText(combos[i]);
    entries.push(weight >= 0.9995 ? combo : `${combo}:${formatWeight(weight)}`);
  }

  return entries.length > 0 ? entries.join(",") : null;
};

const copyRangeTextToClipboard = async () => {
  const text = buildRangeText();
  if (text === null) {
    copySuccess.value = -1;
    return;
  }
  navigator.clipboard
    .writeText(text)
    .then(() => (copySuccess.value = 1))
    .catch(() => (copySuccess.value = -1));
};

const resetCopySuccess = () => {
  copySuccess.value = 0;
};

/* Computed */

const autoPlayerBasics = computed(() => {
  const spot = selectedSpot.value;
  const chance = selectedChance.value;
  if (!spot) return "oop";

  if (chance) {
    return chance.prevPlayer;
  } else if (spot.type === "terminal") {
    return spot.prevPlayer;
  } else {
    return (spot as SpotPlayer).player;
  }
});

const autoPlayerChance = computed(() => {
  const spot = selectedSpot.value;
  if (!spot) return "oop";
  if (spot.type === "terminal") {
    return spot.prevPlayer;
  } else {
    return (spot as SpotPlayer).player;
  }
});

const displayPlayerBasics = computed(() => {
  // the lock editor always shows the acting player
  const spot = selectedSpot.value;
  if (isLockPanelOpen.value && lockable.value && spot?.type === "player") {
    return spot.player;
  }

  const optionPlayer = displayOptions.value.playerBasics;
  if (optionPlayer === "auto") {
    return autoPlayerBasics.value;
  } else {
    return optionPlayer;
  }
});

const displayPlayerChance = computed(() => {
  const optionPlayer = displayOptions.value.playerChance;
  if (optionPlayer === "auto") {
    return autoPlayerChance.value;
  } else {
    return optionPlayer;
  }
});

/* Results */

const basicsHoverContent = ref<HoverContent | null>(null);

const onUpdateHoverContent = (content: HoverContent | null) => {
  basicsHoverContent.value = content;
};

const onDealCard = (card: number) => {
  dealtCard.value = card;
};

/* Node locks */

const isLockPanelOpen = ref(false);

// a decision spot on the flop of a flop game (no chance card on the way)
const isFlopNode = computed(() => {
  return (
    selectedSpot.value?.type === "player" &&
    selectedChance.value === null &&
    currentBoard.value.length === 3 &&
    savedConfig.board.length === 3
  );
});

// this node can be locked: flop decision with results of its acting player
const lockable = computed(() => {
  const spot = selectedSpot.value;
  const res = results.value;
  if (!isFlopNode.value || spot?.type !== "player" || !res) return false;
  const playerIndex = spot.player === "oop" ? 0 : 1;
  return (
    displayMode.value === "basics" &&
    res.currentPlayer === spot.player &&
    !(res.isEmpty & (1 << playerIndex))
  );
});

// outlines of this node's locked cells, shown on the acting player's grid
const lockCells = computed(() => {
  const ret: Record<number, "explicit" | "frozen"> = {};
  const spot = selectedSpot.value;
  if (!lockable.value || spot?.type !== "player") return ret;
  if (displayPlayerBasics.value !== spot.player) return ret;

  // only a lock that fits this node (same player and actions)
  const lock = nodeLock.findLock(history.value.join(","));
  if (
    !lock ||
    lock.player !== (spot.player === "oop" ? 0 : 1) ||
    lock.actions.length !== spot.actions.length ||
    spot.actions.some((a, i) => lock.actions[i] !== `${a.name}:${a.amount}`)
  ) {
    return ret;
  }

  for (const { pair } of lock.frozen) ret[pairCell(pair)] = "frozen";
  for (const { cell } of lock.classes) ret[cell] = "explicit";
  return ret;
});

// A re-solve request is being checked. Navigation waits for it: once it is
// accepted, the game is rebuilt and must not be queried any more.
const isResolving = ref(false);

const onResolve = async (returnPath: number[]) => {
  if (isBusy.value || isResolving.value) return;
  isResolving.value = true;
  try {
    await nodeLock.requestResolve(returnPath);
  } finally {
    isResolving.value = false;
  }
};
</script>
