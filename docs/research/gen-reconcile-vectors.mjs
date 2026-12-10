// Generates the vectors for the build rules (Task 18):
//   crates/game-logic/tests/vectors/reconcile.json
//
// Expected values come from the OLD site's reconcile steps (src/components/
// calculator/buildHelpers.js, run unchanged), applied in the order the old
// decoder (buildCodec.js) applies them: level-up choices, skill levels, then
// fortitude levels with the fortitude skill level resynced. 400 seeded random
// builds; the old rules know no quest-granted levels, so the Rust side must
// match them exactly when given an empty grant table.
// Run: node docs/research/gen-reconcile-vectors.mjs   [OLD_SITE_DIR=<old repo checkout>]
import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import { pathToFileURL, fileURLToPath } from 'node:url';

const here = path.dirname(fileURLToPath(import.meta.url));
const repo = path.resolve(here, '..', '..');
const oldSite = process.env.OLD_SITE_DIR || path.resolve(repo, '..', 'andors-trail-wiki');
const out = path.join(repo, 'crates', 'game-logic', 'tests', 'vectors', 'reconcile.json');

const tmp = fs.mkdtempSync(path.join(os.tmpdir(), 'dhayavar-reconcile-'));
fs.mkdirSync(path.join(tmp, 'utils/combat'), { recursive: true });
fs.mkdirSync(path.join(tmp, 'components/calculator'), { recursive: true });
fs.writeFileSync(path.join(tmp, 'utils/debug.mjs'), 'export default function debug() {}\n');
const copy = (dir, rel) => {
  for (const f of fs.readdirSync(path.join(oldSite, 'src', dir))) {
    if (!f.endsWith('.js') || !rel(f)) continue;
    const text = fs
      .readFileSync(path.join(oldSite, 'src', dir, f), 'utf8')
      .replace(/from '(\.{1,2}\/[A-Za-z/.]+?)'/g, "from '$1.mjs'")
      .replace(/from '\.\.\/debug\.mjs'/g, "from '../debug.mjs'")
      .replace(/from '\.\.\/\.\.\/utils\/debug\.mjs'/g, "from '../../utils/debug.mjs'");
    fs.writeFileSync(path.join(tmp, dir, f.replace('.js', '.mjs')), text);
  }
};
copy('utils/combat', () => true);
copy('components/calculator', (f) => f === 'buildHelpers.js');
const imp = (p) => import(pathToFileURL(path.join(tmp, p)).href);
const { SKILL_IDS, SKILL_META } = await imp('utils/combat/skillData.mjs');
const { reconcileLevelUpChoices, reconcileSkillLevels, reconcileFortitudeLevels } = await imp('components/calculator/buildHelpers.mjs');

function mulberry32(a) {
  return () => {
    a = (a + 0x6d2b79f5) | 0;
    let t = Math.imul(a ^ (a >>> 15), 1 | a);
    t = (t + Math.imul(t ^ (t >>> 7), 61 | t)) ^ t;
    return ((t ^ (t >>> 14)) >>> 0) / 4294967296;
  };
}
const r = mulberry32(20261210);
const int = (n) => Math.floor(r() * n);
const skillIds = Object.keys(SKILL_META);

const cases = [];
for (let n = 0; n < 400; n++) {
  const level = 1 + int(r() < 0.2 ? 80 : 45);
  const points = level - 1;
  const spend = r() < 0.6 ? points : int(points + 6); // sometimes more (or fewer) than the level allows
  const choices = { health: 0, attackChance: 0, attackDamage: 0, blockChance: 0 };
  const keys = Object.keys(choices);
  for (let i = 0; i < spend; i++) choices[keys[int(4)]]++;
  const skillLevels = {};
  for (let i = int(8); i > 0; i--) skillLevels[skillIds[int(skillIds.length)]] = 1 + int(r() < 0.8 ? 2 : 5);
  if (r() < 0.5) skillLevels[SKILL_IDS.FORTITUDE] = 1 + int(4);
  const fortitudeLevels = [];
  for (let i = int(5); i > 0; i--) fortitudeLevels.push(1 + int(level + 10));
  const input = { level, levelUpChoices: choices, skillLevels, fortitudeLevels };

  let lc = reconcileLevelUpChoices(level, { ...choices });
  let sl = reconcileSkillLevels(level, { ...skillLevels });
  let fl = reconcileFortitudeLevels(level, [...fortitudeLevels], sl);
  if (fl.length !== (sl[SKILL_IDS.FORTITUDE] || 0)) sl = { ...sl, [SKILL_IDS.FORTITUDE]: fl.length };
  cases.push({ input, expected: { levelUpChoices: lc, skillLevels: sl, fortitudeLevels: fl } });
}
fs.writeFileSync(out, JSON.stringify({ cases }, null, 1));
console.log('wrote', out, cases.length, 'cases');
