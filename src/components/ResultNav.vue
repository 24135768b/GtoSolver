<template>
  <div
    ref="navDiv"
    class="flex shrink-0 h-[10.5rem] gap-1 p-1 overflow-x-auto whitespace-nowrap snug"
  >
    <div
      v-for="spot in spots"
      :key="spot.index"
      :class="
        'flex flex-col relative h-full px-1 py-0.5 justify-start ' +
        'rounded-lg shadow-md border-[3px] transition group ' +
        (spot.type === 'chance'
          ? isSelectedChanceSkipped && spot.index > selectedChanceIndex
            ? ''
            : 'hover:border-red-600 '
          : 'hover:border-blue-600 ') +
        (spot.index === selectedChanceIndex
          ? 'border-red-600 cursor-default'
          : spot.index === selectedSpotIndex
          ? 'border-blue-600 cursor-default'
          : spot.type === 'chance' &&
            isSelectedChanceSkipped &&
            spot.index > selectedChanceIndex
          ? 'border-gray-400 cursor-default'
          : 'border-gray-400 cursor-pointer')
      "
      @click="selectSpot(spot.index, false)"
    >
      <!-- Root or Chance -->
      <template v-if="spot.type === 'root' || spot.type === 'chance'">
        <div
          :class="
            'px-1.5 pt-1 pb-0.5 font-semibold ' +
            (spot.index === selectedChanceIndex
              ? ''
              : isSelectedChanceSkipped && spot.index > selectedChanceIndex
              ? 'opacity-70'
              : 'group-hover:opacity-100 opacity-70')
          "
        >
          {{ spot.player.toUpperCase() }}
        </div>
        <div
          class="flex flex-col flex-grow px-3 items-center justify-evenly font-semibold"
        >
          <div class="relative">
            <span
              v-for="card of spotCards(spot)"
              :key="card.rank + card.suit"
              :class="
                (spot.type === 'root'
                  ? 'mx-px '
                  : 'inline-block w-8 text-center ') + card.colorClass
              "
            >
              {{ card.rank + card.suit }}
            </span>
            <template
              v-if="spot.type === 'chance' && spot.selectedIndex !== -1"
            >
              <button
                :class="
                  'absolute -top-[1.375rem] left-1/2 -ml-3 w-6 h-6 ' +
                  (isCardAvailable(spot, 0, 1)
                    ? 'opacity-70 hover:opacity-100 text-gray-700'
                    : 'text-red-300')
                "
                @click.stop="
                  isCardAvailable(spot, 0, 1) && dealArrow(spot, 0, 1)
                "
              >
                <ChevronUpIcon class="w-full h-full" />
              </button>
              <button
                :class="
                  'absolute -left-[1.375rem] top-1/2 -mt-3 w-6 h-6 ' +
                  (isCardAvailable(spot, 1, 0)
                    ? 'opacity-70 hover:opacity-100 text-gray-700'
                    : 'text-red-300')
                "
                @click.stop="
                  isCardAvailable(spot, 1, 0) && dealArrow(spot, 1, 0)
                "
              >
                <ChevronLeftIcon class="w-full h-full" />
              </button>
              <button
                :class="
                  'absolute -right-[1.375rem] top-1/2 -mt-3 w-6 h-6 ' +
                  (isCardAvailable(spot, -1, 0)
                    ? 'opacity-70 hover:opacity-100 text-gray-700'
                    : 'text-red-300')
                "
                @click.stop="
                  isCardAvailable(spot, -1, 0) && dealArrow(spot, -1, 0)
                "
              >
                <ChevronRightIcon class="w-full h-full" />
              </button>
              <button
                :class="
                  'absolute -bottom-[1.375rem] left-1/2 -ml-3 w-6 h-6 ' +
                  (isCardAvailable(spot, 0, -1)
                    ? 'opacity-70 hover:opacity-100 text-gray-700'
                    : 'text-red-300')
                "
                @click.stop="
                  isCardAvailable(spot, 0, -1) && dealArrow(spot, 0, -1)
                "
              >
                <ChevronDownIcon class="w-full h-full" />
              </button>
            </template>
          </div>
          <div
            :class="
              spot.index === selectedChanceIndex
                ? ''
                : isSelectedChanceSkipped && spot.index > selectedChanceIndex
                ? 'opacity-70'
                : 'group-hover:opacity-100 opacity-70'
            "
          >
            <div>Pot {{ spot.pot }}</div>
            <div>Stack {{ spot.stack }}</div>
          </div>
        </div>

        <button
          v-if="
            spot.index === selectedChanceIndex &&
            spot.selectedIndex !== -1 &&
            !isDealing
          "
          class="absolute top-1.5 right-1.5 opacity-70 hover:opacity-100 text-gray-700"
          @click="deal(spot.selectedIndex)"
        >
          <XMarkIcon class="w-6 h-6" />
        </button>
      </template>

      <!-- Player -->
      <template v-if="spot.type === 'player'">
        <div
          :class="
            'px-1.5 py-1 font-semibold group-hover:opacity-100 ' +
            (spot.index === selectedSpotIndex ? '' : 'opacity-70')
          "
        >
          {{ spot.player.toUpperCase() }}
        </div>
        <Tippy
          v-if="lockStates[spot.index]"
          class="flex absolute top-2 right-1.5"
          :content="
            lockStates[spot.index] === 'applied'
              ? 'Node lock (in this solve)'
              : 'Node lock (not solved yet)'
          "
        >
          <LockClosedIcon
            :class="
              'w-4 h-4 ' +
              (lockStates[spot.index] === 'applied'
                ? 'text-amber-500'
                : 'text-gray-400')
            "
          />
        </Tippy>
        <div class="flex-grow overflow-y-auto">
          <button
            v-for="action of spot.actions"
            :key="action.index"
            :class="
              'flex w-full px-1.5 rounded-md transition-colors hover:bg-blue-100 ' +
              (action.isSelected ? 'bg-blue-100 ' : '')
            "
            @click.stop="play(spot.index, action.index)"
          >
            <span class="inline-block relative w-4 mr-0.5">
              <span
                v-if="
                  spot.index === selectedSpotIndex &&
                  !(selectedChanceIndex !== -1 && !canChanceReports)
                "
                class="absolute top-[0.3125rem] left-0 w-3 h-3 rounded-sm"
                :style="{ backgroundColor: action.color }"
              ></span>
              <span v-if="action.isSelected">
                <CheckIcon class="absolute top-[0.1875rem] -left-0.5 w-4 h-4" />
              </span>
            </span>
            <span
              :class="
                'pr-0.5 font-semibold group-hover:opacity-100 ' +
                (action.isSelected || spot.index === selectedSpotIndex
                  ? ''
                  : 'opacity-70')
              "
            >
              {{ action.name }}
              {{ action.amount === "0" ? "" : action.amount }}
            </span>
            <span
              v-if="spot.index === selectedSpotIndex && rates != null"
              :class="
                'ml-auto pl-1.5 group-hover:opacity-100 ' +
                (action.isSelected || spot.index === selectedSpotIndex
                  ? ''
                  : 'opacity-70')
              "
            >
              [{{ (rates[action.index] * 100).toFixed(1) }}%]
            </span>
          </button>
        </div>
      </template>

      <!-- Terminal -->
      <template v-else-if="spot.type === 'terminal'">
        <div
          :class="
            'px-1.5 pt-1 pb-0.5 font-semibold group-hover:opacity-100 ' +
            (spot.index === selectedSpotIndex ? '' : 'opacity-70')
          "
        >
          {{ spot.player.toUpperCase() }}
        </div>
        <div
          :class="
            'flex flex-col flex-grow items-center justify-evenly font-semibold group-hover:opacity-100 ' +
            (spot.index === selectedSpotIndex ? '' : 'opacity-70')
          "
        >
          <div v-if="spot.equityOop === 0 || spot.equityOop === 1" class="px-3">
            {{ ["IP", "OOP"][spot.equityOop] }} Wins
          </div>
          <div v-else-if="spot.equityOop !== -1" class="px-1.5">
            <div class="mb-0.5">Equity</div>
            <div class="flex w-full px-1.5">
              <span>OOP</span>
              <span class="ml-auto pl-2">
                {{ (spot.equityOop * 100).toFixed(1) }}%
              </span>
            </div>
            <div class="flex w-full px-1.5">
              <span>IP</span>
              <span class="ml-auto pl-2">
                {{ ((1 - spot.equityOop) * 100).toFixed(1) }}%
              </span>
            </div>
          </div>
          <div class="px-3">Pot {{ spot.pot }}</div>
        </div>
      </template>
    </div>
  </div>
</template>

<script setup lang="ts">
import { computed, nextTick, onUnmounted, toRefs, ref, watch } from "vue";
import { useSavedConfigStore } from "../store";
import { useNodeLockStore } from "../node-lock";
import { cardText, average, actionColor, capitalize } from "../utils";
import * as invokes from "../invokes";

import {
  Results,
  ChanceReports,
  Spot,
  SpotRoot,
  SpotChance,
  SpotPlayer,
} from "../result-types";

import { Tippy } from "vue-tippy";
import {
  CheckIcon,
  XMarkIcon,
  ChevronDownIcon,
  ChevronLeftIcon,
  ChevronRightIcon,
  ChevronUpIcon,
  LockClosedIcon,
} from "@heroicons/vue/20/solid";

const props = defineProps<{
  isHandlerUpdated: boolean;
  isBusy: boolean;
  cards: number[][];
  dealtCard: number;
}>();

const emit = defineEmits<{
  (event: "update:is-handler-updated", value: boolean): void;
  (event: "update:is-busy", value: boolean): void;
  (
    event: "trigger-update",
    selectedSpot: Spot | null,
    selectedChance: SpotChance | null,
    currentBoard: number[],
    results: Results,
    chanceReports: ChanceReports | null,
    totalBetAmount: number[],
    history: number[],
    pathLabel: string
  ): void;
}>();

const navDiv = ref<HTMLDivElement | null>(null);

const config = useSavedConfigStore();
const nodeLock = useNodeLockStore();
const { isHandlerUpdated, dealtCard } = toRefs(props);

const spots = ref<Spot[]>([]);
const rates = ref<number[] | null>(null);
const selectedSpotIndex = ref(-1);
const selectedChanceIndex = ref(-1);
const isDealing = ref(false);
const canChanceReports = ref(false);

const selectedSpot = computed(() =>
  selectedSpotIndex.value === -1 ||
  selectedSpotIndex.value >= spots.value.length
    ? null
    : spots.value[selectedSpotIndex.value]
);

const selectedChance = computed(() =>
  selectedChanceIndex.value === -1
    ? null
    : (spots.value[selectedChanceIndex.value] as SpotChance)
);

const isSelectedChanceSkipped = computed(() => {
  return selectedChance.value?.selectedIndex === -1;
});

const currentBoard = computed(() => {
  const board = [...config.board];
  const endIndex = selectedChance.value
    ? selectedChanceIndex.value
    : selectedSpotIndex.value;
  for (let i = 3; i < endIndex; ++i) {
    const spot = spots.value[i];
    if (spot.type === "chance") {
      const card = spot.selectedIndex;
      if (card !== -1) board.push(card);
      else return board;
    }
  }
  return board;
});

let selectedSpotIndexTmp = -1;
let selectedChanceIndexTmp = -1;

let results: Results | null = null;
let chanceReports: ChanceReports | null = null;
let totalBetAmount = [0, 0];
let totalBetAmountAppended = [0, 0];

/* Node locks */

// "Bet 50", "All-in 200", "Check"
const actionLabel = (name: string, amount: string) => {
  const displayName = name === "Allin" ? "All-in" : name;
  return amount === "0" ? displayName : `${displayName} ${amount}`;
};

// Selected action (or dealt card) of every spot before `spotIndex`.
const historyTo = (spotIndex: number) => {
  return spots.value.slice(1, spotIndex).map((spot) => spot.selectedIndex);
};

// Readable line to `spotIndex`, e.g. "OOP Check, IP Bet 50" ("Flop root" if
// no action was taken yet).
const pathLabelTo = (spotIndex: number) => {
  const parts: string[] = [];
  for (const spot of spots.value.slice(1, spotIndex)) {
    if (spot.type === "player") {
      const action = spot.actions[spot.selectedIndex];
      if (!action) continue;
      const label = actionLabel(action.name, action.amount);
      parts.push(`${spot.player.toUpperCase()} ${label}`);
    } else if (spot.type === "chance") {
      let text = "?";
      if (spot.selectedIndex !== -1) {
        const card = cardText(spot.selectedIndex);
        text = card.rank + card.suitLetter;
      }
      parts.push(`${capitalize(spot.player)} ${text}`);
    }
  }
  if (parts.length > 0) return parts.join(", ");
  return `${capitalize(spots.value[0]?.player ?? "flop")} root`;
};

// Lock icon state of every spot: only flop decision spots (no chance spot
// before them) can carry a node lock.
const lockStates = computed(() => {
  const isFlop = spots.value[0]?.player === "flop";
  let isBeforeChance = true;
  return spots.value.map((spot) => {
    if (spot.type === "chance") isBeforeChance = false;
    if (!isFlop || !isBeforeChance || spot.type !== "player") return null;
    const key = historyTo(spot.index).join(",");
    if (!nodeLock.lockKeys.includes(key)) return null;
    return nodeLock.isKeyApplied(key) ? "applied" : "pending";
  });
});

let isReady = false;
let isOpeningPath = false;
// Set once the results are closed (Build New Tree, locked re-solve): the game
// may be rebuilt, and querying an unsolved game panics the backend, so a
// navigation step still running stops before its next backend call.
let isUnmounted = false;

// Plays the action indices of `path` from the root, stopping at the first
// step that does not fit the tree, or once the results are closed.
const replayPath = async (path: number[]) => {
  for (let k = 0; k < path.length; ++k) {
    const spot = spots.value[k + 1];
    const action = path[k];
    if (
      !isReady ||
      props.isBusy ||
      spot?.type !== "player" ||
      !Number.isInteger(action) ||
      action < 0 ||
      action >= spot.actions.length
    ) {
      return;
    }
    await play(k + 1, action);
  }
};

// Opens `nodeLock.pendingNavPath` once the results are loaded and no
// navigation is running. `fromRoot`: go back to the root first.
const openPendingPath = async (fromRoot: boolean) => {
  if (!isReady || isOpeningPath) return;
  isOpeningPath = true;
  try {
    let path: number[] | null;
    while (
      isReady &&
      !props.isBusy &&
      (path = nodeLock.pendingNavPath) !== null
    ) {
      nodeLock.pendingNavPath = null;
      if (fromRoot) await selectSpot(1, true);
      await replayPath(path);
      fromRoot = true;
    }
  } finally {
    isOpeningPath = false;
  }
};

watch([() => nodeLock.pendingNavPath, () => props.isBusy], () => {
  if (nodeLock.pendingNavPath !== null && !props.isBusy) {
    openPendingPath(true);
  }
});

onUnmounted(() => {
  isReady = false;
  isUnmounted = true;
});

watch(isHandlerUpdated, async () => {
  if (!isHandlerUpdated.value) return;
  isReady = false;

  const l = config.board.length;
  const spot: SpotRoot = {
    type: "root",
    index: 0,
    player: l === 3 ? "flop" : l === 4 ? "turn" : "river",
    selectedIndex: -1,
    board: config.board,
    pot: config.startingPot,
    stack: config.effectiveStack,
  };
  spots.value = [spot];

  await selectSpot(1, true);
  emit("update:is-handler-updated", false);

  // e.g. return to the node the user was on before a locked re-solve
  isReady = true;
  await openPendingPath(false);
});

const selectSpot = async (
  spotIndex: number,
  needSplice: boolean,
  fromDeal = false
) => {
  if (
    isUnmounted ||
    props.isBusy ||
    (!needSplice &&
      ((spotIndex === selectedSpotIndex.value && !fromDeal) ||
        spotIndex === selectedChanceIndex.value ||
        (spots.value[spotIndex].type === "chance" &&
          isSelectedChanceSkipped.value &&
          spotIndex > selectedChanceIndex.value)))
  ) {
    return;
  }

  if (spotIndex === 0) {
    await selectSpot(1, true);
    return;
  }

  // start processing
  emit("update:is-busy", true);

  // avoid unnecessary update of refs
  selectedSpotIndexTmp = selectedSpotIndex.value;
  selectedChanceIndexTmp = selectedChanceIndex.value;

  // when from deal, update river dead cards and terminal equity
  if (fromDeal) {
    const findRiverIndex = spots.value
      .slice(selectedChanceIndexTmp + 3)
      .findIndex((spot) => spot.type === "chance");
    let riverIndex = -1;
    if (findRiverIndex !== -1) {
      riverIndex = findRiverIndex + selectedChanceIndexTmp + 3;
    }
    const riverSpot =
      riverIndex === -1 ? null : (spots.value[riverIndex] as SpotChance);
    selectedChanceIndexTmp = -1;

    if (riverSpot) {
      const history = spots.value
        .slice(1, riverIndex)
        .map((spot) => spot.selectedIndex);
      await invokes.gameApplyHistory(history);
      if (isUnmounted) return;
      const possibleCards = await invokes.gamePossibleCards();
      if (isUnmounted) return;
      for (let i = 0; i < 52; ++i) {
        const isDead = !(possibleCards & (1n << BigInt(i)));
        riverSpot.cards[i].isDead = isDead;
        if (riverSpot.selectedIndex === i && isDead) {
          riverSpot.cards[i].isSelected = false;
          riverSpot.selectedIndex = -1;
        }
      }
    }

    const riverSkipped = riverSpot?.selectedIndex === -1;
    const lastSpot = spots.value[spots.value.length - 1];

    if (
      !riverSkipped &&
      lastSpot.type === "terminal" &&
      lastSpot.equityOop !== 0 &&
      lastSpot.equityOop !== 1
    ) {
      const history = spots.value
        .slice(1, -1)
        .map((spot) => spot.selectedIndex);
      await invokes.gameApplyHistory(history);
      if (isUnmounted) return;
      const results = await invokes.gameGetResults();
      if (isUnmounted) return;
      if (!results.isEmpty) {
        lastSpot.equityOop = average(results.equity[0], results.normalizer[0]);
      } else {
        lastSpot.equityOop = -1;
      }
    }
  }

  // update indices of selected spot and selected chance
  if (!needSplice && spots.value[spotIndex].type === "chance") {
    selectedChanceIndexTmp = spotIndex;
    if (selectedSpotIndexTmp < spotIndex + 1) {
      selectedSpotIndexTmp = spotIndex + 1;
    }
  } else {
    selectedSpotIndexTmp = spotIndex;
    if (spotIndex <= selectedChanceIndexTmp) {
      selectedChanceIndexTmp = -1;
    } else if (selectedChanceIndexTmp === -1) {
      selectedChanceIndexTmp = spots.value
        .slice(0, spotIndex)
        .findIndex(
          (spot) => spot.type === "chance" && spot.selectedIndex === -1
        );
    }
  }

  let endIndex: number;
  if (selectedChanceIndexTmp === -1) {
    endIndex = selectedSpotIndexTmp;
  } else {
    endIndex = selectedChanceIndexTmp;
  }

  const history = spots.value
    .slice(1, endIndex)
    .map((spot) => spot.selectedIndex);

  // apply history
  await invokes.gameApplyHistory(history);
  if (isUnmounted) return;

  // obtain results
  results = await invokes.gameGetResults();
  if (isUnmounted) return;

  let append: number[] = [];
  if (selectedChanceIndexTmp !== -1) {
    append = spots.value
      .slice(selectedChanceIndexTmp, selectedSpotIndexTmp)
      .map((spot) => spot.selectedIndex);
  }

  // obtain actions after skipped chances
  const nextActions = await invokes.gameActionsAfter(append);
  if (isUnmounted) return;

  canChanceReports.value =
    selectedChanceIndexTmp !== -1 &&
    spots.value
      .slice(selectedChanceIndexTmp + 3, selectedSpotIndexTmp)
      .every((spot) => spot.type !== "chance") &&
    nextActions[0] !== "chance";

  // if possible, obtain chance reports
  if (canChanceReports.value) {
    let player: "oop" | "ip" | "terminal";
    let numActions: number;

    if (nextActions[0] === "terminal") {
      player = "terminal";
      numActions = 0;
    } else {
      player = append.length % 2 === 1 ? "oop" : "ip";
      numActions = nextActions.length;
    }

    chanceReports = await invokes.gameGetChanceReports(
      append,
      player,
      numActions
    );
    if (isUnmounted) return;
  } else {
    chanceReports = null;
  }

  // update total bet amounts
  totalBetAmount = await invokes.gameTotalBetAmount([]);
  if (isUnmounted) return;
  totalBetAmountAppended = await invokes.gameTotalBetAmount(append);
  if (isUnmounted) return;

  // if need to splice, splice spots
  if (needSplice) {
    if (nextActions[0] === "terminal") {
      spliceSpotsTerminal(spotIndex);
    } else if (nextActions[0] === "chance") {
      await spliceSpotsChance(spotIndex);
      if (isUnmounted) return;
    } else {
      spliceSpotsPlayer(spotIndex, nextActions);
    }
  }

  // update action rates if necessary
  const spot = spots.value[selectedSpotIndexTmp];
  if (spot.type === "player" && selectedChanceIndexTmp === -1) {
    const playerIndex = spot.player === "oop" ? 0 : 1;
    if (results.isEmpty & (1 << playerIndex)) {
      rates.value = null;
    } else {
      const n = props.cards[playerIndex].length;
      rates.value = Array.from({ length: spot.actions.length }, (_, i) => {
        if (!results) throw new Error("null results");
        const rates = results.strategy.slice(i * n, (i + 1) * n);
        return average(rates, results.normalizer[playerIndex]);
      });
    }
  } else {
    rates.value = null;
  }

  // update refs
  selectedSpotIndex.value = selectedSpotIndexTmp;
  selectedChanceIndex.value = selectedChanceIndexTmp;
  isDealing.value = false;

  // emit event
  emit(
    "trigger-update",
    selectedSpot.value,
    selectedChance.value,
    currentBoard.value,
    results,
    chanceReports,
    totalBetAmount,
    historyTo(selectedSpotIndex.value),
    pathLabelTo(selectedSpotIndex.value)
  );

  // scroll to selected spot
  await nextTick();
  if (navDiv.value) {
    const selectedChild = navDiv.value.children[selectedSpotIndex.value];
    if (selectedChild) {
      selectedChild.scrollIntoView({
        behavior: "smooth",
        inline: "center",
      });
    }
  }
};

const spliceSpotsTerminal = (spotIndex: number) => {
  if (!results) throw new Error("null results");

  const prevSpot = spots.value[spotIndex - 1] as SpotPlayer;
  const prevAction = prevSpot.actions[prevSpot.selectedIndex];

  const chanceIndex = selectedChanceIndexTmp;
  const chanceSkipped =
    chanceIndex !== -1 &&
    (spots.value[chanceIndex] as SpotChance).selectedIndex === -1;

  let equityOop;
  if (prevAction.name === "Fold") {
    equityOop = prevSpot.player === "oop" ? 0 : 1;
  } else if (chanceSkipped || results.isEmpty) {
    equityOop = -1;
  } else {
    equityOop = average(results.equity[0], results.normalizer[0]);
  }

  const betSum = totalBetAmountAppended[0] + totalBetAmountAppended[1];
  spots.value.splice(spotIndex, spots.value.length, {
    type: "terminal",
    index: spotIndex,
    player: "end",
    selectedIndex: -1,
    prevPlayer: prevSpot.player,
    equityOop,
    pot: config.startingPot + betSum,
  });
};

const spliceSpotsChance = async (spotIndex: number) => {
  type SpotTurn = SpotRoot | SpotChance;
  const prevSpot = spots.value[spotIndex - 1] as SpotPlayer;
  const turnSpot = spots.value
    .slice(0, spotIndex)
    .find((spot) => spot.player === "turn") as SpotTurn | undefined;

  let append: number[] = [];
  if (selectedChanceIndexTmp !== -1) {
    append = spots.value
      .slice(selectedChanceIndexTmp, spotIndex)
      .map((spot) => spot.selectedIndex);
  }

  let possibleCards = 0n;
  if (!(turnSpot?.type === "chance" && turnSpot.selectedIndex === -1)) {
    possibleCards = await invokes.gamePossibleCards();
    if (isUnmounted) return;
  }

  append.push(-1);
  const nextActions = await invokes.gameActionsAfter(append);
  if (isUnmounted) return;

  let numBetActions = nextActions.length;
  while (
    numBetActions > 0 &&
    nextActions[nextActions.length - numBetActions].split(":")[1] === "0"
  ) {
    --numBetActions;
  }

  if (selectedChanceIndexTmp === -1) {
    canChanceReports.value = true;
    const numActions = nextActions.length;
    chanceReports = await invokes.gameGetChanceReports(
      append,
      "oop",
      numActions
    );
  }

  spots.value.splice(
    spotIndex,
    spots.value.length,
    {
      type: "chance",
      index: spotIndex,
      player: turnSpot ? "river" : "turn",
      selectedIndex: -1,
      prevPlayer: prevSpot.player,
      cards: Array.from({ length: 52 }, (_, i) => ({
        card: i,
        isSelected: false,
        isDead: !(possibleCards & (1n << BigInt(i))),
      })),
      pot: config.startingPot + 2 * totalBetAmountAppended[0],
      stack: config.effectiveStack - totalBetAmountAppended[0],
    },
    {
      type: "player",
      index: spotIndex + 1,
      player: "oop",
      selectedIndex: -1,
      actions: nextActions.map((action, i) => {
        const [name, amount] = action.split(":");
        return {
          index: i,
          name,
          amount,
          rate: -1,
          isSelected: false,
          color: actionColor(name, i, nextActions.length, numBetActions),
        };
      }),
    }
  );

  ++selectedSpotIndexTmp;

  if (selectedChanceIndexTmp === -1) {
    selectedChanceIndexTmp = spotIndex;
  }
};

const spliceSpotsPlayer = (spotIndex: number, actions: string[]) => {
  const prevSpot = spots.value[spotIndex - 1];
  const player = prevSpot.player === "oop" ? "ip" : "oop";

  let numBetActions = actions.length;
  if (actions[0].split(":")[1] === "0") --numBetActions;
  if (actions[1]?.split(":")[1] === "0") --numBetActions;

  spots.value.splice(spotIndex, spots.value.length, {
    type: "player",
    index: spotIndex,
    player,
    selectedIndex: -1,
    actions: actions.map((action, i) => {
      const [name, amount] = action.split(":");
      return {
        index: i,
        name,
        amount,
        isSelected: false,
        color: actionColor(name, i, actions.length, numBetActions),
      };
    }),
  });
};

const play = async (spotIndex: number, actionIndex: number) => {
  // do not change the selection while another navigation is running
  if (props.isBusy) return;

  const spot = spots.value[spotIndex] as SpotPlayer;

  if (spot.selectedIndex !== -1) {
    spot.actions[spot.selectedIndex].isSelected = false;
  }
  spot.actions[actionIndex].isSelected = true;
  spot.selectedIndex = actionIndex;

  await selectSpot(spotIndex + 1, true);
};

const deal = async (card: number) => {
  if (props.isBusy) return;

  const spot = selectedChance.value;
  if (!spot) throw new Error("null spot");

  isDealing.value = true;

  if (spot.selectedIndex !== -1) {
    spot.cards[spot.selectedIndex].isSelected = false;
  }
  spot.cards[card].isSelected = true;
  spot.selectedIndex = card;

  await selectSpot(selectedSpotIndex.value, false, true);
};

const dealArrow = async (
  spot: SpotChance,
  rankDir: number,
  suitDir: number
) => {
  if (props.isBusy) return;

  const offset = rankDir ? 4 * rankDir : suitDir;
  let card = spot.selectedIndex + offset;

  for (; 0 <= card && card < 52; card += offset) {
    if (!spot.cards[card].isDead) break;
  }

  if (card < 0 || 52 <= card) {
    throw new Error("invalid card");
  }

  isDealing.value = true;

  spot.cards[spot.selectedIndex].isSelected = false;
  spot.cards[card].isSelected = true;
  spot.selectedIndex = card;

  const selectedChanceIndexBak = selectedChanceIndex.value;
  selectedChanceIndex.value = spot.index;

  await selectSpot(selectedSpotIndex.value, false, true);

  if (
    selectedChanceIndex.value === -1 &&
    selectedChanceIndexBak !== spot.index
  ) {
    selectedChanceIndex.value = selectedChanceIndexBak;
  }
};

const isCardAvailable = (
  spot: SpotChance,
  rankDir: number,
  suitDir: number
) => {
  let card = spot.selectedIndex;

  if (rankDir) {
    card += 4 * rankDir;
    for (; 0 <= card && card < 52; card += 4 * rankDir) {
      if (!spot.cards[card].isDead) return true;
    }
  } else {
    const rank = card >>> 2;
    card += suitDir;
    for (; card >>> 2 === rank; card += suitDir) {
      if (!spot.cards[card].isDead) return true;
    }
  }

  return false;
};

watch(dealtCard, async (card) => {
  if (card === -1) return;
  await deal(card);
});

const spotCards = (spot: SpotRoot | SpotChance) => {
  if (spot.type === "root") {
    return spot.board.map((card) => cardText(card));
  } else if (spot.selectedIndex === -1) {
    return [{ rank: "?", suit: "", colorClass: "text-black" }];
  } else {
    return [cardText(spot.selectedIndex)];
  }
};
</script>
