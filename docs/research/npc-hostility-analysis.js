const fs=require('fs');const d='conv/';
const phr={};const mons={};
for(const f of fs.readdirSync(d)){let j;try{j=JSON.parse(fs.readFileSync(d+f,'utf8'))}catch(e){continue}
 if(f.startsWith('conversationlist'))for(const p of (Array.isArray(j)?j:j.phrases||[]))phr[p.id]=p;
 else for(const m of (Array.isArray(j)?j:j.monsters||[]))mons[m.id]=m;}
function reachF(id){const seen=new Set(),st=[id];let fight=false;while(st.length){const i=st.pop();if(seen.has(i))continue;seen.add(i);const p=phr[i];if(!p)continue;for(const r of p.replies||[]){if(r.nextPhraseID==='F')fight=true;else if(r.nextPhraseID)st.push(r.nextPhraseID)}}return fight}
let npcs=0,hostile=0,withStats=0,noStats=0,ex=[];
for(const m of Object.values(mons)){if(!m.phraseID)continue;const stats=!!(m.attackChance||m.maxHP);if(stats)continue;npcs++;
 if(reachF(m.phraseID)){hostile++;ex.push(m.id)}}
console.log({phrases:Object.keys(phr).length,monsters:Object.keys(mons).length,npcsNoStats:npcs,npcsNoStatsReachFight:hostile,ex:ex.slice(0,10)});
let mw=0,mwf=0;for(const m of Object.values(mons)){if(m.phraseID&&(m.attackChance||m.maxHP)){mw++;if(reachF(m.phraseID))mwf++}}
console.log({monstersWithDialogue:mw,ofWhichFightBranch:mwf});
const sample=Object.values(mons).find(m=>m.phraseID&&!(m.attackChance||m.maxHP));console.log(JSON.stringify(sample));
console.log('---');
const npcIds=Object.values(mons).filter(m=>m.phraseID&&!(m.attackChance||m.maxHP));
let pairs=[];
for(const n of npcIds){const sim=Object.values(mons).filter(o=>o!==n&&(o.attackChance||o.maxHP)&&(o.id.startsWith(n.id)||(o.name&&o.name===n.name)));if(sim.length)pairs.push([n.id,sim.map(s=>s.id).slice(0,3)]);}
console.log('npc with same-name/prefix combat monster:',pairs.length,pairs.slice(0,12));
// spawnAll rewards in phrases of npc
let sp=0,spEx=[];for(const n of npcIds){const seen=new Set(),st=[n.phraseID];while(st.length){const i=st.pop();if(seen.has(i))continue;seen.add(i);const p=phr[i];if(!p)continue;for(const r of p.rewards||[]){if(r.rewardType==='spawnAll'){sp++;if(spEx.length<5)spEx.push([n.id,r.mapName,r.rewardID])}}for(const r of p.replies||[])if(r.nextPhraseID&&!/^[A-Z]$/.test(r.nextPhraseID))st.push(r.nextPhraseID)}}
console.log('spawnAll reachable from stat-less npc dialogues:',sp,spEx);
console.log(JSON.stringify(Object.values(mons).find(m=>m.id==='leta')));
console.log(Object.values(mons).filter(m=>m.phraseID&&(m.attackChance||m.maxHP)).slice(0,8).map(m=>m.id+':'+m.name+':'+m.monsterClass));
