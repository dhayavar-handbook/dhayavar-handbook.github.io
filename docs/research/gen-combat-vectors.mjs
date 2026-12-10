// Generates the golden vectors for the combat engine (Task 17):
//   crates/game-logic/tests/vectors/combat.json
//
// The expected numbers come from the OLD site's `computeCombatSummary`
// (src/utils/combat/*.js, run unchanged over the real game data): 30 seeded
// random builds x 5 monsters (one crit-immune), a third of them in horde mode.
//
// Regenerate (see gen-vectors.mjs for the game directory):
//   DHAYAVAR_GAME_DIR=<dir> [OLD_SITE_DIR=<old repo checkout>] node docs/research/gen-combat-vectors.mjs
//
// Layout: { items, conditions, monsters, cases }. The three maps hold the
// records the cases use, trimmed to the fields the engine reads, in the old
// site's JSON shape (items carry `categoryLink`). Each case is
// { build, monster: <id>, horde: {size}|null, x: { difficulty, difficultyLabel,
// damagePerTurn, hpLossPerTurn, hpGainPerTurn, hpLossPerKill, hpGainPerKill } };
// an infinite expected value is written as null and NaN as "NaN".
import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import { pathToFileURL, fileURLToPath } from 'node:url';

const here = path.dirname(fileURLToPath(import.meta.url));
const repo = path.resolve(here, '..', '..');
const gameDir = process.env.DHAYAVAR_GAME_DIR;
if (!gameDir) throw new Error('set DHAYAVAR_GAME_DIR');
const oldSite = process.env.OLD_SITE_DIR || path.resolve(repo, '..', 'andors-trail-wiki');
const res = fs.existsSync(path.join(gameDir, 'AndorsTrail/res')) ? path.join(gameDir, 'AndorsTrail/res') : gameDir;

// Copy the old engine to a temp dir: Node's ESM wants file extensions, and
// the engine's `debug` import is replaced by a no-op.
const tmp = fs.mkdtempSync(path.join(os.tmpdir(), 'dhayavar-combat-'));
fs.mkdirSync(path.join(tmp, 'utils/combat'), { recursive: true });
fs.writeFileSync(path.join(tmp, 'utils/debug.mjs'), 'export default function debug() {}\n');
for (const f of fs.readdirSync(path.join(oldSite, 'src/utils/combat'))) {
  if (!f.endsWith('.js')) continue;
  const text = fs
    .readFileSync(path.join(oldSite, 'src/utils/combat', f), 'utf8')
    .replace(/from '(\.\/[A-Za-z]+)'/g, "from '$1.mjs'")
    .replace(/from '\.\.\/debug'/g, "from '../debug.mjs'");
  fs.writeFileSync(path.join(tmp, 'utils/combat', f.replace('.js', '.mjs')), text);
}
const old = (name) => import(pathToFileURL(path.join(tmp, 'utils/combat', name + '.mjs')).href);
const { computeCombatSummary } = await old('combatMath');
const { SKILL_IDS } = await old('skillData');

const xml = fs.readFileSync(path.join(res, 'values/loadresources.xml'), 'utf8');
const load = (array) => {
  const a = xml.indexOf(`<array name="${array}">`);
  const b = xml.indexOf('</array>', a);
  const files = [...xml.slice(a, b).matchAll(/@raw\/([^<]+)</g)].map((m) => m[1]);
  return files.flatMap((f) => JSON.parse(fs.readFileSync(path.join(res, 'raw', `${f}.json`), 'utf8')));
};
const lastWins = (list) => {
  const last = new Map(list.map((r, i) => [r.id, i]));
  return list.filter((r, i) => last.get(r.id) === i);
};
const categories = Object.fromEntries(load('loadresource_itemcategories').map((c) => [c.id, c]));
const items = lastWins(load('loadresource_items')).map((i) => ({
  ...i,
  categoryLink: categories[i.category] && {
    id: categories[i.category].id,
    inventorySlot: categories[i.category].inventorySlot,
    size: categories[i.category].size,
  },
}));
const conditions = lastWins(load('loadresource_actorconditions'));
const monsters = lastWins(load('loadresource_monsters'));

const pick = (r, list) => list[Math.floor(r() * list.length)];
function mulberry32(a) {
  return () => {
    a = (a + 0x6d2b79f5) | 0;
    let t = Math.imul(a ^ (a >>> 15), 1 | a);
    t = (t + Math.imul(t ^ (t >>> 7), 61 | t)) ^ t;
    return ((t ^ (t >>> 14)) >>> 0) / 4294967296;
  };
}
const rand = mulberry32(20261208);

const slotOf = { weapon: 'weapon', shield: 'shield', head: 'head', body: 'body', hand: 'hand', feet: 'feet', neck: 'neck', ring: 'ring' };
const bySlot = {};
for (const i of items) {
  const s = slotOf[i.categoryLink?.inventorySlot];
  if (s && i.equipEffect !== undefined || (s && i.damagePotential)) (bySlot[s] ||= []).push(i);
}
const proc = (i) => i.hitEffect || i.hitReceivedEffect || i.killEffect;
const procBySlot = Object.fromEntries(Object.entries(bySlot).map(([s, l]) => [s, l.filter(proc)]));
const slots = { weapon: 'weapon', shield: 'shield', head: 'head', body: 'body', hand: 'hand', feet: 'feet', neck: 'neck', leftring: 'ring', rightring: 'ring' };

const skillIds = Object.values(SKILL_IDS);
const condIds = conditions.map((c) => c.id);

function randomBuild() {
  const level = 1 + Math.floor(rand() * 60);
  const points = level - 1;
  const lc = { health: 0, attackChance: 0, attackDamage: 0, blockChance: 0 };
  for (let i = 0; i < points; i++) lc[pick(rand, Object.keys(lc))]++;
  const equipment = {};
  for (const [slot, kind] of Object.entries(slots)) {
    if (rand() < 0.25) continue;
    const list = rand() < 0.5 && procBySlot[kind]?.length ? procBySlot[kind] : bySlot[kind];
    if (list?.length) equipment[slot] = pick(rand, list).id;
  }
  const skillLevels = {};
  for (const s of skillIds) if (rand() < 0.4) skillLevels[s] = 1 + Math.floor(rand() * 5);
  const fortitudeLevels = skillLevels[SKILL_IDS.FORTITUDE] ? Array.from({ length: skillLevels[SKILL_IDS.FORTITUDE] }, () => 1 + Math.floor(rand() * level)) : [];
  const activeConditions = [];
  const nc = Math.floor(rand() * 3);
  for (let i = 0; i < nc; i++) activeConditions.push({ conditionId: pick(rand, condIds), magnitude: 1 + Math.floor(rand() * 3) });
  return { level, levelUpChoices: lc, fortitudeLevels, equipment, skillLevels, activeConditions };
}

// The game derives crit immunity from the class (MonsterType.java); the old
// engine reads the flag but the old site never set it, so set it here.
const immune = (m) => ['ghost', 'construct', 'demon'].includes(m.monsterClass);
const fighters = monsters.filter((m) => m.maxHP > 0).map((m) => ({ ...m, isImmuneToCriticalHits: immune(m) ? 1 : 0 }));
const chosen = [
  fighters.find((m) => m.hitEffect?.conditionsTarget?.length),
  fighters.find((m) => m.hitReceivedEffect),
  fighters.find((m) => m.isImmuneToCriticalHits),
  pick(rand, fighters),
  pick(rand, fighters),
].filter(Boolean);

const cases = [];
const itemsById = Object.fromEntries(items.map((i) => [i.id, i]));
const conditionsById = Object.fromEntries(conditions.map((c) => [c.id, c]));
const usedItems = new Set();
for (let b = 0; b < 30; b++) {
  const build = randomBuild();
  // The only gear whose condition entries have no magnitude (the game reads 1).
  if (b === 1) Object.assign(build.equipment, { hand: 'valugha_gloves', head: 'miner_hood', body: 'miner_tunic' });
  if (b === 2) build.equipment.hand = 'valugha_gloves';
  Object.values(build.equipment).forEach((id) => usedItems.add(id));
  for (const m of chosen) {
    const horde = b % 3 === 0 ? { size: 2 + Math.floor(rand() * 4) } : null;
    const s = computeCombatSummary(build, m, { itemsById, conditionsById }, horde);
    // Infinity is written as null. The old JavaScript returns NaN when a condition
    // entry has no magnitude (miner_hood and miner_tunic: bleeding_wound) because
    // `undefined + n` poisons the sum; that is written as "NaN" and the Rust engine,
    // which treats the missing side as no contribution, is only required to be finite.
    const fin = (v) => (Number.isNaN(v) ? 'NaN' : Number.isFinite(v) ? v : null);
    cases.push({
      build,
      monster: m.id,
      horde,
      x: {
        difficulty: fin(s.difficulty),
        difficultyLabel: s.difficultyLabel,
        damagePerTurn: fin(s.damagePerTurn),
        hpLossPerTurn: fin(s.hpLossPerTurn),
        hpGainPerTurn: fin(s.hpGainPerTurn),
        hpLossPerKill: fin(s.hpLossPerKill),
        hpGainPerKill: fin(s.hpGainPerKill),
      },
    });
  }
}

const trimItem = (i) => ({ id: i.id, category: i.category, equipEffect: i.equipEffect, damagePotential: i.damagePotential, categoryLink: i.categoryLink, hitEffect: i.hitEffect, hitReceivedEffect: i.hitReceivedEffect, killEffect: i.killEffect });
const trimMonster = (m) => ({ id: m.id, attackCost: m.attackCost, attackChance: m.attackChance, criticalSkill: m.criticalSkill, criticalMultiplier: m.criticalMultiplier, attackDamage: m.attackDamage, blockChance: m.blockChance, damageResistance: m.damageResistance, maxHP: m.maxHP, maxAP: m.maxAP, isImmuneToCriticalHits: m.isImmuneToCriticalHits, hitEffect: m.hitEffect, hitReceivedEffect: m.hitReceivedEffect });
const trimCond = (c) => ({ id: c.id, roundEffect: c.roundEffect, isStacking: c.isStacking, abilityEffect: c.abilityEffect });
const out = {
  items: Object.fromEntries([...usedItems].map((id) => [id, trimItem(itemsById[id])])),
  conditions: Object.fromEntries(conditions.map((c) => [c.id, trimCond(c)])),
  monsters: Object.fromEntries(chosen.map((m) => [m.id, trimMonster(m)])),
  cases,
};
const file = path.join(repo, 'crates/game-logic/tests/vectors/combat.json');
const text = JSON.stringify(out);
fs.writeFileSync(file, text);
console.log(`combat.json: ${cases.length} cases, ${Object.keys(out.items).length} items, ${text.length} bytes; monsters: ${chosen.map((m) => m.id).join(', ')}`);
fs.rmSync(tmp, { recursive: true, force: true });
