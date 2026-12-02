const H=84,LX=l=>16+22*l,W=70,C=['#1d1a14','#e0452b','#2b6fe0'];
const rows=[
 {lane:0,bottom:1,forkTo:[],tag:'START',t:'My father Mikhail says that Andor has not been home since yesterday. I should go look for him in the village.',m:'from: <u>Mikhail</u>',hl:1},
 {lane:0,top:1,bottom:1,forkTo:[1],t:'Leonid tells me that he saw Andor talking to Gruil. I should go ask Gruil if he knows more.',m:'from: <u>Leonid</u>'},
 {lane:0,top:1,bottom:1,pass:[1],tag:'BRANCH A',t:'Gruil wants me to bring him a poison gland. Then he might talk more.',m:'needs <u>Poison gland</u> ×1 · from: <u>Gruil</u>'},
 {lane:1,top:1,bottom:1,pass:[0],tag:'BRANCH B',t:'I forced Gruil to talk. He told me Andor was looking for Umar, but he will not forget this.',m:'from: <u>Gruil</u>'},
 {lane:0,top:1,bottom:1,pass:[1],t:'Gruil tells me that Andor was looking for someone called Umar. I should go ask his friend Gaela in Fallhaven.',m:'from: <u>Gruil</u>'},
 {lane:0,top:1,bottom:1,mergeFrom:[1],tag:'MERGE',t:'I talked to Gaela in Fallhaven. He tells me to go see Bucus and ask about the Thieves\' Guild.',m:'from: <u>Gaela</u>'},
 {lane:0,top:1,bottom:1,t:'… 8 more stages',m:'click to expand',dim:1},
 {lane:0,top:1,end:1,tag:'END OF QUEST',t:'+500 XP · reward: <u>Silver Ring</u>',m:'',hl:1},
];
function svg(r){let s=`<svg width="${W}" height="${H}" style="flex:none">`,cy=H/2;const line=(x1,y1,x2,y2,c)=>`<path d="M${x1} ${y1} C${x1} ${(y1+y2)/2} ${x2} ${(y1+y2)/2} ${x2} ${y2}" stroke="${c}" stroke-width="3" fill="none"/>`;
 for(const p of r.pass||[])s+=line(LX(p),0,LX(p),H,C[p]);
 const x=LX(r.lane),c=C[r.lane];
 if(r.top)s+=line(x,0,x,cy,c); if(r.bottom)s+=line(x,cy,x,H,c);
 for(const f of r.forkTo||[])s+=line(x,cy,LX(f),H,C[f]);
 for(const m of r.mergeFrom||[])s+=line(LX(m),0,x,cy,C[m]);
 s+=`<rect x="${x-7}" y="${cy-7}" width="14" height="14" fill="${r.end?'#ffd84a':'#f4efe3'}" stroke="${c}" stroke-width="3"/>`;return s+'</svg>'}
let h=`<h2>Page 5 · Quest page (v3): git-graph style branches</h2><p class="subtitle">Square nodes on lanes, forks and merges as curves, like the IntelliJ git log. Stage text is real (shortened); the fork is illustrative.</p>
<div style="font-family:ui-monospace,Consolas,monospace;font-size:11px;color:#1d1a14;background:#f4efe3;border:3px solid #1d1a14;max-width:900px;padding:10px">
<div style="margin-bottom:6px">QUESTS / <b>Search for Andor</b> · 2,300 XP total</div>`;
for(const r of rows)h+=`<div style="display:flex;align-items:center;height:${H}px;${r.dim?'opacity:.65':''}">${svg(r)}<div style="flex:1;max-width:620px;border:2px solid #1d1a14;background:${r.hl?'#ffd84a':'#fff'};${r.hl?'box-shadow:3px 3px 0 #1d1a14;':''}padding:5px 8px">${r.tag?`<span style="background:#1d1a14;color:#f4efe3;padding:0 4px;margin-right:4px">${r.tag}</span>`:''}${r.t}${r.m?`<br><span style="opacity:.7">${r.m}</span>`:''}</div></div>`;
h+=`</div><p class="subtitle" style="margin-top:14px">Lane colors distinguish parallel paths (black = main, red = alternative). Stage numbers are not shown. Does this read the way you pictured it? Anything to change about lanes, card content or density?</p>`;
require('fs').writeFileSync('page-5-quests-v3-graph.html',h);
