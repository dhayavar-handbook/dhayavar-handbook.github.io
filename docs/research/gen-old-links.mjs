// Generates the old-site link vectors for the build codec (Task 18):
//   crates/game-logic/tests/vectors/old_links.json
//
// Each link is made by the OLD site's encoder, copied verbatim from
// src/components/calculator/buildCodec.js (encodeBuildToQuery):
//   `?b=` + btoa(unescape(encodeURIComponent(JSON.stringify({ build, opponentId,
//   optimizerConfig, hordeConfig }))))
// from payloads in the old app's own shape (createEmptyBuild: every slot present,
// empty ones null). Needs only Node; run: node docs/research/gen-old-links.mjs
import fs from 'node:fs';
import path from 'node:path';
import { fileURLToPath } from 'node:url';

const here = path.dirname(fileURLToPath(import.meta.url));
const out = path.resolve(here, '..', '..', 'crates', 'game-logic', 'tests', 'vectors', 'old_links.json');

function encodeBuildToQuery(build, opponentId, optimizerConfig, hordeConfig) {
    const json = JSON.stringify({ build, opponentId, optimizerConfig, hordeConfig });
    const encoded = btoa(unescape(encodeURIComponent(json)));
    return `?b=${encoded}`;
}

const slots = ['weapon', 'shield', 'head', 'body', 'hand', 'feet', 'neck', 'leftring', 'rightring'];
const equip = (o) => Object.fromEntries(slots.map((s) => [s, o[s] ?? null]));
const emptyOpt = () => ({
    locks: {}, disabledSlots: { weapon: false, shield: false }, maxItemLevel: '', candidatesPerSlot: '6',
    unlimitedCandidates: false, categoryFilters: {}, excludedItemIds: [], limitedItemIds: [],
    maxHpLossPerKill: '', optimizerTargets: [],
});

const cases = [
    {
        name: 'fresh page: level 1, nothing equipped, no opponent',
        args: [
            { level: 1, levelUpChoices: { health: 0, attackChance: 0, attackDamage: 0, blockChance: 0 },
              skillLevels: {}, fortitudeLevels: [], equipment: equip({}), activeConditions: [] },
            null, emptyOpt(), { enabled: false, size: 2 },
        ],
    },
    {
        name: 'a melee build with skills, a condition, an opponent and a horde',
        args: [
            { level: 20, levelUpChoices: { health: 5, attackChance: 6, attackDamage: 4, blockChance: 4 },
              skillLevels: { weaponChance: 2, fortitude: 1, weaponProficiency1hsword: 2 }, fortitudeLevels: [20],
              equipment: equip({ weapon: 'sword_a', shield: 'shield_a', head: 'helm_a', neck: 'amulet_a' }),
              activeConditions: [{ conditionId: 'blessing', magnitude: 2 }] },
            'wolf', emptyOpt(), { enabled: true, size: 3 },
        ],
    },
    {
        name: 'optimizer settings, non-ASCII text, and ids a later game version removed',
        args: [
            { level: 8, levelUpChoices: { health: 7, attackChance: 0, attackDamage: 0, blockChance: 0 },
              skillLevels: { ghostSkill: 1 }, fortitudeLevels: [],
              equipment: equip({ weapon: 'sword_a', body: 'removed_armor' }),
              activeConditions: [{ conditionId: 'removed_condition', magnitude: 1 }] },
            'removed_monster',
            { ...emptyOpt(), locks: { weapon: 'sword_a', feet: 'removed_boots' }, disabledSlots: { weapon: false, shield: true },
              maxItemLevel: '12', candidatesPerSlot: '9', categoryFilters: { weapon: ['lsword', 'axe'] },
              excludedItemIds: ['helm_a', 'removed_helm'], limitedItemIds: ['amulet_a'],
              maxHpLossPerKill: '≈ 12 ✓ Zoë', optimizerTargets: [
                  { opponentId: 'wolf', hordeConfig: { enabled: true, size: 4 } },
                  { opponentId: 'removed_monster', hordeConfig: { enabled: false, size: 2 } } ] },
            { enabled: false, size: 2 },
        ],
    },
];

const vectors = {
    // The ids the cases treat as present in the game data.
    known: { items: ['sword_a', 'shield_a', 'helm_a', 'amulet_a'], monsters: ['wolf'], conditions: ['blessing'] },
    links: cases.map((c) => ({ name: c.name, link: encodeBuildToQuery(...c.args), payload: { build: c.args[0], opponentId: c.args[1], optimizerConfig: c.args[2], hordeConfig: c.args[3] } })),
};
fs.writeFileSync(out, JSON.stringify(vectors, null, 1));
console.log('wrote', out);
