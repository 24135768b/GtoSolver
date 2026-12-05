<template>
  <div class="flex my-1 items-center">
    Number of threads:
    <input
      v-model="numThreads"
      type="number"
      :class="
        'w-20 ml-2 px-2 py-1 rounded-lg text-sm text-center ' +
        (numThreads < 1 || numThreads > 64 || numThreads % 1 !== 0
          ? 'input-error'
          : '')
      "
      min="1"
      max="64"
    />
    <button
      class="ml-3 button-base button-blue"
      :disabled="isTreeBuilding || store.isSolverRunning || store.isFinalizing"
      @click="buildTree"
    >
      Build New Tree
    </button>
  </div>

  <div class="my-1">Status: {{ treeStatus }}</div>

  <div v-if="treeNotice" class="my-1 text-orange-500">{{ treeNotice }}</div>

  <div v-if="lockNotice" class="my-1 text-orange-500 font-semibold">
    Re-solve with locks: {{ lockNotice }}
  </div>

  <div v-if="isTreeBuilt" class="mt-3">
    <div>
      Precision mode:
      <Tippy
        class="inline-block cursor-help"
        max-width="500px"
        placement="bottom"
        trigger="mouseenter click"
        :delay="[200, 0]"
        :interactive="true"
      >
        <QuestionMarkCircleIcon class="w-5 h-5 text-gray-600" />
        <template #content>
          <div class="px-1 py-0.5 text-justify">
            Precision mode mainly affects memory usage, but it also has several
            other effects.
            <ul class="pl-6 list-disc">
              <li class="mt-1">
                Memory efficiency: 16-bit integer > 32-bit FP. The 16-bit
                integer mode uses only about half the memory of the 32-bit FP
                mode.
              </li>
              <li class="mt-1">
                Performance: Depends on the environment. The 32-bit FP mode
                requires fewer execution instructions than the 16-bit integer
                mode. However, memory reads and writes can become a bottleneck
                in highly multithreaded environments, and in such situations the
                16-bit integer mode may provide better performance.
              </li>
              <li class="mt-1">
                Significant digits: 32-bit FP (about 7 digits) > 16-bit integer
                (about 4 digits). The 16-bit integer mode is not suitable for
                satisfying an exploitability target of less than 0.1%.
              </li>
            </ul>
          </div>
        </template>
      </Tippy>
    </div>
    <div class="mt-1 ml-2">
      <label :class="{ 'cursor-pointer': !store.hasSolverRun }">
        <input
          v-model="isCompressionEnabled"
          class="mr-2 cursor-pointer disabled:cursor-default"
          type="radio"
          name="compression"
          :value="false"
          :disabled="store.hasSolverRun"
        />
        <span class="inline-block w-[6.75rem] ml-1">32-bit FP:</span>
        needs
        {{
          memoryUsageRaw >= 1023.5 * 1024 * 1024
            ? (memoryUsageRaw / (1024 * 1024 * 1024)).toFixed(2) + "GB"
            : (memoryUsageRaw / (1024 * 1024)).toFixed(0) + "MB"
        }}
        RAM
        {{ memoryUsageRaw > maxMemoryUsage ? "(out of memory)" : "" }}
      </label>
    </div>
    <div class="ml-2">
      <label :class="{ 'cursor-pointer': !store.hasSolverRun }">
        <input
          v-model="isCompressionEnabled"
          class="mr-2 cursor-pointer disabled:cursor-default"
          type="radio"
          name="compression"
          :value="true"
          :disabled="store.hasSolverRun"
        />
        <span class="inline-block w-[6.75rem] ml-1">16-bit integer:</span>
        needs
        {{
          memoryUsageRawCompressed >= 1023.5 * 1024 * 1024
            ? (memoryUsageRawCompressed / (1024 * 1024 * 1024)).toFixed(2) +
              "GB"
            : (memoryUsageRawCompressed / (1024 * 1024)).toFixed(0) + "MB"
        }}
        RAM
        {{ memoryUsageRawCompressed > maxMemoryUsage ? "(out of memory)" : "" }}
      </label>
    </div>
    <div
      v-if="store.isBunchingEnabled && store.bunchingFlop.length > 0"
      class="mt-1.5"
    >
      Additional RAM usage for bunching effect:
      {{
        memoryUsageBunching >= 1023.5 * 1024 * 1024
          ? (memoryUsageBunching / (1024 * 1024 * 1024)).toFixed(2) + "GB"
          : (memoryUsageBunching / (1024 * 1024)).toFixed(0) + "MB"
      }}
    </div>
    <div
      v-if="memoryUsage > maxMemoryUsage && osName !== 'macos'"
      class="mt-1.5"
    >
      Available RAM:
      {{ (availableMemory / (1024 * 1024 * 1024)).toFixed(2) }}GB /
      {{ (totalMemory / (1024 * 1024 * 1024)).toFixed() }}GB total
    </div>
    <div
      v-if="memoryUsage > maxMemoryUsage && osName === 'macos'"
      class="mt-1.5"
    >
      RAM limit: {{ (maxMemoryUsage / (1024 * 1024 * 1024)).toFixed(1) }}GB (=
      70% * {{ (totalMemory / (1024 * 1024 * 1024)).toFixed() }}GB total)
    </div>

    <div class="mt-4">
      Target exploitability:
      <Tippy
        class="inline-block cursor-help"
        max-width="500px"
        placement="bottom"
        trigger="mouseenter click"
        :delay="[200, 0]"
        :interactive="true"
      >
        <QuestionMarkCircleIcon class="w-5 h-5 text-gray-600" />
        <template #content>
          <div class="px-1 py-0.5 text-justify">
            <div>
              Specifies the acceptable distance to the Nash equilibrium. A lower
              value gives more accurate results, but also requires more
              computation time.
            </div>
            <div class="mt-3">
              <span class="underline">A more detailed description:</span>
              When a Nash equilibrium solution is obtained, the strategies of
              both players become MESs (Maximally Exploitative Strategies) to
              each other. Using this property, we define the distance to the
              Nash equilibrium of the obtained strategy as follows:
            </div>
            <div class="my-1 text-center">
              Distance = (Opponent's MES EV) - (Opponent's obtained EV).
            </div>
            <div>
              This distance is always non-negative and is zero if and only if
              the obtained strategy is a part of a particular Nash equilibrium.
              Exploitability is defined as the average distance of both players.
            </div>
          </div>
        </template>
      </Tippy>
      <input
        v-model="targetExploitability"
        type="number"
        :class="
          'w-20 ml-3 px-2 py-1 rounded-lg text-sm text-center ' +
          (targetExploitability <= 0 ? 'input-error' : '')
        "
        :disabled="store.hasSolverRun && !store.isSolverPaused"
        min="0"
        step="0.05"
      />
      %
    </div>

    <div class="mt-1">
      Maximum number of iterations:
      <input
        v-model="maxIterations"
        type="number"
        :class="
          'w-[5.5rem] ml-2 px-2 py-1 rounded-lg text-sm text-center ' +
          (maxIterations < 0 ||
          maxIterations % 1 !== 0 ||
          maxIterations > 100000
            ? 'input-error'
            : '')
        "
        :disabled="store.hasSolverRun && !store.isSolverPaused"
        min="0"
        max="100000"
      />
    </div>

    <div
      v-if="!areFlopMatching && !store.hasSolverRun"
      class="mt-2 text-red-500 font-semibold"
    >
      Error: The input flop and the bunching data do not match.
    </div>

    <div
      v-if="
        store.isBunchingEnabled &&
        store.bunchingFlop.length === 0 &&
        !store.hasSolverRun
      "
      class="mt-2 text-orange-500 font-semibold"
    >
      Warning: Bunching effect is disabled because the data is not ready.
    </div>

    <div class="flex mt-6 gap-3">
      <button
        class="button-base button-blue"
        :disabled="
          store.hasSolverRun ||
          store.isBunchingRunning ||
          store.isReportRunning ||
          memoryUsageSelected > maxMemoryUsage ||
          !areFlopMatching ||
          numThreads < 1 ||
          numThreads > 64 ||
          numThreads % 1 !== 0 ||
          targetExploitability <= 0 ||
          maxIterations < 0 ||
          maxIterations % 1 !== 0 ||
          maxIterations > 100000
        "
        @click="runSolver()"
      >
        Run Solver
      </button>
      <button
        class="button-base button-red"
        :disabled="!store.isSolverRunning"
        @click="() => (terminateFlag = true)"
      >
        Stop
      </button>
      <button
        v-if="!store.isSolverPaused"
        class="button-base button-green"
        :disabled="!store.isSolverRunning"
        @click="() => (pauseFlag = true)"
      >
        Pause
      </button>
      <button
        v-else
        class="button-base button-green"
        :disabled="
          store.isBunchingRunning ||
          store.isReportRunning ||
          numThreads < 1 ||
          numThreads > 64 ||
          numThreads % 1 !== 0 ||
          targetExploitability <= 0 ||
          maxIterations < 0 ||
          maxIterations % 1 !== 0 ||
          maxIterations > 100000
        "
        @click="resumeSolver"
      >
        Resume
      </button>
    </div>

    <div
      v-if="memoryUsage > maxMemoryUsage && !store.hasSolverRun"
      class="mt-6"
    >
      <button
        class="button-base button-red"
        @click="maxMemoryUsage = Number.POSITIVE_INFINITY"
      >
        Ignore RAM Limit (not recommended)
      </button>
    </div>

    <div v-if="store.hasSolverRun" class="mt-6">
      <div v-if="lockedSolveText" class="mb-1 font-semibold text-amber-600">
        {{ lockedSolveText }}
      </div>
      <div class="flex items-center">
        <span
          v-if="store.isSolverRunning || store.isFinalizing"
          class="spinner inline-block mr-3"
        ></span>
        {{
          store.isSolverRunning
            ? "Solver running..."
            : store.isFinalizing
            ? "Finalizing..."
            : store.isSolverPaused
            ? "Solver paused."
            : store.isSolverError
            ? solverErrorText
            : "Solver finished."
        }}
      </div>
      {{ iterationText }}
      <br />
      {{ exploitabilityText }}
      <br />
      {{ timeText }}
    </div>
  </div>
</template>

<script setup lang="ts">
import { computed, nextTick, ref, watch } from "vue";
import {
  useStore,
  useConfigStore,
  useTmpConfigStore,
  useSavedConfigStore,
  saveConfigTmp,
  saveConfig,
} from "../store";
import {
  MAX_AMOUNT,
  ROOT_LINE_STRING,
  INVALID_LINE_STRING,
  readableLineString,
} from "../utils";
import {
  useNodeLockStore,
  captureSpot,
  copySpotConfig,
  gameInitArgs,
} from "../node-lock";
import { NodeLockInput } from "../result-types";
import * as invokes from "../invokes";

import { Tippy } from "vue-tippy";
import { QuestionMarkCircleIcon } from "@heroicons/vue/20/solid";

const checkConfig = (
  config: ReturnType<typeof useConfigStore>
): string | null => {
  if (config.board.length < 3) {
    return "Board must consist of at least three cards";
  }

  if (config.startingPot <= 0) {
    return "Starting pot must be positive";
  }

  if (config.startingPot > MAX_AMOUNT) {
    return "Starting pot is too large";
  }

  if (config.startingPot % 1 !== 0) {
    return "Starting pot must be an integer";
  }

  if (config.effectiveStack <= 0) {
    return "Effective stack must be positive";
  }

  if (config.effectiveStack > MAX_AMOUNT) {
    return "Effective stack is too large";
  }

  if (config.effectiveStack % 1 !== 0) {
    return "Effective stack is be an integer";
  }

  const betConfig = [
    { s: config.oopFlopBetSanitized, kind: "OOP flop bet" },
    { s: config.oopFlopRaiseSanitized, kind: "OOP flop raise" },
    { s: config.oopTurnBetSanitized, kind: "OOP turn bet" },
    { s: config.oopTurnRaiseSanitized, kind: "OOP turn raise" },
    { s: config.oopRiverBetSanitized, kind: "OOP river bet" },
    { s: config.oopRiverRaiseSanitized, kind: "OOP river raise" },
    { s: config.ipFlopBetSanitized, kind: "IP flop bet" },
    { s: config.ipFlopRaiseSanitized, kind: "IP flop raise" },
    { s: config.ipTurnBetSanitized, kind: "IP turn bet" },
    { s: config.ipTurnRaiseSanitized, kind: "IP turn raise" },
    { s: config.ipRiverBetSanitized, kind: "IP river bet" },
    { s: config.ipRiverRaiseSanitized, kind: "IP river raise" },
  ];

  for (const { s, kind } of betConfig) {
    if (!s.valid) {
      return `${kind}: ${s.s}`;
    }
  }

  if (config.donkOption) {
    if (!config.oopTurnDonkSanitized.valid) {
      return `OOP turn donk: ${config.oopTurnDonkSanitized.s}`;
    }
    if (!config.oopRiverDonkSanitized.valid) {
      return `OOP river donk: ${config.oopRiverDonkSanitized.s}`;
    }
  }

  if (config.addAllInThreshold < 0) {
    return "Invalid add all-in threshold";
  }

  if (config.forceAllInThreshold < 0) {
    return "Invalid force all-in threshold";
  }

  if (config.mergingThreshold < 0) {
    return "Invalid merging threshold";
  }

  if (
    config.expectedBoardLength > 0 &&
    config.board.length !== config.expectedBoardLength
  ) {
    return `Invalid board (expected ${config.expectedBoardLength} cards)`;
  }

  const addedLinesArray =
    config.addedLines === ""
      ? []
      : config.addedLines.split(",").map(readableLineString);

  const removedLinesArray =
    config.removedLines === ""
      ? []
      : config.removedLines.split(",").map(readableLineString);

  if (
    addedLinesArray.includes(ROOT_LINE_STRING) ||
    addedLinesArray.includes(INVALID_LINE_STRING) ||
    removedLinesArray.includes(ROOT_LINE_STRING) ||
    removedLinesArray.includes(INVALID_LINE_STRING)
  ) {
    return "Invalid line found (loaded broken configurations?)";
  }

  if (
    ![0, 3, 4, 5].includes(config.expectedBoardLength) ||
    (config.expectedBoardLength === 0 &&
      (addedLinesArray.length > 0 || removedLinesArray.length > 0)) ||
    (config.expectedBoardLength > 0 &&
      addedLinesArray.length === 0 &&
      removedLinesArray.length === 0)
  ) {
    return "Invalid configurations (loaded broken configurations?)";
  }

  return null;
};

const store = useStore();
const config = useConfigStore();
const tmpConfig = useTmpConfigStore();
const savedConfig = useSavedConfigStore();
const nodeLock = useNodeLockStore();

const numThreads = ref(navigator.hardwareConcurrency || 1);
const targetExploitability = ref(0.3);
const maxIterations = ref(1000);

const isTreeBuilding = ref(false);
const isTreeBuilt = ref(false);
const treeStatus = ref("Module not loaded");
const memoryUsageRaw = ref(0);
const memoryUsageRawCompressed = ref(0);
const memoryUsageBunching = ref(0);
const osName = ref<Awaited<ReturnType<typeof invokes.osName>> | null>(null);
const maxMemoryUsage = ref(0);
const availableMemory = ref(0);
const totalMemory = ref(0);
const isCompressionEnabled = ref(false);
const solverErrorText = ref("");
const terminateFlag = ref(false);
const pauseFlag = ref(false);
const currentIteration = ref(-1);
const exploitability = ref(Number.POSITIVE_INFINITY);
const elapsedTimeMs = ref(-1);

// The current run is a locked re-solve (kept across pause / resume).
const isLockedRun = ref(false);
const lockedKeys = ref<string[]>([]);
const lockNotice = ref("");
// Set when Build New Tree cleared the node locks (a different spot).
const treeNotice = ref("");
let lockedReturnPath: number[] = [];

let startTime = 0;
let exploitabilityUpdated = false;

const memoryUsage = computed(() => {
  if (store.isBunchingEnabled && store.bunchingFlop.length > 0) {
    return memoryUsageRaw.value + memoryUsageBunching.value;
  } else {
    return memoryUsageRaw.value;
  }
});

const memoryUsageCompressed = computed(() => {
  if (store.isBunchingEnabled && store.bunchingFlop.length > 0) {
    return memoryUsageRawCompressed.value + memoryUsageBunching.value;
  } else {
    return memoryUsageRawCompressed.value;
  }
});

const memoryUsageSelected = computed(() => {
  if (isCompressionEnabled.value) {
    return memoryUsageCompressed.value;
  } else {
    return memoryUsage.value;
  }
});

const areFlopMatching = computed(() => {
  const flop = savedConfig.board.slice(0, 3);
  const bunchingFlop = store.bunchingFlop;
  return (
    !store.isBunchingEnabled ||
    bunchingFlop.length === 0 ||
    (flop[0] === bunchingFlop[0] &&
      flop[1] === bunchingFlop[1] &&
      flop[2] === bunchingFlop[2])
  );
});

// Same checks as the Run button; a locked re-solve does not go through it.
const settingsError = computed(() => {
  const threads = numThreads.value;
  if (threads < 1 || threads > 64 || threads % 1 !== 0) {
    return "Invalid number of threads";
  }
  if (!(targetExploitability.value > 0)) {
    return "Invalid target exploitability";
  }
  const iterations = maxIterations.value;
  if (iterations < 0 || iterations % 1 !== 0 || iterations > 100000) {
    return "Invalid maximum number of iterations";
  }
  return null;
});

const lockedSolveText = computed(() => {
  const count = isLockedRun.value
    ? lockedKeys.value.length
    : nodeLock.isLockedSolve
    ? nodeLock.appliedKeys.length
    : -1;
  if (count === -1) return "";
  return `Locked solve: ${count} node ${count === 1 ? "lock" : "locks"}`;
});

const iterationText = computed(() => {
  if (store.isSolverError && currentIteration.value < 0) {
    return ""; // the error describes the setup step that failed
  } else if (currentIteration.value === -1) {
    return "Allocating memory...";
  } else if (currentIteration.value === -2) {
    return "Collecting bunching data...";
  } else if (currentIteration.value === -3) {
    return "Applying node locks...";
  } else if (currentIteration.value === -4) {
    return "Rebuilding the tree...";
  } else {
    return `Iteration: ${currentIteration.value}`;
  }
});

const exploitabilityText = computed(() => {
  if (!Number.isFinite(exploitability.value)) {
    return "";
  } else {
    const valueText = exploitability.value.toFixed(2);
    const percent = (exploitability.value * 100) / savedConfig.startingPot;
    const percentText = `${percent.toFixed(2)}%`;
    return `Exploitability: ${valueText} (${percentText})`;
  }
});

const timeText = computed(() => {
  if (elapsedTimeMs.value === -1 || !store.isSolverFinished) {
    return "";
  } else {
    return `Time: ${(elapsedTimeMs.value / 1000).toFixed(2)}s`;
  }
});

const errorText = (e: unknown) => (e instanceof Error ? e.message : String(e));

const buildTree = async () => {
  isTreeBuilt.value = false;
  isLockedRun.value = false;
  lockNotice.value = "";
  treeNotice.value = "";

  const configError = checkConfig(config);
  if (configError !== null) {
    treeStatus.value = `Error: ${configError}`;
    return;
  }

  saveConfigTmp();
  isTreeBuilding.value = true;
  treeStatus.value = "Building tree...";

  // The old game is replaced (or left unusable if the build fails), so close
  // its results before calling the backend.
  store.isSolverRunning = false;
  store.isSolverPaused = false;
  store.isSolverFinished = false;
  store.isSolverError = false;

  try {
    const spotConfig = copySpotConfig(tmpConfig);
    const spot = await captureSpot(spotConfig);
    const errorString = await invokes.gameInit(...gameInitArgs(spotConfig));

    if (errorString) {
      isTreeBuilding.value = false;
      treeStatus.value = "Error: " + errorString;
      return;
    }

    saveConfig();
    const hadLocks = nodeLock.locks.length > 0;
    nodeLock.onTreeBuilt(spot);
    if (hadLocks && nodeLock.locks.length === 0) {
      treeNotice.value = nodeLock.message;
    }

    [memoryUsageRaw.value, memoryUsageRawCompressed.value] =
      await invokes.gameMemoryUsage();
    memoryUsageBunching.value = await invokes.gameMemoryUsageBunching();

    osName.value = await invokes.osName();
    [availableMemory.value, totalMemory.value] = await invokes.memory();
  } catch (e) {
    isTreeBuilding.value = false;
    treeStatus.value = "Error: " + errorText(e);
    return;
  }

  if (osName.value === "macos") {
    // available memory is not useful on macOS
    maxMemoryUsage.value = totalMemory.value * 0.7;
  } else {
    maxMemoryUsage.value = availableMemory.value;
  }

  if (
    memoryUsage.value > maxMemoryUsage.value &&
    memoryUsageCompressed.value <= maxMemoryUsage.value
  ) {
    isCompressionEnabled.value = true;
  }

  isTreeBuilding.value = false;
  isTreeBuilt.value = true;
  treeStatus.value = "Successfully built tree";
};

// Clears the progress of the previous run and starts the clock.
const resetProgress = () => {
  terminateFlag.value = false;
  pauseFlag.value = false;
  currentIteration.value = -1;
  exploitability.value = Number.POSITIVE_INFINITY;
  elapsedTimeMs.value = -1;
  startTime = performance.now();
};

const setSolverError = (message: string) => {
  solverErrorText.value = "Error: " + message;
  store.isSolverRunning = false;
  store.isSolverPaused = false;
  store.isFinalizing = false;
  store.isSolverError = true;
  isLockedRun.value = false;
};

// The Run button calls runSolver(). Only runLockedSolve passes `locks`, and
// it takes `bunching` from the solved spot instead of the live settings.
const runSolver = async (
  locks: NodeLockInput[] | null = null,
  bunching = store.isBunchingEnabled && store.bunchingFlop.length > 0
) => {
  if (!locks) {
    // a normal Run never applies locks and becomes the new baseline
    isLockedRun.value = false;
    lockNotice.value = "";
    resetProgress();

    // the baseline spot must say whether (and which) bunching was applied
    const built = nodeLock.builtSpot;
    const bunchingId = bunching ? store.bunchingId : null;
    if (
      built &&
      (built.bunching !== bunching || built.bunchingId !== bunchingId)
    ) {
      nodeLock.builtSpot = { ...built, bunching, bunchingId };
    }
  }

  currentIteration.value = -1;
  store.isSolverRunning = true;

  try {
    await invokes.setNumThreads(numThreads.value);
    await invokes.gameAllocateMemory(isCompressionEnabled.value);

    if (bunching) {
      currentIteration.value = -2;
      const errorString = await invokes.gameSetBunching();
      if (errorString) {
        setSolverError(errorString);
        return;
      }
    }

    if (locks) {
      currentIteration.value = -3;
      const errorString = await invokes.gameApplyNodeLocks(locks);
      if (errorString) {
        setSolverError(errorString);
        return;
      }
    }

    currentIteration.value = 0;
    exploitability.value = Math.max(await invokes.gameExploitability(), 0);
    exploitabilityUpdated = true;
  } catch (e) {
    setSolverError(errorText(e));
    return;
  }

  await resumeSolver();
};

const resumeSolver = async () => {
  store.isSolverRunning = true;
  store.isSolverPaused = false;

  try {
    if (startTime === 0) {
      startTime = performance.now();
      await invokes.setNumThreads(numThreads.value);
    }

    // savedConfig is the spot being solved (also for a locked re-solve)
    const target = (savedConfig.startingPot * targetExploitability.value) / 100;

    while (
      !terminateFlag.value &&
      currentIteration.value < maxIterations.value &&
      exploitability.value > target
    ) {
      if (pauseFlag.value) {
        const end = performance.now();
        elapsedTimeMs.value += end - startTime;
        startTime = 0;
        pauseFlag.value = false;
        store.isSolverRunning = false;
        store.isSolverPaused = true;
        return;
      }

      await invokes.gameSolveStep(currentIteration.value);
      ++currentIteration.value;
      exploitabilityUpdated = false;

      if (currentIteration.value % 10 === 0) {
        exploitability.value = Math.max(await invokes.gameExploitability(), 0);
        exploitabilityUpdated = true;
      }
    }

    if (!exploitabilityUpdated) {
      exploitability.value = Math.max(await invokes.gameExploitability(), 0);
    }

    store.isSolverRunning = false;
    store.isFinalizing = true;

    await invokes.gameFinalize();
  } catch (e) {
    setSolverError(errorText(e));
    return;
  }

  const summary = await invokes.gameRootSummary().catch(() => null);
  const wasLocked = isLockedRun.value;
  if (wasLocked) {
    nodeLock.onLockedSolveFinished(summary, lockedKeys.value);
    nodeLock.pendingNavPath = lockedReturnPath;
  } else {
    nodeLock.onUnlockedSolveFinished(summary);
  }
  isLockedRun.value = false;

  store.isFinalizing = false;
  store.isSolverFinished = true;
  if (wasLocked) store.navView = "results";

  const end = performance.now();
  elapsedTimeMs.value += end - startTime;
};

/* Node locking */

// Rebuilds the spot of the last unlocked solve, applies every lock and solves
// it with the current settings, then returns to the results at `returnPath`.
const runLockedSolve = async (returnPath: number[]) => {
  const refuse = (reason: string) => {
    nodeLock.message = reason;
    lockNotice.value = reason;
  };

  if (
    store.isSolverRunning ||
    store.isSolverPaused ||
    store.isFinalizing ||
    isTreeBuilding.value ||
    store.isBunchingRunning ||
    store.isReportRunning
  ) {
    refuse(
      "Wait for the running solve, tree build, bunching precomputation or report to finish."
    );
    return;
  }

  const solvedSpot = nodeLock.solvedSpot;
  if (!solvedSpot) {
    refuse("Run a normal solve of this spot first.");
    return;
  }
  if (nodeLock.locks.length === 0) {
    refuse("Add a node lock first.");
    return;
  }
  if (settingsError.value) {
    refuse(`${settingsError.value} on the Run Solver page.`);
    return;
  }

  const bunching = solvedSpot.bunching;
  const isBunchingReady =
    store.isBunchingEnabled && store.bunchingFlop.length > 0;
  if (bunching && !isBunchingReady) {
    refuse(
      "The last solve used bunching, but it is now off or has no data. Turn it back on, or run a normal solve first."
    );
    return;
  }
  if (bunching && solvedSpot.bunchingId !== store.bunchingId) {
    refuse(
      "Bunching data changed since the last solve. Run a normal solve first."
    );
    return;
  }

  const spotConfig = copySpotConfig(solvedSpot.config);
  lockedKeys.value = [...nodeLock.lockKeys];
  const locks = nodeLock.inputs();
  lockedReturnPath = [...returnPath];
  nodeLock.onLockedSolveStarted();
  lockNotice.value = "";
  treeNotice.value = "";

  // Close the results first: no results query may reach the unsolved game.
  store.isSolverFinished = false;
  store.isSolverPaused = false;
  store.isSolverError = false;
  store.isSolverRunning = true;
  isLockedRun.value = true;
  isTreeBuilt.value = true;
  resetProgress();
  currentIteration.value = -4;
  await nextTick();

  try {
    const errorString = await invokes.gameInit(...gameInitArgs(spotConfig));
    if (errorString) {
      setSolverError(errorString);
      return;
    }
  } catch (e) {
    setSolverError(errorText(e));
    return;
  }

  savedConfig.$patch(spotConfig);

  await runSolver(locks, bunching);
};

watch(
  () => nodeLock.resolveRequest,
  (request) => {
    if (!request) return;
    nodeLock.resolveRequest = null;
    runLockedSolve(request.returnPath);
  }
);
</script>
