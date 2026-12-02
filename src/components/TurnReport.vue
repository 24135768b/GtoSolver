<template>
  <div class="max-w-[64rem]">
    <div class="text-gray-700">
      Solves one turn game per turn card, starting from the turn with the OOP
      and IP ranges from the range editors. The bet and raise sizes apply to
      both players on the turn and river.
    </div>

    <!-- Inputs -->
    <div class="flex flex-wrap mt-4 gap-x-8 gap-y-3 items-end">
      <label class="flex flex-col">
        <span class="text-sm">Flop</span>
        <input
          v-model="flopText"
          type="text"
          placeholder="e.g. Td9d6h"
          :class="
            'w-32 px-2 py-1 rounded-lg text-sm ' +
            (flopText && flopCards === null ? 'input-error' : '')
          "
          :disabled="isRunning"
          @input="isFlopEdited = true"
        />
      </label>

      <label class="flex flex-col">
        <span class="text-sm">Starting pot</span>
        <input
          v-model.number="startingPot"
          type="number"
          :class="
            'w-24 px-2 py-1 rounded-lg text-sm text-center ' +
            (!isPositiveInt(startingPot) ? 'input-error' : '')
          "
          :disabled="isRunning"
          min="1"
        />
      </label>

      <label class="flex flex-col">
        <span class="text-sm">Effective stack</span>
        <input
          v-model.number="effectiveStack"
          type="number"
          :class="
            'w-24 px-2 py-1 rounded-lg text-sm text-center ' +
            (!isPositiveInt(effectiveStack) ? 'input-error' : '')
          "
          :disabled="isRunning"
          min="1"
        />
      </label>

      <label class="flex flex-col">
        <span class="text-sm">Bet size (% pot)</span>
        <input
          v-model="betText"
          type="text"
          placeholder="e.g. 50"
          :class="
            'w-24 px-2 py-1 rounded-lg text-sm text-center ' +
            (betCheck.error ? 'input-error' : '')
          "
          :disabled="isRunning"
        />
      </label>

      <label class="flex flex-col">
        <span class="text-sm">Raise size</span>
        <input
          v-model="raiseText"
          type="text"
          placeholder="e.g. 3x"
          :class="
            'w-24 px-2 py-1 rounded-lg text-sm text-center ' +
            (raiseCheck.error ? 'input-error' : '')
          "
          :disabled="isRunning"
        />
      </label>

      <button
        class="button-base button-blue"
        :disabled="isRunning"
        @click="loadFromSolverSettings"
      >
        Use Board / Tree Settings
      </button>
    </div>

    <div class="flex flex-wrap mt-3 gap-x-8 gap-y-3 items-center">
      <label>
        Target exploitability:
        <input
          v-model.number="targetExploitability"
          type="number"
          :class="
            'w-20 ml-2 px-2 py-1 rounded-lg text-sm text-center ' +
            (!(targetExploitability > 0) ? 'input-error' : '')
          "
          :disabled="isRunning"
          min="0"
          step="0.1"
        />
        % of pot
      </label>

      <label>
        Max iterations per turn:
        <input
          v-model.number="maxIterations"
          type="number"
          :class="
            'w-24 ml-2 px-2 py-1 rounded-lg text-sm text-center ' +
            (!isNonNegativeInt(maxIterations) || maxIterations > 100000
              ? 'input-error'
              : '')
          "
          :disabled="isRunning"
          min="0"
          max="100000"
        />
      </label>

      <label class="flex items-center">
        <input
          v-model="enableCompression"
          type="checkbox"
          class="mr-2 rounded"
          :disabled="isRunning"
        />
        Compress memory
      </label>
    </div>

    <div v-if="inputError" class="mt-3 text-red-500">
      Error: {{ inputError }}
    </div>

    <div class="flex mt-4 gap-3 items-center">
      <button
        class="button-base button-blue"
        :disabled="isRunning || inputError !== '' || store.isSolverRunning"
        @click="run"
      >
        Run Report
      </button>
      <button
        class="button-base button-red"
        :disabled="!isRunning || isStopping"
        @click="isStopping = true"
      >
        Stop
      </button>
      <span v-if="isRunning" class="spinner inline-block ml-2"></span>
      <span class="ml-2">{{ statusText }}</span>
    </div>
    <div v-if="store.isSolverRunning && !isRunning" class="mt-2 text-gray-600">
      The main solver is running; wait for it to finish or pause it.
    </div>

    <!-- Report -->
    <template v-if="rows.length > 0">
      <div class="flex flex-wrap mt-6 gap-x-6 gap-y-3 items-end">
        <label class="flex flex-col">
          <span class="text-sm">Decision</span>
          <select
            v-model="nodeIndex"
            class="w-56 px-1 py-0.5 border-gray-600 bg-gray-200 rounded-lg shadow cursor-pointer bg-right"
          >
            <option v-for="(label, i) in nodeLabels" :key="i" :value="i">
              {{ label }}
            </option>
          </select>
        </label>

        <label class="flex flex-col">
          <span class="text-sm">Sort by</span>
          <select
            v-model="sortKey"
            class="w-44 px-1 py-0.5 border-gray-600 bg-gray-200 rounded-lg shadow cursor-pointer bg-right"
          >
            <option value="card">Turn card</option>
            <option value="eq">OOP equity</option>
            <option
              v-for="(action, i) in columnActions"
              :key="action.label"
              :value="`action-${i}`"
            >
              {{ action.display }} %
            </option>
          </select>
        </label>

        <button class="button-base button-blue" @click="exportCsv">
          Export CSV
        </button>
      </div>

      <table class="mt-3 w-full text-sm text-center align-middle shadow">
        <thead class="bg-gray-100">
          <tr class="h-8">
            <th class="w-16">Turn</th>
            <th class="w-48">Strategy</th>
            <th v-for="action in columnActions" :key="action.label">
              <span
                class="inline-block w-2.5 h-2.5 mr-1 rounded-sm"
                :style="{ backgroundColor: action.color }"
              ></span>
              {{ action.display }}
            </th>
            <th>OOP EQ</th>
            <th>OOP EV</th>
            <th>Exploit.</th>
          </tr>
        </thead>
        <tbody>
          <tr v-if="average" class="h-8 bg-blue-50 font-semibold border-b">
            <td>Average</td>
            <td class="px-2">
              <div
                class="h-4 rounded-sm bg-neutral-800"
                :style="{ backgroundImage: barImage(average.freqs) }"
              ></div>
            </td>
            <td v-for="(freq, i) in average.freqs" :key="i">
              {{ percent(freq) }}
            </td>
            <td>{{ percent(average.equity) }}</td>
            <td>{{ average.ev.toFixed(2) }}</td>
            <td></td>
          </tr>

          <tr
            v-for="row in sortedRows"
            :key="row.card"
            class="h-8 border-b border-gray-200 bg-gray-50"
          >
            <td class="font-semibold">
              <span :class="cardText(row.card).colorClass">
                {{ cardText(row.card).rank + cardText(row.card).suit }}
              </span>
            </td>

            <template v-if="row.result.error">
              <td :colspan="columnActions.length + 4" class="text-red-500">
                {{ row.result.error }}
              </td>
            </template>

            <template v-else>
              <td class="px-2">
                <div
                  v-if="rowFreqs(row)"
                  class="h-4 rounded-sm bg-neutral-800"
                  :style="{ backgroundImage: barImage(rowFreqs(row)!) }"
                ></div>
                <span v-else class="text-gray-400">No range</span>
              </td>
              <td v-for="(_, i) in columnActions" :key="i">
                {{ rowFreqs(row) ? percent(rowFreqs(row)![i]) : "-" }}
              </td>
              <td>{{ percent(row.result.equity[0]) }}</td>
              <td>{{ row.result.ev[0].toFixed(2) }}</td>
              <td class="text-gray-500">
                {{ exploitPercent(row.result) }}
              </td>
            </template>
          </tr>
        </tbody>
      </table>
    </template>
  </div>
</template>

<script setup lang="ts">
import { computed, ref, watch } from "vue";
import { useStore, useConfigStore } from "../store";
import {
  ranks,
  suitLetters,
  cardText,
  parseCardString,
  sanitizeBetString,
  convertBetString,
  actionColor,
} from "../utils";
import { AggregateTurnResult } from "../result-types";
import * as invokes from "../invokes";

import { save } from "@tauri-apps/api/dialog";
import { writeTextFile } from "@tauri-apps/api/fs";

type Row = { card: number; result: AggregateTurnResult };
type ColumnAction = { label: string; display: string; color: string };

const store = useStore();
const config = useConfigStore();

/* Inputs */

const flopText = ref("");
const isFlopEdited = ref(false);
const startingPot = ref(config.startingPot);
const effectiveStack = ref(config.effectiveStack);
const betText = ref("50");
const raiseText = ref("3x");
const targetExploitability = ref(0.5);
const maxIterations = ref(300);
const enableCompression = ref(false);

const boardToText = (board: number[]) =>
  board
    .slice(0, 3)
    .map((card) => ranks[card >>> 2] + suitLetters[card & 3])
    .join("");

// Follow the Board page until the user types their own flop.
watch(
  () => config.board.slice(0, 3).join(","),
  () => {
    if (!isFlopEdited.value && config.board.length >= 3) {
      flopText.value = boardToText(config.board);
    }
  },
  { immediate: true }
);

const loadFromSolverSettings = () => {
  if (config.board.length >= 3) {
    flopText.value = boardToText(config.board);
    isFlopEdited.value = false;
  }
  startingPot.value = config.startingPot;
  effectiveStack.value = config.effectiveStack;
};

const flopCards = computed((): number[] | null => {
  const text = flopText.value.replace(/[\s,]/g, "");
  if (text.length !== 6) return null;
  const cards = [0, 2, 4].map((i) => parseCardString(text.slice(i, i + 2)));
  if (cards.some((c) => c === null)) return null;
  if (new Set(cards).size !== 3) return null;
  return cards as number[];
});

const betCheck = computed(() => {
  const { s, valid } = sanitizeBetString(betText.value, false);
  if (!valid) return { value: "", error: `Bet size: ${s}` };
  if (s === "") return { value: "", error: "Enter a bet size" };
  if (s.includes(",")) return { value: "", error: "Enter a single bet size" };
  return { value: convertBetString(s), error: "" };
});

const raiseCheck = computed(() => {
  const { s, valid } = sanitizeBetString(raiseText.value, true);
  if (!valid) return { value: "", error: `Raise size: ${s}` };
  if (s.includes(",")) return { value: "", error: "Enter a single raise size" };
  return { value: convertBetString(s), error: "" };
});

const isPositiveInt = (v: number) => Number.isInteger(v) && v > 0;
const isNonNegativeInt = (v: number) => Number.isInteger(v) && v >= 0;

const inputError = computed(() => {
  if (flopCards.value === null) {
    return flopText.value
      ? "Flop must be 3 distinct cards, e.g. Td9d6h"
      : "Enter a flop";
  }
  if (!isPositiveInt(startingPot.value)) return "Invalid starting pot";
  if (!isPositiveInt(effectiveStack.value)) return "Invalid effective stack";
  if (betCheck.value.error) return betCheck.value.error;
  if (raiseCheck.value.error) return raiseCheck.value.error;
  if (!(targetExploitability.value > 0)) return "Invalid target exploitability";
  if (!isNonNegativeInt(maxIterations.value) || maxIterations.value > 100000) {
    return "Invalid max iterations";
  }
  return "";
});

/* Running */

const isRunning = ref(false);
const isStopping = ref(false);
const statusText = ref("");
const rows = ref<Row[]>([]);
const reportPot = ref(0);

const run = async () => {
  const flop = flopCards.value;
  if (!flop || inputError.value) return;

  const [oopCombos, ipCombos] = await Promise.all([
    invokes.rangeNumCombos(0),
    invokes.rangeNumCombos(1),
  ]);
  if (oopCombos === 0 || ipCombos === 0) {
    statusText.value = "Error: set both the OOP and IP ranges first.";
    return;
  }

  // Turn cards from A down to 2, spades first, skipping the flop.
  const turns: number[] = [];
  for (let card = 51; card >= 0; --card) {
    if (!flop.includes(card)) turns.push(card);
  }

  isRunning.value = true;
  isStopping.value = false;
  rows.value = [];
  reportPot.value = startingPot.value;
  const start = performance.now();

  for (let i = 0; i < turns.length; ++i) {
    if (isStopping.value) break;
    const { rank, suit } = cardText(turns[i]);
    statusText.value = `Solving turn ${rank}${suit} (${i + 1}/${
      turns.length
    })...`;

    const result = await invokes.aggregateSolveTurn(
      flop,
      turns[i],
      startingPot.value,
      effectiveStack.value,
      betCheck.value.value,
      raiseCheck.value.value,
      targetExploitability.value,
      maxIterations.value,
      enableCompression.value
    );
    rows.value.push({ card: turns[i], result });

    // The same settings fail the same way on every card, so stop early.
    if (result.error && i === 0) break;
  }

  const seconds = ((performance.now() - start) / 1000).toFixed(1);
  const done = rows.value.length;
  if (rows.value.length === 1 && rows.value[0].result.error) {
    statusText.value = `Error: ${rows.value[0].result.error}`;
    rows.value = [];
  } else if (done < turns.length) {
    statusText.value = `Stopped after ${done}/${turns.length} turns (${seconds}s).`;
  } else {
    statusText.value = `Done: ${done} turns in ${seconds}s.`;
  }
  isRunning.value = false;
  isStopping.value = false;
};

/* Report */

const nodeLabels = [
  "OOP first action",
  "IP vs check",
  "IP vs bet",
  "OOP vs check → IP bet",
];
const nodeIndex = ref(0);
const sortKey = ref("card");

const actionDisplay = (label: string) => {
  const [name, amount] = label.split(":");
  const displayName = name === "Allin" ? "All-in" : name;
  return amount === "0" ? displayName : `${displayName} ${amount}`;
};

// Columns come from the first turn where this decision exists; the action
// set is the same on every turn because pot and stack do not change.
const columnActions = computed((): ColumnAction[] => {
  for (const row of rows.value) {
    const node = row.result.nodes?.[nodeIndex.value];
    if (node && node.actions.length > 0) {
      const labels = node.actions;
      const numBet = labels.filter((a) => a.split(":")[1] !== "0").length;
      return labels.map((label, i) => ({
        label,
        display: actionDisplay(label),
        color: actionColor(label.split(":")[0], i, labels.length, numBet),
      }));
    }
  }
  return [];
});

const rowFreqs = (row: Row): number[] | null => {
  const node = row.result.nodes?.[nodeIndex.value];
  if (!node || node.actions.length === 0) return null;
  return columnActions.value.map((action) => {
    const i = node.actions.indexOf(action.label);
    return i === -1 ? 0 : node.freqs[i];
  });
};

const okRows = computed(() => rows.value.filter((r) => !r.result.error));

// Every turn card is weighted equally.
const average = computed(() => {
  const withNode = okRows.value.filter((r) => rowFreqs(r) !== null);
  if (withNode.length === 0) return null;
  const freqs = columnActions.value.map(
    (_, i) =>
      withNode.reduce((acc, r) => acc + rowFreqs(r)![i], 0) / withNode.length
  );
  const n = okRows.value.length;
  return {
    freqs,
    equity: okRows.value.reduce((acc, r) => acc + r.result.equity[0], 0) / n,
    ev: okRows.value.reduce((acc, r) => acc + r.result.ev[0], 0) / n,
  };
});

const sortedRows = computed(() => {
  const ret = [...rows.value];
  const key = sortKey.value;
  if (key === "eq") {
    ret.sort((a, b) => (b.result.equity[0] ?? -1) - (a.result.equity[0] ?? -1));
  } else if (key.startsWith("action-")) {
    const i = Number(key.slice("action-".length));
    ret.sort((a, b) => (rowFreqs(b)?.[i] ?? -1) - (rowFreqs(a)?.[i] ?? -1));
  }
  return ret;
});

watch(columnActions, () => {
  if (sortKey.value.startsWith("action-")) sortKey.value = "card";
});

const percent = (value: number) => `${(value * 100).toFixed(1)}%`;

const exploitPercent = (result: AggregateTurnResult) =>
  `${((result.exploitability / reportPot.value) * 100).toFixed(2)}%`;

const barImage = (freqs: number[]) => {
  let pos = 0;
  let ret = "linear-gradient(to right";
  freqs.forEach((freq, i) => {
    const width = freq * 100;
    ret += `, ${columnActions.value[i].color} ${pos}% ${pos + width}%`;
    pos += width;
  });
  return ret + ")";
};

const cardString = (card: number) => ranks[card >>> 2] + suitLetters[card & 3];

const exportCsv = async () => {
  const header = [
    "Turn",
    ...columnActions.value.map((a) => `${a.display} %`),
    "OOP Equity",
    "OOP EV",
    "IP Equity",
    "IP EV",
    "Exploitability",
  ];
  const lines = [header.join(",")];
  for (const row of sortedRows.value) {
    if (row.result.error) {
      lines.push(`${cardString(row.card)},"${row.result.error}"`);
      continue;
    }
    const freqs = rowFreqs(row) ?? columnActions.value.map(() => Number.NaN);
    lines.push(
      [
        cardString(row.card),
        ...freqs.map((f) => (isNaN(f) ? "-" : f)),
        row.result.equity[0],
        row.result.ev[0],
        row.result.equity[1],
        row.result.ev[1],
        row.result.exploitability,
      ].join(",")
    );
  }

  const flop = flopCards.value ? flopCards.value.map(cardString).join("") : "";
  const node = nodeLabels[nodeIndex.value].replace(/[^A-Za-z]+/g, "-");
  const filePath = await save({
    defaultPath: `turn-report-${flop}-${node}.csv`,
    filters: [{ name: "CSV Files", extensions: ["csv"] }],
  });
  if (filePath) {
    await writeTextFile(filePath, lines.join("\n"));
  }
};
</script>
