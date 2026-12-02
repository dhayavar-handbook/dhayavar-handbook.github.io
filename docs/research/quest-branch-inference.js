const fs=require('fs');const d='conv/';const phr={};
for(const f of fs.readdirSync(d)){if(!f.startsWith('conversationlist'))continue;let j;try{j=JSON.parse(fs.readFileSync(d+f,'utf8'))}catch(e){continue}for(const p of (Array.isArray(j)?j:[]))phr[p.id]=p;}
const quests=JSON.parse(fs.readFileSync('questlist.json','utf8'));
const edges={};const add=(q,a,b,who)=>{if(a===b)return;(edges[q]??={});(edges[q][a]??={});(edges[q][a][b]??=new Set()).add(who)};
function rewards(id,seen=new Set(),depth=0){const out=[];if(!id||seen.has(id)||depth>6)return out;seen.add(id);const p=phr[id];if(!p)return out;for(const r of p.rewards||[])if(r.rewardType==='questProgress')out.push([r.rewardID,r.value]);for(const r of p.replies||[])if(r.nextPhraseID&&!/^[A-Z]$/.test(r.nextPhraseID))out.push(...rewards(r.nextPhraseID,seen,depth+1));return out}
for(const p of Object.values(phr)){for(const r of p.replies||[]){const reqs=(r.requires||[]).filter(x=>x.requireType==='questProgress'&&!x.negate);for(const rq of reqs){for(const [q,v] of rewards(r.nextPhraseID))if(q===rq.requireID)add(q,rq.value,v,p.id)}}}
const q=process.argv[2]||'andor';const e=edges[q]||{};
for(const a of Object.keys(e).sort((x,y)=>x-y))console.log(a,'->',Object.entries(e[a]).map(([b,w])=>b+'('+[...w].slice(0,2)+')').join(', '));
let br=0,tot=0;for(const qq of Object.keys(edges)){tot++;if(Object.values(edges[qq]).some(o=>Object.keys(o).length>1))br++}console.log({questsWithEdges:tot,withBranches:br,totalQuests:quests.length});
