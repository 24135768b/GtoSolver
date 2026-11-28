// Convert GTO Nexus's bundled preflop range files into one compact JSON that the
// app fetches at runtime (public/preflop_ranges.json).
//
// Source layout: <SRC>/<gametype>/<stack>/<villain>/[<hero>/]<SPOT>.txt
//   IMPORTANT: for a facing spot the path is <villain>/<hero>/<SPOT> — the HERO
//   (whose range the file holds) is the SECOND position token; the first token is
//   the other player (the aggressor at that node). Verified against the data:
//   e.g. BB never has an RFI, yet appears as the first token in FACING3B files, so
//   it cannot be the hero there. (RFI files are single-token: <hero>/RFI.)
//
//   each .txt = JSON array of 169 { type, Allin, Raise, Call, Fold, Range } (freqs 0-100)
//
// Output shape:
// { "generatedFrom": "...", "gametypes": {
//     "6max": { "label": "6-max Cash", "stacks": {
//       "100bb": { "spots": [
//         { "id":"CO/BTN/FACING3B", "pos":"BTN", "vs":"CO", "facing":"FACING3B",
//           "label":"BTN — open vs CO 3-bet",
//           "hands": { "AA":[raise,call,allin,range], ... } },  // fold = 100-raise-call-allin
//       ] } } } } }
//
// Usage: node tools/convert_preflop_ranges.mjs ["C:\\Program Files\\GTO Nexus\\preflop_ranges_viewer"]

import fs from "node:fs";
import path from "node:path";

const SRC =
  process.argv[2] || "C:\\Program Files\\GTO Nexus\\preflop_ranges_viewer";
const OUT = path.resolve(process.cwd(), "public", "preflop_ranges.json");

const GAMETYPE_LABELS = {
  "6max": "6-max Cash",
  "9max": "9-max Cash",
  HU: "Heads-Up",
  "6max_mtt": "6-max MTT",
};
const POS_ORDER = ["UTG", "UTG1", "UTG2", "LJ", "HJ", "CO", "BTN", "SB", "BB"];
const FACING_ORDER = [
  "RFI",
  "FACINGRFI",
  "FACING3B",
  "FACING4B",
  "FACING5B",
  "FACING6B",
];

// Hero-centric label. hero = whose range this is; vs = the other player.
// Action line by node (hero's own prior action -> what they now face):
function spotLabel(facing, hero, vs) {
  switch (facing) {
    case "RFI":
      return `${hero} — open (RFI)`;
    case "FACINGRFI":
      return `${hero} — defend vs ${vs} open`;
    case "FACING3B":
      return `${hero} — open vs ${vs} 3-bet`;
    case "FACING4B":
      return `${hero} — 3-bet vs ${vs} 4-bet`;
    case "FACING5B":
      return `${hero} — 4-bet vs ${vs} 5-bet`;
    case "FACING6B":
      return `${hero} — 5-bet vs ${vs} 6-bet`;
    default:
      return `${hero} — ${facing}`;
  }
}

const r2 = (x) => Math.round((x + Number.EPSILON) * 100) / 100;

function readSpot(file) {
  const arr = JSON.parse(fs.readFileSync(file, "utf8"));
  const hands = {};
  for (const h of arr) {
    hands[h.type] = [
      r2(h.Raise || 0),
      r2(h.Call || 0),
      r2(h.Allin || 0),
      r2(h.Range ?? 0),
    ];
  }
  return hands;
}

function walkStack(stackDir) {
  const spots = [];
  for (const first of fs.readdirSync(stackDir)) {
    const firstPath = path.join(stackDir, first);
    if (!fs.statSync(firstPath).isDirectory()) continue;
    for (const entry of fs.readdirSync(firstPath)) {
      const p = path.join(firstPath, entry);
      const st = fs.statSync(p);
      if (st.isFile() && entry.endsWith(".txt")) {
        // single-token: <hero>/RFI.txt  -> hero = first
        const facing = entry.replace(/\.txt$/, "");
        const hero = first;
        spots.push({
          id: `${first}/${facing}`,
          pos: hero,
          vs: null,
          facing,
          label: spotLabel(facing, hero, null),
          hands: readSpot(p),
        });
      } else if (st.isDirectory()) {
        // two-token: <villain>/<hero>/<SPOT>.txt  -> hero = second (entry)
        const villain = first;
        const hero = entry;
        for (const f of fs.readdirSync(p)) {
          if (!f.endsWith(".txt")) continue;
          const facing = f.replace(/\.txt$/, "");
          spots.push({
            id: `${villain}/${hero}/${facing}`,
            pos: hero,
            vs: villain,
            facing,
            label: spotLabel(facing, hero, villain),
            hands: readSpot(path.join(p, f)),
          });
        }
      }
    }
  }
  const posRank = (x) => {
    const i = POS_ORDER.indexOf(x);
    return i < 0 ? 99 : i;
  };
  const faceRank = (x) => FACING_ORDER.indexOf(x);
  spots.sort(
    (a, b) =>
      posRank(a.pos) - posRank(b.pos) ||
      faceRank(a.facing) - faceRank(b.facing) ||
      posRank(a.vs) - posRank(b.vs)
  );
  return spots;
}

function stackSortKey(s) {
  const m = /^(\d+)/.exec(s);
  return m ? Number(m[1]) : 0;
}

const out = { generatedFrom: SRC, gametypes: {} };
let totalSpots = 0;
for (const gt of Object.keys(GAMETYPE_LABELS)) {
  const gtDir = path.join(SRC, gt);
  if (!fs.existsSync(gtDir)) {
    console.warn("skip missing gametype:", gt);
    continue;
  }
  const stacks = {};
  const stackNames = fs
    .readdirSync(gtDir)
    .filter((s) => fs.statSync(path.join(gtDir, s)).isDirectory())
    .sort((a, b) => stackSortKey(b) - stackSortKey(a));
  for (const stack of stackNames) {
    const spots = walkStack(path.join(gtDir, stack));
    stacks[stack] = { spots };
    totalSpots += spots.length;
  }
  out.gametypes[gt] = { label: GAMETYPE_LABELS[gt], stacks };
}

fs.mkdirSync(path.dirname(OUT), { recursive: true });
fs.writeFileSync(OUT, JSON.stringify(out));
const bytes = fs.statSync(OUT).size;
console.log(
  `wrote ${OUT}\n  gametypes: ${Object.keys(out.gametypes).join(", ")}\n  total spots: ${totalSpots}\n  size: ${(bytes / 1024 / 1024).toFixed(2)} MB`
);
