<template>
  <div class="flex flex-col w-full min-w-0 border-l border-gray-500">
    <div
      class="flex shrink-0 h-12 px-4 gap-3 items-center border-b border-gray-500"
    >
      <div class="text-lg font-semibold whitespace-nowrap">Node Locks</div>
      <button
        class="ml-auto button-base button-green whitespace-nowrap"
        :disabled="isResolveDisabled"
        @click="resolve"
      >
        Re-solve with locks ({{ nodeLock.locks.length }})
      </button>
    </div>

    <div class="flex-grow overflow-y-auto px-4 py-3 text-sm snug">
      <!-- Notice -->
      <div
        v-if="nodeLock.message"
        class="flex mb-3 px-2 py-1 gap-2 items-start rounded-md border border-orange-400 bg-orange-50 text-orange-700"
      >
        <span class="flex-grow">{{ nodeLock.message }}</span>
        <button
          class="shrink-0 w-5 h-5 opacity-70 hover:opacity-100"
          @click="nodeLock.message = ''"
        >
          <XMarkIcon class="w-full h-full" />
        </button>
      </div>

      <!-- This node -->
      <template v-if="spot">
        <div class="text-base font-semibold break-words">{{ pathLabel }}</div>
        <div class="mt-0.5 text-gray-600">
          {{ playerName }} to act · {{ sourceNote }}
        </div>
        <div v-if="lockHere && !editableLock" class="mt-1 text-orange-700">
          The saved lock does not fit this node. Lock again or remove it.
        </div>

        <div
          class="flex mt-3 w-fit rounded-lg border border-gray-500 overflow-hidden"
        >
          <button
            v-for="item in modeItems"
            :key="item.value"
            :class="
              'px-3 py-1 font-semibold transition-colors ' +
              (mode === item.value
                ? 'bg-blue-600 text-white'
                : 'bg-white hover:bg-blue-100')
            "
            @click="setMode(item.value)"
          >
            {{ item.label }}
          </button>
        </div>
        <div class="mt-1 text-gray-600">
          {{
            mode === "all"
              ? "Other hands keep their current mix."
              : "Other hands stay free."
          }}
        </div>

        <div class="flex mt-3 gap-2 items-center">
          <span class="flex-grow">{{ selectionText }}</span>
          <button
            class="button-base button-blue !px-2 !py-0.5"
            :disabled="selectableCells.length === 0"
            @click="selectAll"
          >
            Select all
          </button>
          <button
            class="button-base button-blue !px-2 !py-0.5"
            :disabled="!hasSelection"
            @click="clearSelection"
          >
            Clear
          </button>
        </div>

        <div
          class="grid grid-cols-[auto_auto_auto_auto] w-fit mt-2 gap-x-2 gap-y-1 items-center"
        >
          <template v-for="(action, i) in spot.actions" :key="action.index">
            <span
              class="w-3 h-3 rounded-sm"
              :style="{ backgroundColor: action.color }"
            ></span>
            <span class="font-semibold">
              {{ actionLabel(action.name, action.amount) }}
            </span>
            <span class="flex gap-1 items-center">
              <input
                v-model="percents[i]"
                type="number"
                class="w-20 px-2 py-0.5 rounded-lg text-sm text-right disabled:bg-gray-100"
                min="0"
                max="100"
                step="any"
                placeholder="-"
                :disabled="!hasSelection"
              />
              %
            </span>
            <button
              class="button-base button-blue !px-2 !py-0.5"
              :disabled="!hasSelection"
              @click="setFull(i)"
            >
              100%
            </button>
          </template>
        </div>
        <div
          v-if="hasSelection"
          :class="'mt-1 ' + (total > 0 ? 'text-gray-600' : 'text-red-600')"
        >
          Total {{ toFixed1(total) }}%{{
            total > 0 && Math.abs(total - 100) >= 0.05
              ? " (scaled to 100%)"
              : ""
          }}
        </div>

        <div class="flex flex-wrap mt-3 gap-2">
          <button
            class="button-base button-blue"
            :disabled="!hasSelection"
            @click="lockSelected"
          >
            Lock selected
          </button>
          <button
            class="button-base button-blue"
            :disabled="!canUnlock"
            @click="unlockSelected"
          >
            Unlock selected
          </button>
          <button
            class="button-base button-red"
            :disabled="!lockHere"
            @click="removeNodeLock"
          >
            Remove node lock
          </button>
        </div>
      </template>
      <div v-else class="text-gray-600">{{ hint }}</div>

      <!-- Lock list -->
      <div class="flex mt-4 pt-3 gap-2 items-center border-t border-gray-300">
        <span class="flex-grow text-base font-semibold">
          Locks ({{ nodeLock.locks.length }})
        </span>
        <button
          v-if="nodeLock.locks.length > 0"
          class="button-base button-red !px-2 !py-0.5"
          @click="clearAll"
        >
          {{ isConfirmingClear ? "Confirm clear" : "Clear all" }}
        </button>
      </div>
      <div v-if="nodeLock.locks.length === 0" class="mt-1 text-gray-600">
        No node locks yet.
      </div>
      <div
        v-for="lock in nodeLock.locks"
        :key="lock.key"
        :class="
          'flex mt-1.5 px-2 py-1 gap-2 items-center rounded-md border ' +
          (lock.key === currentKey
            ? 'border-blue-500 bg-blue-50'
            : 'border-gray-300 bg-white')
        "
      >
        <div class="flex-grow min-w-0">
          <div class="font-semibold break-words">{{ lock.pathLabel }}</div>
          <div class="text-gray-600">
            {{ lockDetails(lock) }} ·
            <span :class="isApplied(lock) ? 'text-amber-600' : ''">
              {{ isApplied(lock) ? "Applied" : "Pending" }}
            </span>
          </div>
        </div>
        <button
          class="button-base button-blue !px-2 !py-0.5"
          :disabled="lock.key === currentKey"
          @click="goTo(lock)"
        >
          Go
        </button>
        <button
          class="button-base button-red !px-2 !py-0.5"
          @click="nodeLock.removeLock(lock.key)"
        >
          Delete
        </button>
      </div>

      <!-- Before / after -->
      <template v-if="summaryRows.length > 0">
        <div class="mt-4 pt-3 text-base font-semibold border-t border-gray-300">
          Root EV and equity
        </div>
        <table class="mt-1 w-full text-right">
          <thead class="text-gray-600">
            <tr>
              <th class="font-normal text-left"></th>
              <th class="font-normal">
                {{ hasLockedSummary ? "GTO EV" : "EV" }}
              </th>
              <template v-if="hasLockedSummary">
                <th class="font-normal">Locked EV</th>
                <th class="font-normal">Diff</th>
              </template>
              <th class="font-normal">
                {{ hasLockedSummary ? "GTO EQ" : "Equity" }}
              </th>
              <th v-if="hasLockedSummary" class="font-normal">Locked EQ</th>
            </tr>
          </thead>
          <tbody>
            <tr v-for="row in summaryRows" :key="row.name">
              <td class="text-left font-semibold">{{ row.name }}</td>
              <td>{{ row.ev }}</td>
              <template v-if="hasLockedSummary">
                <td>{{ row.lockedEv }}</td>
                <td class="font-semibold">{{ row.diff }}</td>
              </template>
              <td>{{ row.equity }}</td>
              <td v-if="hasLockedSummary">{{ row.lockedEquity }}</td>
            </tr>
          </tbody>
        </table>
        <div class="mt-1 text-gray-600">
          {{
            hasLockedSummary
              ? "GTO: the last solve without locks."
              : "From the last solve without locks."
          }}
        </div>
      </template>
    </div>
  </div>
</template>

<script setup lang="ts">
import { computed, onUnmounted, ref, watch } from "vue";
import { useStore, useSavedConfigStore } from "../store";
import {
  NodeLock,
  NodeLockMode,
  useNodeLockStore,
  pairCell,
  normalizeMix,
  classMixFromResults,
  frozenFromResults,
} from "../node-lock";
import { toFixed1, toFixedAdaptive } from "../utils";
import { NodeLockComboMix, Results, Spot } from "../result-types";

import { XMarkIcon } from "@heroicons/vue/20/solid";

const props = defineProps<{
  /** The selected spot is a flop decision node whose acting player has
   * hands, shown in basics mode. */
  lockable: boolean;
  /** The selected spot is a flop decision node. */
  isFlopNode: boolean;
  /** A navigation step or a re-solve request is running. */
  isBusy: boolean;
  selectedSpot: Spot;
  /** Action indices from the flop root to the selected spot. */
  history: number[];
  pathLabel: string;
  results: Results;
  cards: number[][];
  /** Hand classes (0..168) selected on the grid. */
  selectedCells: number[];
}>();

const emit = defineEmits<{
  (event: "update:selected-cells", cells: number[]): void;
  /** ResultViewer calls `nodeLock.requestResolve(returnPath)`. */
  (event: "resolve", returnPath: number[]): void;
}>();

const store = useStore();
const savedConfig = useSavedConfigStore();
const nodeLock = useNodeLockStore();

const plural = (n: number, one: string, many: string) =>
  `${n} ${n === 1 ? one : many}`;

// "Bet 50", "All-in 200", "Check"
const actionLabel = (name: string, amount: string) => {
  const displayName = name === "Allin" ? "All-in" : name;
  return amount === "0" ? displayName : `${displayName} ${amount}`;
};

/* This node */

// the selected spot while it can be locked
const spot = computed(() => {
  const selected = props.selectedSpot;
  return props.lockable && selected.type === "player" ? selected : null;
});

const playerIndex = computed(() => (spot.value?.player === "ip" ? 1 : 0));
const playerName = computed(() => (playerIndex.value === 0 ? "OOP" : "IP"));
const lockKey = computed(() => props.history.join(","));

// lock list key of the selected spot, if it is a flop decision node
const currentKey = computed(() => (props.isFlopNode ? lockKey.value : null));

// engine labels of this node's actions, e.g. "Check:0", "Bet:50"
const actions = computed(
  () => spot.value?.actions.map((a) => `${a.name}:${a.amount}`) ?? []
);

// the lock stored for this node
const lockHere = computed(() =>
  spot.value ? nodeLock.findLock(lockKey.value) : null
);

// the same lock, if it still fits this node (same player and actions)
const editableLock = computed(() => {
  const lock = lockHere.value;
  const labels = actions.value;
  if (
    !lock ||
    lock.player !== playerIndex.value ||
    lock.actions.length !== labels.length ||
    lock.actions.some((label, i) => label !== labels[i])
  ) {
    return null;
  }
  return lock;
});

const sourceNote = computed(() => {
  if (!nodeLock.isLockedSolve) return "Mix from GTO solve";
  const locks = plural(nodeLock.appliedKeys.length, "lock", "locks");
  return `Mix from locked solve (${locks})`;
});

const hint = computed(() => {
  if (savedConfig.board.length !== 3) {
    return "Node locking works on flop spots only.";
  }
  if (props.isFlopNode) return "No hands reach this node.";
  return "Go to a flop decision node to lock it.";
});

const currentSource = (): NodeLock["source"] =>
  nodeLock.isLockedSolve ? "locked" : "gto";

// per-combo mix of every hand that reaches this node, as shown
const frozenNow = () =>
  frozenFromResults(props.results, props.cards, playerIndex.value);

// copy of `lock` with its own arrays
const copyLock = (lock: NodeLock): NodeLock => ({
  ...lock,
  history: [...lock.history],
  actions: [...lock.actions],
  classes: lock.classes.map((c) => ({ cell: c.cell, mix: [...c.mix] })),
  frozen: lock.frozen.map((f) => ({ pair: f.pair, mix: [...f.mix] })),
});

/* Mode */

const modeItems: { value: NodeLockMode; label: string }[] = [
  { value: "selected", label: "Selected hands only" },
  { value: "all", label: "All hands" },
];

// mode of the next new lock; an existing lock shows its own mode
const newLockMode = ref<NodeLockMode>("selected");
const mode = computed(() => editableLock.value?.mode ?? newLockMode.value);

const setMode = (value: NodeLockMode) => {
  newLockMode.value = value;
  const lock = editableLock.value;
  if (!lock || lock.mode === value) return;

  if (value === "all") {
    const next = copyLock(lock);
    next.mode = "all";
    next.frozen = frozenNow();
    next.source = currentSource();
    nodeLock.upsertLock(next);
  } else if (lock.classes.length === 0) {
    nodeLock.removeLock(lock.key);
  } else {
    const next = copyLock(lock);
    next.mode = "selected";
    next.frozen = [];
    nodeLock.upsertLock(next);
  }
};

/* Selection */

// cells that have hands of the acting player, as on the grid
const selectableCells = computed(() => {
  if (!spot.value) return [];
  const p = playerIndex.value;
  const hands = props.cards[p] ?? [];
  const cells = new Set<number>();
  for (let i = 0; i < hands.length; ++i) {
    const weight = props.results.weights[p][i];
    const normalizer = props.results.normalizer[p][i];
    if (weight > 0 && normalizer > 0) cells.add(pairCell(hands[i]));
  }
  return [...cells].sort((a, b) => a - b);
});

const hasSelection = computed(() => props.selectedCells.length > 0);

const selectionText = computed(() => {
  if (!hasSelection.value) return "Drag on the grid to select hands.";
  const n = props.selectedCells.length;
  return `${plural(n, "hand class", "hand classes")} selected`;
});

const selectAll = () => {
  const cells = selectableCells.value;
  const current = props.selectedCells;
  // re-emitting the same selection would reset the typed percentages (both
  // arrays are sorted)
  if (
    current.length === cells.length &&
    current.every((cell, i) => cell === cells[i])
  ) {
    return;
  }
  emit("update:selected-cells", [...cells]);
};

const clearSelection = () => {
  emit("update:selected-cells", []);
};

/* Mix */

// % per action in engine order; "" is an empty box
const percents = ref<(number | string)[]>([]);

// prefill with the current mix of the selected hands
watch(
  [() => props.selectedCells, () => props.results, spot],
  () => {
    const mix =
      spot.value && hasSelection.value
        ? classMixFromResults(
            props.results,
            props.cards,
            playerIndex.value,
            props.selectedCells
          )
        : null;
    percents.value = mix
      ? mix.map((v) => Math.round(v * 1000) / 10)
      : actions.value.map(() => "");
  },
  { immediate: true }
);

const percentValues = computed(() =>
  actions.value.map((_, i) => {
    const value = Number(percents.value[i]);
    return Number.isFinite(value) && value > 0 ? value : 0;
  })
);

const total = computed(() => percentValues.value.reduce((a, b) => a + b, 0));

const setFull = (index: number) => {
  percents.value = actions.value.map((_, i) => (i === index ? 100 : 0));
};

/* Lock editing */

const canUnlock = computed(() => {
  const lock = editableLock.value;
  if (!lock) return false;
  const selected = new Set(props.selectedCells);
  return lock.classes.some((c) => selected.has(c.cell));
});

const lockSelected = () => {
  if (!spot.value || !hasSelection.value) return;
  const mix = normalizeMix(percentValues.value);
  if (!mix) {
    nodeLock.message = "Set at least one action above 0%.";
    return;
  }

  const base = editableLock.value ? copyLock(editableLock.value) : null;
  const selected = new Set(props.selectedCells);
  const classes = [
    ...(base?.classes ?? []).filter((c) => !selected.has(c.cell)),
    ...props.selectedCells.map((cell) => ({ cell, mix: [...mix] })),
  ].sort((a, b) => a.cell - b.cell);

  // "all" keeps the frozen mixes (and their source) once they are captured
  let frozen: NodeLockComboMix[] = [];
  let source = currentSource();
  if (mode.value === "all") {
    if (base && base.frozen.length > 0) {
      frozen = base.frozen;
      source = base.source;
    } else {
      frozen = frozenNow();
    }
  }

  nodeLock.upsertLock({
    key: lockKey.value,
    history: [...props.history],
    player: playerIndex.value,
    actions: [...actions.value],
    classes,
    frozen,
    pathLabel: props.pathLabel,
    mode: mode.value,
    source,
  });
  clearSelection();
};

const unlockSelected = () => {
  const lock = editableLock.value;
  if (!lock) return;
  const selected = new Set(props.selectedCells);
  const next = copyLock(lock);
  next.classes = next.classes.filter((c) => !selected.has(c.cell));

  if (next.classes.length === 0 && next.mode === "selected") {
    nodeLock.removeLock(lock.key);
  } else {
    nodeLock.upsertLock(next);
  }
  clearSelection();
};

const removeNodeLock = () => {
  nodeLock.removeLock(lockKey.value);
};

/* Lock list */

// edited since the loaded locked solve: pending again
const isApplied = (lock: NodeLock) => nodeLock.isKeyApplied(lock.key);

const lockDetails = (lock: NodeLock) =>
  [
    lock.player === 0 ? "OOP" : "IP",
    plural(lock.classes.length, "hand class", "hand classes"),
    lock.mode === "all" ? "All hands" : "Selected only",
  ].join(" · ");

// ResultNav opens the node
const goTo = (lock: NodeLock) => {
  nodeLock.pendingNavPath = [...lock.history];
};

const isConfirmingClear = ref(false);
let confirmTimer: ReturnType<typeof setTimeout> | undefined;

const clearAll = () => {
  clearTimeout(confirmTimer);
  if (!isConfirmingClear.value) {
    isConfirmingClear.value = true;
    confirmTimer = setTimeout(() => (isConfirmingClear.value = false), 3000);
    return;
  }
  isConfirmingClear.value = false;
  nodeLock.clearLocks();
};

onUnmounted(() => clearTimeout(confirmTimer));

/* Re-solve */

// a navigation step still running could query the rebuilt game
const isResolveDisabled = computed(
  () =>
    nodeLock.locks.length === 0 ||
    props.isBusy ||
    store.isSolverRunning ||
    store.isFinalizing
);

const resolve = () => {
  if (isResolveDisabled.value) return;
  // come back to this node afterwards if it is a flop decision node
  emit("resolve", props.isFlopNode ? [...props.history] : []);
};

/* Before / after */

const hasLockedSummary = computed(
  () => nodeLock.isLockedSolve && nodeLock.lockedSummary !== null
);

const percentText = (value: number) => `${toFixed1(value * 100)}%`;

const diffText = (value: number) => {
  const text = toFixedAdaptive(value);
  return value > 0 && Number(text) !== 0 ? `+${text}` : text;
};

// root EV / equity of the last unlocked solve and of the loaded locked solve
const summaryRows = computed(() => {
  const base = nodeLock.baseline;
  if (!base) return [];
  const locked = hasLockedSummary.value ? nodeLock.lockedSummary : null;
  return ["OOP", "IP"].map((name, p) => ({
    name,
    ev: toFixedAdaptive(base.ev[p]),
    equity: percentText(base.equity[p]),
    lockedEv: locked ? toFixedAdaptive(locked.ev[p]) : "",
    diff: locked ? diffText(locked.ev[p] - base.ev[p]) : "",
    lockedEquity: locked ? percentText(locked.equity[p]) : "",
  }));
});
</script>
