// Persists the current working inputs (OOP/IP ranges, board, tree settings)
// in localStorage so they survive an app restart. Saved configurations in the
// Dexie DB are separate and unaffected.

import { watch } from "vue";
import { useConfigStore, useStore } from "./store";
import { loadNodeLockState, startNodeLockPersistence } from "./node-lock";
import * as invokes from "./invokes";

const STORAGE_KEY = "session-v1";
const PLAYERS = [0, 1];
const SAVE_DELAY_MS = 500;

type SessionData = {
  config?: Record<string, unknown>;
  ranges?: string[];
};

const readSession = (): SessionData | null => {
  try {
    const raw = localStorage.getItem(STORAGE_KEY);
    return raw ? (JSON.parse(raw) as SessionData) : null;
  } catch {
    return null;
  }
};

const restore = async (data: SessionData) => {
  const store = useStore();
  const config = useConfigStore();

  if (data.config) {
    // only take keys that still exist in the store, with matching types
    const defaults = config.$state as unknown as Record<string, unknown>;
    const patch: Record<string, unknown> = {};
    for (const [key, value] of Object.entries(data.config)) {
      if (!(key in defaults)) continue;
      const def = defaults[key];
      if (
        Array.isArray(def) ? Array.isArray(value) : typeof def === typeof value
      ) {
        patch[key] = value;
      }
    }
    config.$patch(patch);
  }

  for (const player of PLAYERS) {
    const text = data.ranges?.[player];
    if (!text) continue;
    const error = await invokes.rangeFromString(player, text);
    if (error) continue;
    const weights = await invokes.rangeGetWeights(player);
    for (let i = 0; i < 13 * 13; ++i) {
      store.ranges[player][i] = weights[i] * 100;
    }
  }
};

const save = async () => {
  const store = useStore();
  const config = useConfigStore();
  const ranges: string[] = [];
  for (const player of PLAYERS) {
    const hasCombos = store.ranges[player].some((w) => w > 0);
    ranges[player] = hasCombos ? await invokes.rangeToString(player) : "";
  }
  try {
    localStorage.setItem(
      STORAGE_KEY,
      JSON.stringify({ config: config.$state, ranges })
    );
  } catch {
    // storage full or unavailable: nothing useful to do
  }
};

export const initSession = async () => {
  const store = useStore();
  const config = useConfigStore();

  // node locks need no backend; load them first so nothing can save over them
  loadNodeLockState();

  const data = readSession();
  if (data) {
    try {
      await restore(data);
    } catch {
      // backend not reachable (e.g. plain `npm run dev`): keep defaults
    }
  }

  // start saving only after the restore, so defaults never overwrite it
  let timer: ReturnType<typeof setTimeout> | undefined;
  const scheduleSave = () => {
    clearTimeout(timer);
    timer = setTimeout(() => {
      save().catch(() => undefined);
    }, SAVE_DELAY_MS);
  };

  config.$subscribe(scheduleSave);
  watch(
    () => PLAYERS.map((p) => store.ranges[p].join(",")).join("|"),
    scheduleSave
  );
  window.addEventListener("beforeunload", () => {
    clearTimeout(timer);
    save().catch(() => undefined);
  });

  startNodeLockPersistence();
};
