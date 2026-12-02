const cols=8,rows=5,S=34;
const path=[[0,1],[1,1],[2,1],[2,2],[3,2],[4,2],[4,3],[5,3],[6,3]];
const pk=new Set(path.map(p=>p.join()));
const walls=new Set(['3,0','5,1','1,3','2,4','6,1','7,2','3,4','0,3']);
let grid='';
for(let y=0;y<rows;y++)for(let x=0;x<cols;x++){const k=x+','+y,i=path.findIndex(p=>p[0]==x&&p[1]==y);
 const room=!walls.has(k);let bg=room?'#fff':'transparent',bd=room?'2px solid #1d1a14':'none',c='';
 if(i>=0){bg='#ffd84a';c=`<b>${i==0?'S':i==path.length-1?'E':i}</b>`;}
 grid+=`<div style="position:absolute;left:${x*(S+8)}px;top:${y*(S+8)}px;width:${S}px;height:${S}px;background:${bg};border:${bd};display:flex;align-items:center;justify-content:center;${i==0?'box-shadow:3px 3px 0 #1d1a14;background:#2b9a4a;color:#fff;':''}${i==path.length-1?'box-shadow:3px 3px 0 #1d1a14;background:#e0452b;color:#fff;':''}">${c}</div>`;}
let lines='';for(let i=0;i<path.length-1;i++){const [a,b]=[path[i],path[i+1]];lines+=`<line x1="${a[0]*(S+8)+S/2}" y1="${a[1]*(S+8)+S/2}" x2="${b[0]*(S+8)+S/2}" y2="${b[1]*(S+8)+S/2}" stroke="#1d1a14" stroke-width="4"/>`}
const W=cols*(S+8),Hh=rows*(S+8);
const steps=['Start: Maze 411','east → Maze 421','east → Maze 431','south → Maze 432','east → Maze 442','east → Maze 452','south → Maze 453','east → Maze 463','east → <b>Maze 473 (End)</b>'];
const h=`<h2>Page 10 · Wayfinder (Ratdom)</h2>
<p class="subtitle">Pick where you are and where you want to go; the route is drawn on the level and listed turn by turn. Room names and the grid are illustrative; the real one uses the actual Ratdom level layout.</p>
<div style="font-family:ui-monospace,Consolas,monospace;font-size:11px;color:#1d1a14;background:#f4efe3;border:3px solid #1d1a14;max-width:900px;padding:10px">
 <div style="display:flex;gap:6px;margin-bottom:8px;flex-wrap:wrap;align-items:center">
  <span style="border:2px solid #1d1a14;background:#fff;padding:2px 8px">FROM: <b>Maze 411</b> ▾</span><span>→</span><span style="border:2px solid #1d1a14;background:#fff;padding:2px 8px">TO: <b>Maze 473</b> ▾</span>
  <span style="margin-left:8px">DOORS:</span><span style="border:2px solid #1d1a14;padding:2px 8px;background:#ffd84a">☑ 533</span><span style="border:2px solid #1d1a14;padding:2px 8px">☐ 545</span>
  <span style="margin-left:auto;opacity:.7">quick: <u>Entrance</u> · <u>Boss room</u> · <u>Exit</u></span></div>
 <div style="display:flex;gap:12px;align-items:flex-start">
  <div style="flex:none">
   <div style="display:flex;gap:4px;margin-bottom:6px"><span style="border:2px solid #1d1a14;padding:0 8px">LEVEL 4</span><span style="border:2px solid #1d1a14;padding:0 8px;background:#1d1a14;color:#f4efe3">LEVEL 5</span><span style="border:2px solid #1d1a14;padding:0 8px">LEVEL 6</span></div>
   <div style="position:relative;width:${W}px;height:${Hh}px;border:3px solid #1d1a14;padding:8px;background:repeating-linear-gradient(45deg,#e6dfcc 0 6px,#efe8d6 6px 12px);box-sizing:content-box"><svg width="${W}" height="${Hh}" style="position:absolute;left:8px;top:8px">${lines}</svg><div style="position:absolute;left:8px;top:8px">${grid}</div></div>
   <div style="margin-top:5px;opacity:.7">Click a room to set start (first click) or end (second click).</div>
  </div>
  <div style="flex:1;border:2px solid #1d1a14;background:#fff;box-shadow:3px 3px 0 #1d1a14">
   <div style="background:#1d1a14;color:#f4efe3;padding:3px 7px"><b>ROUTE</b> · 8 steps</div>
   ${steps.map((s,i)=>`<div style="padding:4px 8px;border-bottom:1px solid #1d1a14;${i==steps.length-1?'background:#ffd84a;':''}">${s}</div>`).join('')}
   <div style="padding:4px 8px;background:#f4efe3"><span style="border:2px solid #1d1a14;padding:0 5px;background:#fff">⧉ COPY ROUTE</span></div>
  </div>
 </div>
</div>
<p class="subtitle" style="margin-top:14px"><b>Changes from the old page:</b> pick rooms by clicking the level map instead of typing map names; the route is drawn on the map and listed as readable steps (links to each map); door toggles are switches; falls between levels appear as "fall down" steps that switch the level tab. Another improvement: the room graph (about 160 hand-copied edges, one of which has a typo in the old code) would be built from the game's own map exits, with direction derived from where each exit sits on its map. Does this work? Is Ratdom the only maze that needs a wayfinder, or should the design allow others later?</p>`;
require('fs').writeFileSync('page-10-wayfinder.html',h);
