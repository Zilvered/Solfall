const stages = { valley:[30,0,0], workshop:[30,3,6], "50":[30,50,30], "250":[45,250,250], "1000":[45,1000,1000], "5000":[30,5000,3000] };
const order = ["valley","workshop","50","250","1000","5000"];
const keys = (obj, names) => obj && typeof obj === "object" && !Array.isArray(obj)
  && Object.keys(obj).sort().join(" ") === names;
const between = (n, lo, hi) => Number.isFinite(n) && n >= lo && n <= hi;
const model = s => typeof s === "string" && s.trim() && s.length <= 140 && !/[\x00-\x1f\\/:@<>]/.test(s.replace(/ @ \d+(?:\.\d+)?\s*[GM]Hz$/i,""));
const uuid = s => typeof s === "string" && /^[a-f0-9]{32}$/.test(s);

export function valid(p) {
  if (!keys(p,"build graphics hardware id mode results route vsync") || !uuid(p.id)
    || p.build !== "powered-v3" || p.route !== "powered-v1" || p.graphics !== "low" || p.vsync !== "AutoNoVsync") return false;
  const h = p.hardware;
  if (!keys(h,"cpu graphics_adapters ram_gib windows_build") || !model(h.cpu)
    || typeof h.windows_build !== "string" || !/^\d{4,7}$/.test(h.windows_build)
    || !between(h.ram_gib,0.1,65536) || !Array.isArray(h.graphics_adapters)
    || h.graphics_adapters.length > 12 || !h.graphics_adapters.every(model)) return false;
  const sequence = p.mode === "quick" ? ["50"] : p.mode === "full" ? order.slice(0,5) : p.mode === "extreme" ? order : null;
  return !!sequence && Array.isArray(p.results) && p.results.length === sequence.length && p.results.every((r,i) => {
    if (!keys(r,"active_machines engine_fps height low_1_fps peak_working_set_mib seconds stage steps_per_second ticks units width worst_ms")
      || r.stage !== sequence[i]) return false;
    const [seconds,count,units] = stages[r.stage];
    return [r.width,r.height].every(n => Number.isInteger(n) && between(n,1,32768))
      && r.units === units && r.active_machines === count && r.ticks === (count ? seconds*20 : 0)
      && between(r.seconds,seconds,seconds+120)
      && (count ? Number.isFinite(r.steps_per_second) && Math.abs(r.steps_per_second-r.ticks/r.seconds)<0.001 : r.steps_per_second === null)
      && between(r.engine_fps,0.001,100000) && between(r.low_1_fps,0.001,r.engine_fps+0.01)
      && between(r.worst_ms,0.001,150000)
      && (r.peak_working_set_mib === null || between(r.peak_working_set_mib,0,1e8));
  });
}

const response = (status, body, type="application/json") => new Response(body, {status, headers:{
  "Content-Type":type+"; charset=utf-8", "Cache-Control":"private, no-store", "X-Content-Type-Options":"nosniff",
  "Content-Security-Policy":"default-src 'none'; style-src 'unsafe-inline'; script-src 'self'; connect-src 'self'; frame-ancestors 'none'; base-uri 'none'",
  "Referrer-Policy":"no-referrer"
}});
const json = (code,data) => response(code,JSON.stringify(data));
const expire = db => db.prepare("DELETE FROM reports WHERE received <= unixepoch() - 7776000");
async function submit(request,env,ctx) {
  if (request.headers.get("Content-Type")?.split(";")[0] !== "application/json"
    || request.headers.get("X-Solfall-Consent") !== "send-v3" || request.headers.has("Origin"))
    return json(403,{error:"consent required"});
  if (!between(Number(request.headers.get("Content-Length")),1,16384) || request.headers.has("Content-Encoding"))
    return json(413,{error:"invalid size"});
  let p;
  try { p = await request.json(); } catch { return json(400,{error:"invalid JSON"}); }
  if (!valid(p)) return json(422,{error:"invalid report"});
  // The conditional insert and unique key make repeated sends safe, even after a timeout.
  const db = env.DB;
  const [,insert,stored] = await db.batch([
    expire(db),
    db.prepare(`INSERT OR IGNORE INTO reports(id,body)
      SELECT ?,? WHERE (SELECT count(*) FROM reports WHERE received > unixepoch()-60)<30
      AND (SELECT count(*) FROM reports)<2000`).bind(p.id,JSON.stringify(p)),
    db.prepare("SELECT body FROM reports WHERE id=?").bind(p.id)
  ]);
  if (!stored.results.length) return json(429,{error:"busy"});
  if (stored.results[0].body !== JSON.stringify(p)) return json(409,{error:"conflicting report"});
  if (insert.meta.changes && env.DISCORD_WEBHOOK) {
    // No hardware information or tester-supplied text goes to Discord.
    ctx.waitUntil(fetch(env.DISCORD_WEBHOOK,{method:"POST",redirect:"error",
      headers:{"Content-Type":"application/json"},body:JSON.stringify({content:"New Solfall benchmark received. Open the private results dashboard."})
    }).catch(()=>{}));
  }
  return json(200,{accepted:p.id});
}
export default {
  async fetch(req,env,ctx) {
    const path = new URL(req.url).pathname;
    const owner = !!env.OWNER_EMAIL && !!req.headers.get("oai-authenticated-user-id")
      && req.headers.get("oai-authenticated-user-email")?.toLowerCase() === env.OWNER_EMAIL.toLowerCase();
    try {
      if(path==="/v3/reports" && req.method==="POST") return await submit(req,env,ctx);
      if(path==="/" && req.method==="GET") return response(200,page(owner),"text/html");
      if(!owner) return json(403,{error:"owner sign-in required"});
      if(path==="/dashboard.js" && req.method==="GET") return response(200,"("+dashboard.toString()+")()","text/javascript");
      if(path==="/results" && req.method==="GET"){
        const [,rows] = await env.DB.batch([expire(env.DB),env.DB.prepare("SELECT received,body FROM reports ORDER BY received DESC")]);
        return json(200,rows.results.map(r=>({...JSON.parse(r.body),received:r.received})));
      }
      if(path.startsWith("/results/") && req.method==="DELETE" && req.headers.get("X-Solfall-Action")==="delete" && uuid(path.slice(9))) {
        await env.DB.prepare("DELETE FROM reports WHERE id=?").bind(path.slice(9)).run();
        return json(200,{deleted:true});
      }
      return json(404,{error:"not found"});
    } catch { return json(503,{error:"unavailable"}); }
  }
};
function page(owner) {
  return `<!doctype html><html lang="en"><meta charset="utf-8"><meta name="viewport" content="width=device-width, initial-scale=1">
<title>Solfall · Powered Lines</title>
<style>
*{box-sizing:border-box}body{background:#0b181e;color:#f5f4ea;font:16px/1.5 system-ui;margin:0}
main{width:min(1040px,92%);margin:auto;padding:5vh 0}header,section{display:flex;align-items:center;gap:12px;flex-wrap:wrap}
header{border-bottom:1px solid #385059;padding-bottom:20px;justify-content:space-between}strong,summary{color:#ffbf71}strong{letter-spacing:.15em;font-size:14px}
h1{font-size:clamp(30px,5vw,48px);letter-spacing:-.04em;margin:30px 0 6px}h2{font-size:21px;margin:30px 0 10px}
p,label,small{color:#b3c9cf}label,small{font-size:14px}label{flex:1 1 140px}
button,a,select,input{display:block;background:#203943;color:inherit;border:1px solid #39555e;padding:10px 12px;font:inherit;border-radius:6px;text-decoration:none}
button,a,summary{cursor:pointer}button:hover,a:hover{border-color:#6be7c9}a{width:fit-content;color:#6be7c9}
input,select{width:100%;margin-top:6px}article{flex:1 1 155px;background:#15313b;padding:17px;border-radius:8px}
b{display:block;color:#70e5c9;font-size:30px;font-variant-numeric:tabular-nums}
details{border-top:1px solid #35505a;padding:15px 0;overflow-wrap:anywhere}
summary{font-weight:600}meter{width:100%;height:15px;accent-color:#6be7c9}#note{min-height:24px}
.warning{color:#ffbf71}#runs p{white-space:pre-line}#groups div{margin-bottom:18px}#groups small{display:block}
</style><main><header><strong>◒ &nbsp; SOLFALL &nbsp; / &nbsp; POWERED LINES</strong><small>Private results</small></header>
${owner?`<h1>Factory performance</h1><p id="note" role="status">Loading reports…</p>
<section><label>Stage<select id="stage"><option>5000</option><option>1000</option><option>250</option><option>50</option><option>workshop</option><option>valley</option></select></label>
<label>Resolution<select id="size"><option value="">All sizes</option></select></label>
<label>CPU or graphics adapter<input id="search" type="search" placeholder="Filter hardware"></label><button id="refresh">Refresh</button></section>
<section id="stats" style="margin-top:22px"></section>
<h2>Hardware comparisons</h2><p>Median engine updates per second, grouped by build, hardware, resolution and graphics. Longer bars are faster.</p><div id="groups"></div>
<h2>Individual runs</h2><p>Open a run for stage details. Amber flags mark engine updates below 30/s or simulation below 19.9 ticks/s. Engine updates do not measure displayed FPS. Reports are self-submitted.</p>
<div id="runs"></div><script src="/dashboard.js" defer></script>`:`<h1>Benchmark results</h1><p>Only the project owner can view submitted reports. Testers can submit from the Windows benchmark after reviewing the data.</p><a href="/signin-with-chatgpt?return_to=%2F">Owner sign-in with ChatGPT</a>`}
</main></html>`;
}

function dashboard(){
  const el=id=>document.getElementById(id);
  const add=(parent,tag,text)=>{const node=document.createElement(tag);node.textContent=text;parent.append(node);return node};
  const fmt=n=>n==null?"—":n.toFixed(1);
  const median=values=>{const v=values.filter(Number.isFinite).sort((a,b)=>a-b);return v.length?(v[Math.floor(v.length/2)]+v[Math.floor((v.length-1)/2)])/2:null};
  let reports=[];
  const size=r=>r.width+" × "+r.height;
  const hardware=h=>[h.cpu.trim(),...h.graphics_adapters,h.ram_gib+" GiB"].join(" · ");
  function render(){
    const stage=el("stage").value;
    const rows=[];
    for(const p of reports){
      const r=p.results.find(s=>s.stage===stage);
      if(r && (!el("size").value || size(r)===el("size").value)
        && hardware(p.hardware).toLowerCase().includes(el("search").value.toLowerCase().trim())) rows.push({p,r});
    }
    el("note").textContent=reports.length?rows.length+" matching runs out of "+reports.length+" reports.":"No submissions yet. Results will appear here after a tester chooses Send.";
    if(reports.length>=1900)el("note").textContent+=" Storage nearly full (2,000 reports). Delete older reports to free space.";
    for(const id of ["stats","groups","runs"])el(id).replaceChildren();
    for(const [name,value] of [["Updates / s",fmt(median(rows.map(x=>x.r.engine_fps)))],["Slowest 1% / s",fmt(median(rows.map(x=>x.r.low_1_fps)))],["Factory ticks / s",fmt(median(rows.map(x=>x.r.steps_per_second)))],["Matching runs",rows.length]]){
      const card=add(el("stats"),"article","");add(card,"small",name);add(card,"b",value);
    }
    const groups=new Map();
    for(const {p,r} of rows){
      const key=[hardware(p.hardware),size(r),p.graphics,p.build].join(" · ");
      if(!groups.has(key))groups.set(key,[]);
      groups.get(key).push(r.engine_fps);
      const d=add(el("runs"),"details","");
      const summary=add(d,"summary",new Date(p.received*1000).toLocaleString()+" · "+p.hardware.cpu.trim()+" · "+fmt(r.engine_fps)+" updates/s");
      if(r.engine_fps<30 || (r.steps_per_second!=null && r.steps_per_second<19.9))summary.className="warning";
      add(d,"p",key+" · Windows "+p.hardware.windows_build+" · "+p.mode+" · "+p.vsync);
      for(const x of p.results)add(d,"p",x.stage+" · "+size(x)+" · "+x.active_machines+" machines · "+x.units+" units\n"+fmt(x.engine_fps)+" updates/s · slowest 1% "+fmt(x.low_1_fps)+"/s · worst "+fmt(x.worst_ms)+" ms · "+fmt(x.steps_per_second)+" ticks/s · peak "+fmt(x.peak_working_set_mib)+" MiB");
      add(d,"button","Delete report").onclick=async()=>{
        if(!confirm("Permanently delete this entire run?"))return;
        try{const res=await fetch("/results/"+p.id,{method:"DELETE",headers:{"X-Solfall-Action":"delete"}});if(!res.ok)throw Error();await load()}catch{el("note").textContent="Deletion failed. Refresh and retry."}
      };
    }
    const sorted=[...groups].map(([label,v])=>({label,n:v.length,m:median(v)})).sort((a,b)=>b.m-a.m);
    for(const g of sorted){
      const div=add(el("groups"),"div",g.label);
      add(div,"small",fmt(g.m)+" updates/s · "+g.n+" run"+(g.n===1?"":"s"));
      const bar=add(div,"meter","");bar.max=sorted[0].m;bar.value=g.m;
    }
  }
  async function load(){
    try{
      const res=await fetch("/results");if(!res.ok)throw Error();
      reports=await res.json();
      const prior=el("size").value;
      el("size").replaceChildren(new Option("All sizes",""));
      for(const s of new Set(reports.flatMap(p=>p.results.map(size)))) el("size").add(new Option(s,s));
      el("size").value=prior;
      if(reports.length&&!reports.some(p=>p.results.some(r=>r.stage===el("stage").value)))el("stage").value=reports[0].results.at(-1).stage;
      render();
    }catch{el("note").textContent="Could not load reports. Sign in again or retry."}
  }
  for(const id of ["size","search","stage"])el(id).oninput=render;
  el("refresh").onclick=load;
  load();
}
