<template>
  <div class="flex mt-1 px-1">
    <!-- Left: selectors + preview grid -->
    <div class="shrink-0">
      <div v-if="error" class="text-red-500 mb-3">
        Could not load preflop ranges: {{ error }}
      </div>

      <div class="flex flex-wrap items-center gap-x-4 gap-y-2 mb-3">
        <label class="flex items-center gap-1">
          <span class="text-sm">Game</span>
          <select v-model="gametype" class="rounded-lg px-2 py-1 text-sm">
            <option v-for="g in gametypeList" :key="g.key" :value="g.key">
              {{ g.label }}
            </option>
          </select>
        </label>

        <label class="flex items-center gap-1">
          <span class="text-sm">Stack</span>
          <select v-model="stack" class="rounded-lg px-2 py-1 text-sm">
            <option v-for="s in stackList" :key="s" :value="s">{{ s }}</option>
          </select>
        </label>

        <label class="flex items-center gap-1">
          <span class="text-sm">Position</span>
          <select v-model="position" class="rounded-lg px-2 py-1 text-sm">
            <option v-for="p in positionList" :key="p" :value="p">{{ p }}</option>
          </select>
        </label>

        <label class="flex items-center gap-1">
          <span class="text-sm">Spot</span>
          <select v-model="spotId" class="rounded-lg px-2 py-1 text-sm min-w-[16rem]">
            <option v-for="sp in spotsForPosition" :key="sp.id" :value="sp.id">
              {{ sp.label }}
            </option>
          </select>
        </label>
      </div>

      <!-- Preview grid: raise/all-in (red) stacked over call (green); height = copy weight -->
      <table class="shadow-md select-none snug">
        <tr v-for="row in 13" :key="row" class="h-9">
          <td
            v-for="col in 13"
            :key="col"
            class="relative w-[2.625rem] border border-black"
          >
            <div
              :class="
                'absolute w-full h-full left-0 top-0 ' +
                (row === col ? 'bg-neutral-700' : 'bg-neutral-800')
              "
            >
              <div
                class="absolute w-full h-full left-0 top-0 bg-bottom bg-no-repeat"
                :style="cellFillStyle(row, col)"
              ></div>
            </div>
            <div
              :class="
                'absolute -top-px left-[0.1875rem] z-10 text-shadow ' +
                (cellWeight(row, col) > 0 ? 'text-white' : 'text-neutral-500')
              "
            >
              {{ cellText(row, col) }}
            </div>
            <div
              class="absolute bottom-px right-1 z-10 text-sm text-shadow text-white"
            >
              {{
                cellWeight(row, col) > 0 && cellWeight(row, col) < 100
                  ? cellWeight(row, col).toFixed(0)
                  : ""
              }}
            </div>
          </td>
        </tr>
      </table>
    </div>

    <!-- Right: action, copy buttons, legend -->
    <div class="ml-6 max-w-[20rem]">
      <div v-if="currentSpot" class="mb-3">
        <div class="font-bold">{{ currentSpot.label }}</div>
        <div class="text-sm text-gray-500">
          {{ gametypeList.find((g) => g.key === gametype)?.label }} ·
          {{ stack }} · {{ combos.toFixed(1) }} combos
          ({{ ((combos * 100) / 1326).toFixed(1) }}%)
        </div>
      </div>

      <label class="block mb-3">
        <span class="text-sm">Copy as</span>
        <select v-model="action" class="ml-2 rounded-lg px-2 py-1 text-sm">
          <option v-for="a in COPY_ACTIONS" :key="a.value" :value="a.value">
            {{ a.label }}
          </option>
        </select>
      </label>

      <div class="flex gap-3 mb-2">
        <button
          class="button-base button-blue !px-5"
          :disabled="!currentSpot || busy"
          @click="copyTo(0)"
        >
          Copy to OOP
        </button>
        <button
          class="button-base button-blue !px-5"
          :disabled="!currentSpot || busy"
          @click="copyTo(1)"
        >
          Copy to IP
        </button>
      </div>

      <div v-if="copyMsg" class="text-sm text-green-600 mb-3">{{ copyMsg }}</div>
      <div v-if="copyErr" class="text-sm text-red-500 mb-3">{{ copyErr }}</div>

      <div class="mt-4 text-sm text-gray-500 leading-relaxed">
        <div class="flex items-center gap-2 mb-1">
          <span class="inline-block w-3 h-3 bg-red-700 border border-black"></span>
          Raise / All-in
          <span class="inline-block w-3 h-3 bg-green-700 border border-black ml-3"></span>
          Call
        </div>
        Fill height = how much of the hand is in this spot's range. Pick OOP or IP,
        then it loads straight into that player's range editor.
      </div>
    </div>
  </div>
</template>

<script setup lang="ts">
import { ref, computed, watch, onMounted } from "vue";
import { useStore } from "../store";
import { ranks } from "../utils";
import * as invokes from "../invokes";
import {
  loadPreflopData,
  handWeight,
  buildRangeString,
  countCombos,
  COPY_ACTIONS,
  type PreflopData,
  type Spot,
  type CopyAction,
} from "../preflop";

const POS_ORDER = ["UTG", "UTG1", "UTG2", "LJ", "HJ", "CO", "BTN", "SB", "BB"];

const store = useStore();

const data = ref<PreflopData | null>(null);
const error = ref("");

const gametype = ref("6max");
const stack = ref("100bb");
const position = ref("BTN");
const spotId = ref("");
const action = ref<CopyAction>("inRange");

const busy = ref(false);
const copyMsg = ref("");
const copyErr = ref("");

onMounted(async () => {
  try {
    data.value = await loadPreflopData();
    if (!data.value.gametypes[gametype.value]) {
      gametype.value = Object.keys(data.value.gametypes)[0];
    }
  } catch (e) {
    error.value = String(e);
  }
});

const gametypeList = computed(() =>
  data.value
    ? Object.entries(data.value.gametypes).map(([key, v]) => ({
        key,
        label: v.label,
      }))
    : []
);

const stackList = computed(() => {
  const g = data.value?.gametypes[gametype.value];
  return g ? Object.keys(g.stacks) : [];
});

const spots = computed<Spot[]>(() => {
  const g = data.value?.gametypes[gametype.value];
  return g?.stacks[stack.value]?.spots ?? [];
});

const positionList = computed(() => {
  const set = new Set(spots.value.map((s) => s.pos));
  return [...set].sort(
    (a, b) => POS_ORDER.indexOf(a) - POS_ORDER.indexOf(b)
  );
});

const spotsForPosition = computed(() =>
  spots.value.filter((s) => s.pos === position.value)
);

const currentSpot = computed<Spot | null>(
  () => spots.value.find((s) => s.id === spotId.value) ?? null
);

// Keep selections valid as parents change.
watch([gametype, data], () => {
  if (!stackList.value.includes(stack.value) && stackList.value.length) {
    stack.value = stackList.value[0];
  }
});
watch([stack, gametype, data], () => {
  if (!positionList.value.includes(position.value) && positionList.value.length) {
    position.value = positionList.value[0];
  }
});
watch([position, stack, gametype, data], () => {
  if (
    !spotsForPosition.value.some((s) => s.id === spotId.value) &&
    spotsForPosition.value.length
  ) {
    spotId.value = spotsForPosition.value[0].id;
  }
});
watch([spotId, action], () => {
  copyMsg.value = "";
  copyErr.value = "";
});

// --- grid ---
const cellText = (row: number, col: number) => {
  const r1 = 13 - Math.min(row, col);
  const r2 = 13 - Math.max(row, col);
  return ranks[r1] + ranks[r2] + ["s", "", "o"][Math.sign(row - col) + 1];
};

const cellWeight = (row: number, col: number) => {
  const sp = currentSpot.value;
  if (!sp) return 0;
  return handWeight(sp.hands[cellText(row, col)], action.value) * 100;
};

// green = call part, red = raise/all-in part (consistent with selected action)
const cellParts = (row: number, col: number) => {
  const sp = currentSpot.value;
  if (!sp) return { green: 0, red: 0 };
  const t = sp.hands[cellText(row, col)];
  if (!t) return { green: 0, red: 0 };
  const [raise, call, allin, range] = t;
  const green =
    action.value === "raiseAllin" ? 0 : (range * call) / 100;
  const red =
    action.value === "call" ? 0 : (range * (raise + allin)) / 100;
  return { green: green * 100, red: red * 100 };
};

const cellFillStyle = (row: number, col: number) => {
  const { green, red } = cellParts(row, col);
  const total = green + red;
  if (total <= 0) return { "background-size": "100% 0%" };
  const greenShare = (green / total) * 100;
  return {
    "background-image": `linear-gradient(to top, #15803d 0% ${greenShare}%, #b91c1c ${greenShare}% 100%)`,
    "background-size": `100% ${total}%`,
  };
};

const combos = computed(() =>
  currentSpot.value ? countCombos(currentSpot.value.hands, action.value) : 0
);

// --- copy ---
const copyTo = async (player: 0 | 1) => {
  const sp = currentSpot.value;
  if (!sp) return;
  busy.value = true;
  copyMsg.value = "";
  copyErr.value = "";
  try {
    const str = buildRangeString(sp.hands, action.value);
    if (str === "") {
      await invokes.rangeClear(player);
      store.ranges[player].fill(0);
    } else {
      const err = await invokes.rangeFromString(player, str);
      if (err) {
        copyErr.value = err;
        return;
      }
      const weights = await invokes.rangeGetWeights(player);
      for (let i = 0; i < 13 * 13; ++i) {
        store.ranges[player][i] = weights[i] * 100;
      }
    }
    const where = player === 0 ? "OOP" : "IP";
    copyMsg.value = `Copied to ${where} range (${combos.value.toFixed(1)} combos).`;
    store.sideView = player === 0 ? "oop-range" : "ip-range";
  } catch (e) {
    copyErr.value = String(e);
  } finally {
    busy.value = false;
  }
};
</script>
