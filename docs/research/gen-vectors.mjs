// Generates the golden vectors for `crates/game-logic` (Task 7):
//   crates/game-logic/tests/vectors/cost.json
//   crates/game-logic/tests/vectors/exp.json
//
// The expected values come from the OLD site's calculators, run unchanged
// (src/components/CostCalculator.jsx and ExpCalculator.jsx are copied to a temp
// .mjs file and imported) over every item and monster of the real game data.
//
// Regenerate:
//   1. Get the game resources (outside this repo), for example
//        git clone --depth 1 https://github.com/AndorsTrailRelease/andors-trail <dir>
//      or `dhayavar_data_build::load::fetch_game` into a temp dir.
//   2. DHAYAVAR_GAME_DIR=<dir> [OLD_SITE_DIR=<old repo checkout>] \
//        node docs/research/gen-vectors.mjs
//      OLD_SITE_DIR defaults to ../andors-trail-wiki. <dir> contains either
//      AndorsTrail/res or res.
//
// Files are enumerated from values/loadresources.xml like the old app; when an
// id repeats, the last record wins (as in the old Main.jsx). Output is compact.
//
// Vector layout (fields are the minimal inputs the Rust functions read; a
// missing field is written as 0, the Rust model cannot tell the two apart):
//   cost.json: [{id, w, m, b, e, u, h, k, x}]
//     w  1 if the item category's inventorySlot is "weapon"
//     m  hasManualPrice (0/1)         b  baseMarketCost (0 if missing or negative)
//     e  equip effect or null: [increaseMaxHP, increaseMaxAP, increaseAttackChance,
//        increaseAttackCost, damageMin, damageMax, increaseBlockChance,
//        increaseDamageResistance, increaseCriticalSkill, setCriticalMultiplier,
//        increaseMoveCost, increaseUseItemCost, increaseReequipCost]
//     u  use effect or null: [hpMin, hpMax]
//     h, k  hit / kill effect or null: [hpMin, hpMax, apMin, apMax]
//     x  expected baseMarketCost, or null where the old code gives NaN
//        (manual-price item without a price)
//   exp.json: [{id, hp, ap, ac, cost, dmin, dmax, bc, dr, cs, cm, ht, x}]
//     hp maxHP, ap maxAP, ac attackChance, cost attackCost, dmin/dmax
//     attackDamage, bc blockChance, dr damageResistance, cs criticalSkill,
//     cm criticalMultiplier, ht 1 if hitEffect.conditionsTarget is non-empty,
//     x expected exp, or null where the old code gives NaN.
import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import { pathToFileURL, fileURLToPath } from 'node:url';

const here = path.dirname(fileURLToPath(import.meta.url));
const repo = path.resolve(here, '..', '..');
const gameDir = process.env.DHAYAVAR_GAME_DIR;
if (!gameDir) throw new Error('set DHAYAVAR_GAME_DIR');
const oldSite = process.env.OLD_SITE_DIR || path.resolve(repo, '..', 'andors-trail-wiki');
const res = fs.existsSync(path.join(gameDir, 'AndorsTrail/res'))
  ? path.join(gameDir, 'AndorsTrail/res')
  : gameDir;

// Import the old calculators unchanged (they have a .jsx extension Node rejects).
const tmp = fs.mkdtempSync(path.join(os.tmpdir(), 'dhayavar-vectors-'));
const importOld = async (name) => {
  const dest = path.join(tmp, name.replace('.jsx', '.mjs'));
  fs.copyFileSync(path.join(oldSite, 'src/components', name), dest);
  return (await import(pathToFileURL(dest).href)).default;
};
const calculateCost = await importOld('CostCalculator.jsx');
const calculateExp = await importOld('ExpCalculator.jsx');

const xml = fs.readFileSync(path.join(res, 'values/loadresources.xml'), 'utf8');
const load = (array) => {
  const a = xml.indexOf(`<array name="${array}">`);
  if (a < 0) throw new Error(`no array ${array}`);
  const b = xml.indexOf('</array>', a);
  const files = [...xml.slice(a, b).matchAll(/@raw\/([^<]+)</g)].map((m) => m[1]);
  return files.flatMap((f) => JSON.parse(fs.readFileSync(path.join(res, 'raw', `${f}.json`), 'utf8')));
};
const lastWins = (list) => {
  const last = new Map(list.map((r, i) => [r.id, i]));
  return list.filter((r, i) => last.get(r.id) === i);
};

const categories = Object.fromEntries(load('loadresource_itemcategories').map((c) => [c.id, c]));
const items = lastWins(load('loadresource_items'));
const monsters = lastWins(load('loadresource_monsters'));

const n = (v) => (typeof v === 'number' ? v : 0);
const finite = (v) => (Number.isFinite(v) ? v : null);
const range = (r) => [n(r?.min), n(r?.max)];

const equip = (e) =>
  e && [
    e.increaseMaxHP, e.increaseMaxAP, e.increaseAttackChance, e.increaseAttackCost,
    e.increaseAttackDamage?.min, e.increaseAttackDamage?.max, e.increaseBlockChance,
    e.increaseDamageResistance, e.increaseCriticalSkill, e.setCriticalMultiplier,
    e.increaseMoveCost, e.increaseUseItemCost, e.increaseReequipCost,
  ].map(n);
const points = (e) => e && [...range(e.increaseCurrentHP), ...range(e.increaseCurrentAP)];

const costVectors = items.map((item) => {
  const weapon = categories[item.category]?.inventorySlot === 'weapon';
  return {
    id: item.id,
    w: weapon ? 1 : 0,
    m: item.hasManualPrice ? 1 : 0,
    b: Math.max(0, n(item.baseMarketCost)), // the model clamps negatives (none is manual)
    e: equip(item.equipEffect) ?? null,
    u: item.useEffect ? range(item.useEffect.increaseCurrentHP) : null,
    h: points(item.hitEffect) ?? null,
    k: points(item.killEffect) ?? null,
    x: finite(calculateCost(item, weapon)),
  };
});

const expVectors = monsters.map((m) => ({
  id: m.id,
  hp: n(m.maxHP),
  ap: n(m.maxAP),
  ac: n(m.attackChance),
  cost: n(m.attackCost),
  dmin: n(m.attackDamage?.min),
  dmax: n(m.attackDamage?.max),
  bc: n(m.blockChance),
  dr: n(m.damageResistance),
  cs: n(m.criticalSkill),
  cm: n(m.criticalMultiplier),
  ht: m.hitEffect?.conditionsTarget?.length ? 1 : 0,
  x: finite(calculateExp(m)),
}));

const out = path.join(repo, 'crates/game-logic/tests/vectors');
fs.mkdirSync(out, { recursive: true });
for (const [name, data] of [['cost.json', costVectors], ['exp.json', expVectors]]) {
  const text = JSON.stringify(data);
  fs.writeFileSync(path.join(out, name), text);
  const nulls = data.filter((v) => v.x === null).length;
  console.log(`${name}: ${data.length} vectors, ${text.length} bytes, ${nulls} with NaN expected`);
}
fs.rmSync(tmp, { recursive: true, force: true });
