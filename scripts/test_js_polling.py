#!/usr/bin/env python3
"""Snapshot of static/js/polling.js — polling for state and monitors.

What's pinned by value. Formats (tok/s with thresholds, compact context
tokens), the live-poll delay (1.5 s), the monitor interval (1..30s from the
input/localStorage). refreshLiveState — the board's topology alone (until
issue #84 it read the checkout chip's /api/project-git on every beat too); an
"in-flight" guard; a failure shows a toast. CheckoutChip — the header's chip
read again when the page comes back into view (the tab shown, the window
focused), one reading at a time, a refusal said, nothing for a page without its
own state. refreshMonitor — the URL by
nvidia-smi's source (a remote host through client-monitor), html or text
with a timestamp, on failure the previous snapshot is kept with a mark.
Merging a monitor series: a full response replaces it, a partial one
(`partial`) appends and trims by the server's retention, incidents use their
own, longer one, the scouts' rows merge by machine; after the first response,
polling continues with `?since=`; an "in-flight" guard and a request timeout
(without it, one stuck request used to kill the cycle until the page
reloaded). Retention — clamped to 60..3600 and a POST. (saveConfig, action,
renderGpuUsers and the client caption went with the controller's own cells
in step 6.9.)

The DOM is the `globalThis.__fields` dict; timers are recorders; stateful
neighbors (`activeView`, `_nvidiaSmiSource`) go through
__stubValues.

Run: python3 scripts/test_js_polling.py
"""
import json
import os
import subprocess
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
sys.path.insert(0, str(Path(__file__).resolve().parent))
from _node import find_node, node_search_paths, probe_args  # noqa: E402
from _js_pins import emit  # noqa: E402

STUBS = ("charts,dialogs,form,llama-edit,remote-cells,version-chip,topology-activity,topology-dnd,topology-render,"
         "cables,cloud,history,favorites,config-locator,onboarding,onboarding-tours,usage-stats,dialog-llamas,"
         "models-page,system-page,memory,command-preview,topology-nodes,topology-modals,routers,topology-proxies,model-meta")

PREAMBLE = r"""
import "./_js_globals.mjs";
import { pathToFileURL } from "node:url";
const st = await import(pathToFileURL(process.env.JS_ROOT + "/state.js").href);
st.setState({ config: { MODEL_FILE: "keep.gguf" } });
st.setTopology({ proxies: [], clients: [], routers: [], assignments: {} });
globalThis.__stubValues = { "topology-render.activeView": "topology", "remote-cells._nvidiaSmiSource": "box-a" };
globalThis.__timers = []; globalThis.setTimeout = (fn, ms) => { globalThis.__timers.push("timeout:" + ms); return 1; }; globalThis.setInterval = (fn, ms) => { globalThis.__timers.push("interval:" + ms); return 2; }; globalThis.clearTimeout = () => {}; globalThis.clearInterval = () => {};
// Модульный _monitorSince переживает пины (как в браузере — страницу): ответ на
// /api/system-monitor?since=N ищется по базовому пути, если точного ключа нет; записанный путь остаётся полным.
const realFetch = globalThis.fetch;
globalThis.fetch = (p, o) => { const full = String(p); const base = full.replace(/\?since=\d+$/, ""); if (!(full in globalThis.__fetchReply) && (base in globalThis.__fetchReply)) globalThis.__fetchReply[full] = globalThis.__fetchReply[base]; return realFetch(p, o); };
const m = await import(pathToFileURL(process.env.JS_ROOT + "/polling.js").href);
const classes = (on = new Set()) => ({ add: (one) => { on.add(one); }, remove: (one) => { on.delete(one); }, toggle() {}, contains: (one) => on.has(one) });
const mkEl = () => ({ textContent: "", innerHTML: "", value: "", listeners: {}, dataset: {}, classList: classes(), addEventListener(t, fn) { (this.listeners[t] ||= []).push(fn); }, querySelector(sel) { return sel === ".system-monitor-status" ? (this.status ||= mkEl()) : null; } });
const F = () => globalThis.__fields;
const calls = () => globalThis.__fetchCalls.map((c) => ({ path: c.path, method: c.method, body: c.body === null ? null : JSON.parse(c.body) }));
const rec = (name) => (...a) => { globalThis.__calls.push([name, a[0] ?? null]); };
const reset = () => { st.setState({ config: { MODEL_FILE: "keep.gguf" }, runtime: { status: { phase: "ready" } } }); st.ui.latestSystemMonitor = null; delete st.ui.topologyProxyFormOpen;
  globalThis.__fields = { toast: mkEl(), monitorNvidia: mkEl(), monitorIntervalNvidia: mkEl(), systemMonitor: mkEl(), systemMonitorRetention: mkEl(), topologyLlamaClientsCount: mkEl() };
  globalThis.__timers.length = 0; globalThis.__calls = []; localStorage.clear(); m.stopSystemMonitor(); m.stopTopologyMonitor();
  for (const pace of [m.MONITOR_PACE, m.TOPOLOGY_PACE, m.ON_DEMAND_PACE]) { pace.reset(); pace.now = () => globalThis.__paceNow; } globalThis.__paceNow = 1000;
  globalThis.__fetchCalls.length = 0; globalThis.__fetchReply = {};
  globalThis.__stubReturns = { "charts.formatEventTime": (v) => (v ? "T" + v : ""), "charts.renderLlamaClientsInnerHtml": () => "<i>clients</i>", "form.readConfigForm": () => ({ MODEL_FILE: "form.gguf", THREADS: "8" }),
    "dialogs.appPrompt": async () => null, "llama-edit.closeConfirmModal": rec("closeConfirmModal"), "topology-activity.proxyTelemetrySummary": () => "tps 12", "topology-activity.refreshTopologyActivityState": rec("refreshTopologyActivityState"),
    "topology-render.refreshTopology": async () => { globalThis.__calls.push(["refreshTopology", null]); }, "topology-render.renderAll": rec("renderAll") };
  globalThis.__stubSetters["version-chip.VersionChip"]({ show: rec("VersionChip.show") }); };
reset();
globalThis.document.querySelector = (sel) => (sel === ".topology-llama-clients-dynamic" ? (globalThis.__clientsDyn ||= mkEl()) : null);
const named = () => globalThis.__calls.map((c) => c[0]);
const MON = (over = {}) => ({ time: 1000, retentionSeconds: 600, incidentRetentionSeconds: 86400, newestSample: 1000, samples: [{ time: 990 }, { time: 1000 }], incidents: [{ time: 500 }, { time: 1640 }], latest: {}, ...over });
// Routing's own loops over a clock of the test's own. The caravan answers but for `away` ms from the moment `left`: nobody is at its address then. What comes of it, in ms
// from `left`: from when to when the page says that nobody answers, and when each of its three questions had its first answer after.
const routingAway = async (left, away) => {
  const real = Object.fromEntries(["setTimeout", "setInterval", "clearTimeout", "clearInterval", "fetch"].map((name) => [name, globalThis[name]])), clock = Date.now, route = window.ROUTER_STANDALONE;
  const jobs = new Map(), said = [], back = {}, till = left + away + 40000;
  const at = (fn, ms, every) => { const id = {}; jobs.set(id, { when: __paceNow + Math.max(0, ms), fn, every }); return id; };  // no number: the page clears timers of the pins before
  const forget = (id) => { jobs.delete(id); };
  const answer = (kind, value) => new Promise((done, fail) => { const gone = __paceNow >= left && __paceNow < left + away;
    at(() => { if (gone) return fail(Object.assign(new TypeError("Failed to fetch"), { data: null })); if (__paceNow > left) back[kind] ??= __paceNow - left; done(value); }, gone ? 5 : 60); });
  try {
    reset(); st.ui.latestOnDemand = null; window.ROUTER_STANDALONE = true; __paceNow = 0; Date.now = () => __paceNow;
    Object.assign(globalThis, { setTimeout: (fn, ms) => at(fn, ms), setInterval: (fn, ms) => at(fn, ms, ms), clearTimeout: forget, clearInterval: forget,
      fetch: (url) => { const groups = String(url).startsWith("/api/on-demand"); return answer(groups ? "groups" : "monitor", { ok: true, status: 200, text: async () => JSON.stringify(groups ? { groups: [] } : MON({ newestSample: 0 })) }); } });
    __stubReturns["topology-render.refreshTopology"] = () => answer("topology", {});
    m.startTopologyMonitor(); m.scheduleLiveRefresh(m.LIVE_REFRESH_MS, m.refreshRoutingState);
    while (jobs.size) {
      const [id, job] = [...jobs].reduce((first, one) => (one[1].when < first[1].when ? one : first));
      __paceNow = job.when; if (job.every) job.when += job.every; else jobs.delete(id);
      job.fn(); for (let turn = 0; turn < 4; turn += 1) await new Promise((done) => setImmediate(done));
      const silent = m.CONTROLLER_SILENCE.since !== null;
      if (silent !== (said.at(-1)?.length === 1)) { if (silent) said.push([__paceNow - left]); else said.at(-1).push(__paceNow - left); }
      if (__paceNow >= till) { m.stopTopologyMonitor(); clearTimeout(m.liveRefreshTimer); }  // what is on its way still comes, or the next page would wait for it
    }
    return { said, back };
  } finally { Object.assign(globalThis, real); Date.now = clock; window.ROUTER_STANDALONE = route; st.ui.latestOnDemand = null; reset(); }
};
const out = {};
"""

PINS = [
    ("routing_group_order", "", '''await (async()=>{
      const fetch=globalThis.fetch, route=window.ROUTER_STANDALONE, latest=st.ui.latestOnDemand;
      const path="/api/on-demand/groups";
      let release;
      const gate=new Promise(done=>{release=done});
      try {
        reset(); window.ROUTER_STANDALONE=true; st.ui.latestOnDemand=null;
        __fetchReply["/api/system-monitor"]=MON({newestSample:0});
        __fetchReply[path]={groups:[]};
        globalThis.fetch=(url,opts)=>{
          const data=fetch(url,opts);
          return url===path?gate.then(()=>data):data;
        };
        const first=m.refreshSystemMonitor();
        await new Promise(done=>setImmediate(done));
        const concurrent=m.refreshTopologyMonitor();
        const pending=[m.MONITOR_PACE.inflight,!!st.ui.latestOnDemand,named().includes("refreshTopologyActivityState")];
        release(); await Promise.all([first,concurrent]);
        return [pending,!!st.ui.latestOnDemand?.answer,named().includes("refreshTopologyActivityState"),calls().map(c=>c.path)];
      } finally { globalThis.fetch=fetch; window.ROUTER_STANDALONE=route; st.ui.latestOnDemand=latest; reset(); }
    })()''', '[[true,false,false],true,true,["/api/system-monitor","/api/on-demand/groups"]]',
     "routing waits for groups before repainting, another monitor cannot duplicate the delayed reading"),
    ("routing_groups_past_a_monitor_that_does_not_answer", "", '''await (async()=>{
      const fetch=globalThis.fetch, clock=Date.now, route=window.ROUTER_STANDALONE, latest=st.ui.latestOnDemand;
      const monitor="/api/system-monitor", groups="/api/on-demand/groups";
      const asked=one=>calls().filter(c=>c.path.startsWith(one)).length;
      const beat=async ms=>{
        __paceNow+=ms; m.refreshTopologyMonitor();
        for (let turn=0; turn<4; turn++) await new Promise(done=>setImmediate(done));
        return [asked(monitor),asked(groups)];
      };
      const opened=reply=>{ reset(); window.ROUTER_STANDALONE=true; st.ui.latestOnDemand=null; __fetchReply={[monitor]:reply,[groups]:{groups:[]}}; };
      try {
        Date.now=()=>__paceNow;
        opened({__status:503,error:"busy"});
        const refused=[];
        for (const ms of [0,1000,1000,4000,1000,1000]) refused.push(await beat(ms));
        opened(MON({newestSample:0}));
        let release;
        const gate=new Promise(done=>{release=done});
        globalThis.fetch=(url,opts)=>{ const data=fetch(url,opts); return String(url).startsWith(monitor)?gate.then(()=>data):data; };
        const late=[await beat(0),await beat(1000),!!st.ui.latestOnDemand?.answer,m.MONITOR_PACE.inflight];
        release(); late.push(await beat(0));
        globalThis.fetch=fetch;
        opened(MON({newestSample:0}));
        const well=[];
        for (const ms of [0,1000,1000,3000]) well.push(await beat(ms));
        return [refused,late,well];
      } finally { globalThis.fetch=fetch; Date.now=clock; window.ROUTER_STANDALONE=route; st.ui.latestOnDemand=latest; reset(); }
    })()''', '[[[1,0],[1,1],[2,1],[3,1],[3,2],[3,2]],[[1,0],[1,1],true,true,[1,1]],[[1,1],[2,1],[3,1],[4,2]]]',
     "#754: every mark of Routing is the groups' — a monitor that refuses or hangs keeps nobody from them: they are asked from the next beat on, "
     "once in five seconds; negative: with a monitor that answers nothing is asked twice"),
    ("machine_groups_beside_the_monitor", "", '''await (async()=>{
      const {BOARD_VIEW:b}=await import(pathToFileURL(process.env.JS_ROOT+"/board-view.js").href);
      const fetch=globalThis.fetch, clock=Date.now, latest=st.ui.latestOnDemand, monitor="/api/system-monitor", groups="/api/on-demand/groups";
      const asked=one=>calls().filter(c=>c.path.startsWith(one)).length;
      const seen=()=>[asked(monitor),asked(groups),!!st.ui.latestOnDemand?.answer];
      const settled=async()=>{ for (let turn=0; turn<4; turn++) await new Promise(done=>setImmediate(done)); };
      const said={};
      try {
        b.machine="box"; Date.now=()=>__paceNow;
        for (const name of ["refreshTopologyMonitor","refreshSystemMonitor"]) {
          const beat=async ms=>{ __paceNow+=ms; void m[name](); await settled(); return seen(); };
          const opened=reply=>{ reset(); st.ui.latestOnDemand=null; __fetchReply={[monitor]:reply,[groups]:{groups:[]}}; __stubReturns["topology-render.patchMachinePage"]=rec("patched"); };
          opened(MON({newestSample:0}));
          let release;
          const gate=new Promise(done=>{release=done});
          globalThis.fetch=(url,opts)=>{ const data=fetch(url,opts); return String(url).startsWith(monitor)?gate.then(()=>data):data; };
          const late=[await beat(0),m.MONITOR_PACE.inflight,named().includes("patched"),await beat(4000)];
          release(); await settled();
          globalThis.fetch=fetch;
          opened({__status:503,error:"busy"});
          const refused=[await beat(0),await beat(1000),await beat(4000)];
          opened(MON({newestSample:0}));
          said[name]=[late,refused,[await beat(0),await beat(1000),await beat(4000)]];
        }
        return said;
      } finally { globalThis.fetch=fetch; Date.now=clock; b.machine=null; st.ui.latestOnDemand=latest; reset(); }
    })()''', json.dumps({name: [[[1, 1, True], True, True, [1, 1, True]], [[1, 1, True], [1, 1, True], [2, 2, True]], [[1, 1, True], [2, 1, True], [3, 2, True]]]
                             for name in ("refreshTopologyMonitor", "refreshSystemMonitor")}, separators=(",", ":")),
     "#772: a machine's page just opened has its groups while the monitor still thinks, and with a monitor that refuses: they waited for its answer, up to 4 s, and were "
     "left out with it; negative: they are asked once in five seconds, however the monitor does"),
    ("machine_group_pace", "", '''await (async()=>{
      const {BOARD_VIEW:b}=await import(pathToFileURL(process.env.JS_ROOT+"/board-view.js").href);
      const path="/api/on-demand/groups", full=path+"?hostId=box&transfers=1";
      const find=document.querySelector, latest=st.ui.latestOnDemand;
      try {
        reset(); b.machine="box"; document.querySelector=s=>s.includes("machine-edge-builds")?{}:find(s);
        const held={groups:[],transferVersion:1};
        st.ui.latestOnDemand={answer:held,at:0};
        __fetchReply[full]={__status:503,error:"busy"};
        const beat=async ms=>{
          __paceNow+=ms; st.ui.latestOnDemand.at=0;
          await Promise.all([m.refreshOnDemand(),m.refreshOnDemand()]);
          return [calls().length,m.ON_DEMAND_PACE.delay(),!!st.ui.latestOnDemand.error];
        };
        const first=await beat(0), kept=st.ui.latestOnDemand.answer===held;
        const early=await beat(9999), second=await beat(1);
        __fetchReply[full]={groups:[],transferVersion:2};
        const recovered=await beat(20000);
        __fetchReply[full]={ok:false,groups:[]};
        const invalid=await beat(5000);
        __fetchReply[full]={groups:[],transferVersion:3};
        const preview=await m.refreshOnDemand("preview");
        return [first,kept,early,second,recovered,invalid,preview,st.ui.latestOnDemand.answer.transferVersion,
                calls().every(c=>c.path===full),m.ON_DEMAND_PACE.delay()];
      } finally { b.machine=null; document.querySelector=find; st.ui.latestOnDemand=latest; reset(); }
    })()''', '[[1,10000,true],true,[1,10000,true],[2,20000,true],[3,5000,false],[4,10000,true],true,3,true,5000]',
     "a held picture does not hide 503 or malformed readings from the pace, a successful preview restores it"),
    ("machine_group_switch", "", '''await (async()=>{
      const {BOARD_VIEW:b}=await import(pathToFileURL(process.env.JS_ROOT+"/board-view.js").href);
      const fetch=globalThis.fetch, latest=st.ui.latestOnDemand;
      let release;
      const gate=new Promise(done=>{release=done});
      try {
        reset(); st.ui.latestOnDemand=null;
        globalThis.fetch=(url,opts)=>{
          __fetchReply[url]={groups:[],host:b.machine};
          const data=fetch(url,opts);
          return calls().length===1?gate.then(()=>data):data;
        };
        b.machine="old";
        const old=m.refreshOnDemand("preview");
        b.machine="new";
        const next=m.refreshOnDemand("preview");
        const before=calls().length;
        release();
        const answers=await Promise.all([old,next]);
        const fresh={answer:{groups:[],host:"newer"}};
        const late=m.refreshOnDemand("preview");
        st.ui.latestOnDemand=fresh;
        return [before,answers,await late,st.ui.latestOnDemand===fresh,calls().map(c=>c.path.split("?")[1])];
      } finally { b.machine=null; globalThis.fetch=fetch; st.ui.latestOnDemand=latest; reset(); }
    })()''', '[1,[false,true],false,true,["hostId=old&transfers=1","hostId=new&transfers=1","hostId=new&transfers=1"]]',
     "join previews only for the same host and never replace a newer reading"),
    ("nonblocking_monitor", "", '''await (async()=>{
      const {BOARD_VIEW:b}=await import(pathToFileURL(process.env.JS_ROOT+"/board-view.js").href);
      const {setTimeout:wait}=await import("node:timers/promises");
      const {CELL_CHAT}=await import(pathToFileURL(process.env.JS_ROOT+"/cell-chat.js").href), brought=CELL_CHAT.page.mounted;
      const fetch=globalThis.fetch, find=document.querySelector;
      const readings=[];
      try {
        b.machine="box"; document.querySelector=s=>s.includes("machine-edge-builds")?{}:find(s);
        for (const monitor of [m.refreshSystemMonitor,m.refreshTopologyMonitor]) {
          reset(); st.ui.latestOnDemand=null;
          __fetchReply["/api/system-monitor"]=MON({newestSample:0});
          __fetchReply["/api/on-demand/groups?hostId=box&transfers=1"]={groups:[],transferVersion:1};
          __stubReturns["topology-render.patchMachinePage"]=rec("patched");
          CELL_CHAT.page.mounted=(doc)=>{ if (doc===document) rec("talk")(); };
          let read;
          globalThis.fetch=(url,opts)=>{
            const data=fetch(url,opts);
            return url.includes("on-demand")?(read=wait(250).then(()=>data)):data;
          };
          const start=performance.now();
          await monitor();
          const elapsed=performance.now()-start;
          const pending=!st.ui.latestOnDemand;
          await read; await new Promise(done=>setImmediate(done));
          console.error("monitor ms",monitor.name,elapsed,"total",performance.now()-start);
          readings.push([pending,!!st.ui.latestSystemMonitor,!!st.ui.latestOnDemand?.answer,named().filter((one)=>["patched","talk"].includes(one))]);
        }
        return readings;
      } finally {
        globalThis.fetch=fetch; document.querySelector=find; b.machine=null; st.ui.latestOnDemand=null; CELL_CHAT.page.mounted=brought; reset();
      }
    })()''', '[[true,true,true,["patched","talk"]],[true,true,true,["patched","talk"]]]',
     "both monitors publish before a delayed preview and the preview paints itself: the block first, then the conversation over it — its words are the groups', though the block is the same (#746)"),

    # Issue #764: the reading of the groups wrote the block of a machine's page over its own beat, whatever the board waited for. A tab of its Power step held down
    # through it was another button when it was let go, and the click never came.
    ("a_press_holds_the_groups_block", "", '''await (async()=>{
      const {BOARD_VIEW:b}=await import(pathToFileURL(process.env.JS_ROOT+"/board-view.js").href);
      const {CELL_CHAT}=await import(pathToFileURL(process.env.JS_ROOT+"/cell-chat.js").href), brought=CELL_CHAT.page.mounted;
      const read=async(held)=>{
        reset(); st.ui.latestOnDemand=null;
        __fetchReply["/api/on-demand/groups?hostId=box&transfers=1"]={groups:[],transferVersion:1};
        __stubReturns["topology-render.pressHeld"]=()=>held;
        for (const name of ["patchMachinePage","applyTopologyUpdate"]) __stubReturns["topology-render."+name]=rec(name);
        await m.refreshOnDemand("preview");
        return named();
      };
      try {
        b.machine="box"; CELL_CHAT.page.mounted=()=>rec("talk")();
        return [await read(true),await read(false)];
      } finally { b.machine=null; st.ui.latestOnDemand=null; CELL_CHAT.page.mounted=brought; reset(); }
    })()''', '[["applyTopologyUpdate","talk"],["patchMachinePage","talk"]]',
     "issue #764: нажатая кнопка блока не заменяется чтением групп: блок ждёт конца нажатия вместе с доской, и щелчок доходит; negative: без нажатия он пишется сразу"),

    ("group_pages", "", '''await (async()=>{
      const path="/api/on-demand/groups", route=window.ROUTER_STANDALONE;
      try {
        reset(); st.ui.latestOnDemand=null; window.ROUTER_STANDALONE=false;
        await m.refreshOnDemand(); await m.refreshOnDemand(true);
        const other=calls().length;
        window.ROUTER_STANDALONE=true;
        __fetchReply[path]={groups:[]};
        await m.refreshOnDemand(); await m.refreshOnDemand();
        const first=calls().length;
        st.ui.latestOnDemand.at=0; await m.refreshOnDemand();
        return [other,first,m.ON_DEMAND_BEAT_MS,calls().map(c=>c.path)];
      } finally { window.ROUTER_STANDALONE=route; st.ui.latestOnDemand=null; reset(); }
    })()''', '[0,1,5000,["/api/on-demand/groups","/api/on-demand/groups"]]',
     "other pages skip group reads, routing still uses a plain read every five seconds"),
    ("machine_groups", "", '''await (async()=>{
      const {BOARD_VIEW:b}=await import(pathToFileURL(process.env.JS_ROOT+"/board-view.js").href);
      const path="/api/on-demand/groups", full=path+"?hostId=box&transfers=1";
      const node={id:"box",lastSeen:100};
      const previous=st.topology;
      const fetch=globalThis.fetch;
      let release;
      try {
        reset(); b.machine="box"; st.setTopology({nodes:[node]}); st.ui.latestOnDemand=null;
        const response=run=>({groups:[{id:"one",hostId:"box",cells:[{cellId:"a",run}]}]});
        __fetchReply[path]=response(); __fetchReply[full]={...response({state:"unknown"}),transferVersion:1};
        const gate=new Promise(done=>{release=done});
        globalThis.fetch=(url,opts)=>{const data=fetch(url,opts);return url===path?gate.then(()=>data):data};
        const closed=m.refreshOnDemand();
        const open=m.refreshOnDemand("preview"), again=m.refreshOnDemand("preview");
        release(); await Promise.all([closed,open,again]);
        const version=st.ui.latestOnDemand.answer.transferVersion;
        st.ui.latestOnDemand.at=0; await m.refreshOnDemand();
        const retained=st.ui.latestOnDemand.answer.groups[0].cells[0].run?.state;
        node.lastSeen++; st.ui.latestOnDemand.at=0; await m.refreshOnDemand();
        const cleared=!st.ui.latestOnDemand.answer.groups[0].cells[0].run;
        await m.refreshOnDemand(true);
        return [calls().map(c=>c.path===path?"plain":c.path===full?"full":c.path),version,retained,cleared];
      } finally {
        globalThis.fetch=fetch; b.machine=null; st.setTopology(previous); st.ui.latestOnDemand=null; reset();
      }
    })()''', '[["plain","full","plain","plain","full"],1,"unknown",true]',
     "one fresh preview for concurrent opening and gesture, retain uncertainty only through old reports, verify writes even when closed"),
    ("group_write_does_not_settle_from_an_earlier_poll", '',
     '''await (async () => {
        const fetch = globalThis.fetch;
        const standalone = window.ROUTER_STANDALONE;
        const latest = st.ui.latestOnDemand;
        const path = "/api/on-demand/groups";
        let release;
        const gate = new Promise((done) => { release = done; });
        globalThis.fetch = (url, options) => {
          const reply = fetch(url, options);
          return calls().length === 1 ? gate.then(() => reply) : reply;
        };
        try {
          window.ROUTER_STANDALONE = true;
          globalThis.__fetchReply[path] = { groups: [{ id: "g1", on: false }] };
          const old = m.refreshOnDemand(true);
          const afterWrite = m.refreshOnDemand(true);
          const before = calls().length;
          globalThis.__fetchReply[path] = { groups: [{ id: "g1", on: true }] };
          release();
          await Promise.all([old, afterWrite]);
          return [before, calls().map((call) => call.path), st.ui.latestOnDemand.answer.groups[0].on];
        } finally {
          globalThis.fetch = fetch;
          window.ROUTER_STANDALONE = standalone;
          st.ui.latestOnDemand = latest;
        }
     })()''',
     '[1,["/api/on-demand/groups","/api/on-demand/groups"],true]',
     "после записи нужен опрос, который начался после неё; запрос, начатый раньше, не блокирует обновление на весь интервал"),
    ("metric_number_and_tps", '', '[m.metricNumber("12.5"), m.metricNumber("x"), m.metricNumber(Infinity), m.formatTps(123.456), m.formatTps(12.345), m.formatTps(1.5), m.formatTps(2), m.formatTps("junk")]', '[12.5,0,0,"123.5","12.35","1.5","2","0"]',
     "число из метрики (мусор и бесконечность — 0); tok/s: ≥100 одна десятичная, ≥10 две, ниже — до трёх без хвостовых нулей"),
    ("format_tps_boundaries", '', '[m.formatTps(100), m.formatTps(99.999), m.formatTps(99.99), m.formatTps(10), m.formatTps(9.9999), m.formatTps(9.999), m.formatTps(0.0001), m.formatTps("abc")]',
     '["100.0","100.00","99.99","10.00","10","9.999","0","0"]',
     "границы tok/s (переехали сюда из строки-сводки маршрута, где скорости больше нет): ровно 100 — одна десятичная; as-is: 99.999 округляется ЗА порог с двумя знаками; 10 — две; as-is: 9.9999 → «10» (хвост срезан); 9.999 — три; as-is: 0.0001 → «0»; мусор — «0», а не «-»"),
    ("format_ctx_tokens", '', '[m.formatCtxTokens(32768), m.formatCtxTokens(12000), m.formatCtxTokens(1500), m.formatCtxTokens(999), m.formatCtxTokens(150000), m.formatCtxTokens(-1), m.formatCtxTokens("x")]', '["32.8k","12k","1.5k","999","150k","—","—"]',
     "компактные токены: k с одной десятичной до 100k, целые от 100k, меньше тысячи — как есть; отрицательное и мусор — прочерк"),
    ("live_refresh_beat", '', '(() => { st.state.runtime = { status: { phase: "running" } }; return [m.LIVE_REFRESH_MS, "liveRefreshDelay" in m]; })()', '[1500,false]', "живой опрос — ровно 1.5 с; negative: пятисекундного такта «одиночный сервер работает» больше нет — сервер ушёл с ячейками контроллера (шаг 6.9)"),
    ("monitor_interval_clamps", '', '(() => { const inp = F().monitorIntervalNvidia; inp.value = "0"; const a = m.monitorIntervalMs("nvidia-smi"); inp.value = "99"; const b = m.monitorIntervalMs("nvidia-smi"); inp.value = "7"; const c = m.monitorIntervalMs("nvidia-smi"); return [a, b, c, m.monitorIntervalMs("other"), m.monitorStorageKey("nvidia-smi")]; })()',
     '[1000,30000,7000,1000,"llamacpp-monitor-interval-nvidia-smi"]', "интервал монитора: 1..30 с в миллисекундах; без инпута — 1 с"),
    ("monitor_interval_save_and_restore", '', '(() => { const inp = F().monitorIntervalNvidia; inp.value = "45"; m.saveMonitorInterval("nvidia-smi"); const a = [inp.value, localStorage.getItem("llamacpp-monitor-interval-nvidia-smi")]; inp.value = "1"; m.restoreMonitorInterval("nvidia-smi"); const b = inp.value; localStorage.setItem("llamacpp-monitor-interval-nvidia-smi", "0"); m.restoreMonitorInterval("nvidia-smi"); return [...a, b, inp.value]; })()',
     '["30","30","30","1"]', "сохранение нормализует и пишет в localStorage; восстановление зажимает снизу единицей"),
    ("board_beat_reads_the_topology_alone", 'globalThis.__fetchReply["/api/project-git"] = { branch: "main", head: "abc1234", dirtyCount: 0, ok: true }; globalThis.__fetchReply["/api/state"] = { config: { MODEL_FILE: "server.gguf" }, projectGit: { branch: "old" }, time: 42 };',
     'await (async () => { await m.refreshLiveState(); return [calls().map((c) => c.path), named(), st.state.projectGit ?? null, st.state.config.MODEL_FILE, m.TOPOLOGY_PACE.inflight]; })()',
     '[[],["refreshTopology"],null,"keep.gguf",false]',
     "живой такт доски читает одну топологию; сторож снят; negative (issue #84): /api/project-git такт больше не спрашивает и чип не перерисовывает "
     "(на живой доске было 17 запросов за 40 с, а git контроллера меняется только выкладкой), и целого /api/state не просит — конфиг формы не тронут"),
    ("board_beat_refused_toasts", 'globalThis.__stubReturns["topology-render.refreshTopology"] = async () => { throw new Error("down"); };',
     'await (async () => { await m.refreshLiveState(); return [F().toast.textContent, m.TOPOLOGY_PACE.inflight, calls().length]; })()', '["down",false,0]',
     "negative: отказ чтения топологии — тост, сторож снят, git не спрошен"),
    ("a_beat_refused_covers_no_answer", 'globalThis.__stubReturns["topology-render.refreshTopology"] = async () => { throw new Error("down"); };',
     'await (async () => { const { toast } = await import(pathToFileURL(process.env.JS_ROOT + "/utils.js").href); const seen = {};'
     ' for (const beat of ["refreshLiveState", "refreshRoutingState"]) { F().toast.classList.remove("show"); toast("Сохранено"); const read = async () => { globalThis.__paceNow += 60000; await m[beat](); return F().toast.textContent; };'
     ' const covered = await read(); F().toast.classList.remove("show"); const said = await read(); toast("Удалено"); seen[beat] = [covered, said, F().toast.textContent, F().toast.classList.contains("show")]; } return seen; })()',
     '{"refreshLiveState":["Сохранено","down","Удалено",true],"refreshRoutingState":["Сохранено","down","Удалено",true]}',
     "#772: the answer of a press stays on the screen: a reading nobody pressed for said a second later that the connection is down, in its place. It is said by the "
     "next failure, once the answer had its time; negative: an answer covers the words of the beat at once"),
    ("nobody_answered_is_said_in_the_page_s_words", '', '''await (async () => {
      const { initLanguage } = await import(pathToFileURL(process.env.JS_ROOT + "/i18n.js").href), { toast } = F(), fetch = globalThis.fetch, chip = new m.CheckoutChip(), seen = {};
      const said = async (read) => { toast.textContent = ""; toast.classList.remove("show"); globalThis.__paceNow += 60000; await read(); return toast.textContent; };
      const { api } = await import(pathToFileURL(process.env.JS_ROOT + "/utils.js").href), answer = (text, status = 200) => async () => ({ ok: status < 400, status, statusText: "Bad Gateway", text });
      const ways = [async () => { throw new TypeError("Failed to fetch"); }, answer(async () => "<html>Bad Gateway</html>", 502), answer(async () => { throw new TypeError("network error"); })];
      __stubReturns["topology-render.refreshTopology"] = () => api("/api/topology");
      try {
        for (const code of ["en", "de", "es", "zh", "ar", "ru"]) { await initLanguage(code); seen[code] = [];
          for (const way of ways) { globalThis.fetch = way; seen[code].push([...new Set([await said(() => chip.read()), await said(m.refreshLiveState)])].join(" | ")); } }
        return seen;
      } finally { globalThis.fetch = fetch; await initLanguage("en"); }
    })()''', '{"en": ["The caravan did not answer", "The caravan did not answer (502)", "The answer broke off"], "de": ["Die Karawane hat nicht geantwortet", "Die Karawane hat nicht geantwortet (502)", "Die Antwort ist abgebrochen"], "es": ["La caravana no respondió", "La caravana no respondió (502)", "La respuesta se cortó"], "zh": ["Caravan 没有响应", "Caravan 没有响应 (502)", "响应中断了"], "ar": ["لم يُجب Caravan", "لم يُجب Caravan (502)", "انقطع الرد"], "ru": ["Караван не ответил", "Караван не ответил (502)", "Ответ оборвался"]}',
     "#772: Караван не отвечает — страница машины и доска говорят это сами, на языке страницы: такт доски, чип при возврате на вкладку, страница посредника вместо ответа; "
     "раньше внизу всплывало «Failed to fetch» браузера. #787: слова ставит сам вопрос к Каравану, оборванный ответ назван оборванным"),
    ("checkout_chip_heard_on_return", '',
     '(() => { const ear = () => ({ hidden: true, on: {}, addEventListener(t, fn) { (this.on[t] ||= []).push(fn); } }); const doc = ear(), win = ear();'
     ' const chip = new m.CheckoutChip(); let reads = 0; chip.read = () => { reads += 1; }; chip.bind(doc, win);'
     ' const fire = (who, t) => (who.on[t] || []).forEach((fn) => fn()); const seen = [];'
     ' fire(doc, "visibilitychange"); seen.push(reads); doc.hidden = false; fire(doc, "visibilitychange"); seen.push(reads); fire(win, "focus"); seen.push(reads);'
     ' return [Object.keys(doc.on), Object.keys(win.on), seen]; })()',
     '[["visibilitychange"],["focus"],[0,1,2]]',
     "чип ветки читается при возврате на страницу: вкладку показали снова — чтение, окно получило фокус (вернулись из терминала после выкладки) — чтение; "
     "negative: вкладку спрятали — чтения нет"),
    ("checkout_chip_reads_the_chip", 'globalThis.__fetchReply["/api/project-git"] = { branch: "release", head: "abc1234", dirtyCount: 0, ok: true };',
     'await (async () => { const chip = new m.CheckoutChip(); await chip.read(); return [calls().map((c) => c.path), st.state.projectGit.branch, named(), chip.reading]; })()',
     '[["/api/project-git"],"release",["VersionChip.show"],false]',
     "чтение чипа — один маленький запрос /api/project-git: ветка в состоянии страницы, чип перерисован, сторож снят"),
    ("checkout_chip_one_reading_at_a_time", 'globalThis.__fetchReply["/api/project-git"] = { branch: "release", ok: true };',
     'await (async () => { const chip = new m.CheckoutChip(); await Promise.all([chip.read(), chip.read()]); const both = calls().length; await chip.read(); return [both, calls().length]; })()',
     '[1,2]',
     "показ вкладки и фокус окна приходят вместе — это одно чтение, пока оно в пути; negative: следующий возврат читает снова"),
    ("checkout_chip_refused_says_so", 'globalThis.__fetchReply["/api/project-git"] = { __status: 500, error: "down" };',
     'await (async () => { const chip = new m.CheckoutChip(); await chip.read(); return [F().toast.textContent, chip.reading, named(), st.state.projectGit ?? null]; })()',
     '["down",false,[],null]',
     "negative: отказ сказан тостом, сторож снят, чип не перерисован прежним значением как новым"),
    ("checkout_chip_without_state_reads_nothing", 'globalThis.__fetchReply["/api/project-git"] = { branch: "release", ok: true }; st.setState(null);',
     'await (async () => { const chip = new m.CheckoutChip(); await chip.read(); return [calls().length, named()]; })()',
     '[0,[]]',
     "negative: страница без своего состояния (/api/state не пришёл) чип не читает — его шапка говорит сборку из /health"),
    ("routing_beat_reads_the_topology_alone", 'globalThis.__topologyReads = 0; globalThis.__stubReturns["topology-render.refreshTopology"] = async () => { globalThis.__topologyReads++; };',
     'await (async () => { await m.refreshRoutingState(); return [globalThis.__topologyReads, calls().map((c) => c.path)]; })()', '[1,[]]',
     "такт Маршрутизации читает топологию (1.3.691); negative: git-чипа у страницы нет, и /api/project-git он не спрашивает"),
    ("routing_beat_refused_says_so_and_goes_on", 'globalThis.__stubReturns["topology-render.refreshTopology"] = async () => { throw new Error("controller is down"); };',
     'await (async () => { globalThis.__again = 0; await m.refreshRoutingState(); const toast = F().toast.textContent; globalThis.__stubReturns["topology-render.refreshTopology"] = async () => { globalThis.__again++; };'
     ' await m.refreshRoutingState(); const waiting = globalThis.__again; globalThis.__paceNow += m.TOPOLOGY_PACE.delay(); await m.refreshRoutingState(); return [toast, waiting, globalThis.__again, m.TOPOLOGY_PACE.delay()]; })()',
     '["controller is down",0,1,1500]',
     "negative: отказ сказан тостом; следующий такт ждёт вдвое дольше (#735: медленный контроллер не засыпают вопросами), "
     "после ожидания читает снова — отказ не оставляет чтение занятым, ответ возвращает такт 1,5 с"),
    ("routing_says_since_when_nobody_answers", '', '''await (async () => {
      const route = window.ROUTER_STANDALONE, nobody = async () => { throw Object.assign(new TypeError("Failed to fetch"), { data: null }); }, { CONTROLLER_SILENCE } = m;
      const drawn = () => named().filter((name) => name === "refreshTopologyActivityState").length;
      const beat = async (ms) => { __paceNow += ms; await m.refreshRoutingState(); await m.refreshTopologyMonitor(); return [CONTROLLER_SILENCE.since, drawn()]; };
      try {
        window.ROUTER_STANDALONE = true; __fetchReply = { "/api/system-monitor": MON({ newestSample: 0 }), "/api/on-demand/groups": { groups: [] } };
        const well = await beat(0), fetch = globalThis.fetch;
        __stubReturns["topology-render.refreshTopology"] = nobody; globalThis.fetch = nobody;
        const silent = [];
        try { for (const ms of [1000, 10000, 9999, 12001, 1000]) silent.push(await beat(ms)); } finally { globalThis.fetch = fetch; }
        const toast = F().toast.textContent, due = m.MONITOR_PACE.due();
        __stubReturns["topology-render.refreshTopology"] = async () => {};
        m.TOPOLOGY_PACE.wake(); await m.refreshRoutingState(); const first = CONTROLLER_SILENCE.since, missed = m.MONITOR_PACE.misses; await m.refreshTopologyMonitor();
        return [well, silent, toast, due, first, missed, m.MONITOR_PACE.misses];
      } finally { window.ROUTER_STANDALONE = route; st.ui.latestOnDemand = null; reset(); }
    })()''', '[[null,1],[[null,1],[null,1],[null,1],[2000,2],[2000,3]],"",false,null,4,0]',
     "#772: контроллер не отвечает дольше 20 с — Маршрутизация знает, с какого вопроса, и рисует себя своим тактом; слова браузера «Failed to fetch» поверх страницы не всплывают; "
     "он ответил о доске — тишины нет, а нагрузку читают на следующем же такте; negative: 10 и 19,999 с тишины — ещё не тишина, а срок чтения нагрузки без этого не вышел бы"),
    ("routing_says_nothing_of_a_short_absence", '', '''await (async () => { const seen = {};
      for (const away of [9, 13, 15, 17, 19, 25]) { const pages = []; for (const left of [10000, 10700, 11400]) pages.push(await routingAway(left, away * 1000));
        seen[away] = [pages.map(({ said }) => said.map((span) => span.map((ms) => Math.floor(ms / 1000)))), pages.every(({ back }) => Math.max(...Object.values(back)) - Math.min(...Object.values(back)) < 1500)]; }
      return seen; })()''', '{"9":[[[],[],[]],false],"13":[[[],[],[]],true],"15":[[[],[],[]],true],"17":[[[],[],[]],true],"19":[[[],[],[]],true],"25":[[[[21,34]],[[21,33]],[[22,33]]],true]}',
     "#772: Караван не отвечал 9, 13, 15, 17 и 19 с, с трёх разных моментов такта, — Маршрутизация об этом не говорит ни до его первого ответа, ни после; не отвечал 25 с — говорит, "
     "когда и через 20 с вопрос остался без ответа, и до первого ответа; после 10 с тишины первый ответ приносит остальные два за 1,5 с; negative: после 9 с они ждут свой срок"),
    ("an_answer_to_a_press_is_the_controller's_too", '', '''await (async () => { const route = window.ROUTER_STANDALONE;
      const pressed = async (ms) => { reset(); st.ui.latestOnDemand = null; __fetchReply = { "/api/on-demand/groups": { groups: [] } };
        for (const wait of [0, 3000, 6000]) { __paceNow += wait; await m.TOPOLOGY_PACE.poll(async () => { throw new Error("gone"); }).catch(() => {}); }
        __paceNow += ms; const before = m.TOPOLOGY_PACE.due(); await m.refreshOnDemand(true); return [before, m.TOPOLOGY_PACE.due()]; };
      try { window.ROUTER_STANDALONE = true; return [await pressed(1000), await pressed(999)]; } finally { window.ROUTER_STANDALONE = route; st.ui.latestOnDemand = null; reset(); }
    })()''', '[[false,true],[false,false]]',
     "#772: 10 с тишины, и Караван ответил на нажатие, которое перечитало группы, — доску читают сразу; negative: тишина была короче — она ждёт свой срок"),
    ("the_board_is_read_at_once_when_the_controller_is_back", '', '''await (async () => {
      const real = globalThis.setTimeout, waits = []; globalThis.setTimeout = (fn, ms) => { waits.push(ms); return 0; };
      const back = async (ms) => { reset(); waits.length = 0; m.scheduleLiveRefresh(30000, async () => {}); await m.MONITOR_PACE.poll(async () => { throw new Error("gone"); }).catch(() => {});
        __paceNow += ms; await m.MONITOR_PACE.poll(async () => ({})); return [...waits]; };
      try { return [await back(25000), await back(10000), await back(9999)]; } finally { globalThis.setTimeout = real; reset(); }
    })()''', '[[30000,0],[30000,0],[30000]]',
     "#772: после 10 с тишины и дольше первым ответило чтение нагрузки — доска, что ждала бы ещё до 30 с, читается сразу; negative: тишина была короче — она ждёт свой срок"),
    ("routing_beat_one_reading_at_a_time", 'globalThis.__topologyReads = 0; globalThis.__stubReturns["topology-render.refreshTopology"] = async () => { globalThis.__topologyReads++; };',
     'await (async () => { const first = m.refreshRoutingState(); const second = m.refreshRoutingState(); await Promise.all([first, second]); const both = globalThis.__topologyReads; await m.refreshRoutingState(); return [both, globalThis.__topologyReads]; })()', '[1,2]',
     "пока чтение в пути, второе не выходит (медленный контроллер не копит очередь); negative: следующее после него читает"),
    ("a_beat_keeps_its_reading", 'globalThis.__beatReads = 0;',
     'await (async () => { const fired = []; const real = globalThis.setTimeout; globalThis.setTimeout = (fn, ms) => { fired.push([fn, ms]); return 0; }; try { m.scheduleLiveRefresh(250, async () => { globalThis.__beatReads++; }); await fired[0][0](); await fired[1][0](); } finally { globalThis.setTimeout = real; } return [fired.map((f) => f[1]).slice(0, 3), globalThis.__beatReads]; })()', '[[250,1500,1500],2]',
     "такт, запланированный со своим чтением, повторяет именно его с шагом 1,5 с; negative: он не сползает на чтение главной доски"),
    ("live_beat_waits_longer_after_a_failure", 'globalThis.__stubReturns["topology-render.refreshTopology"] = async () => { throw new Error("busy"); };',
     'await (async () => { const fired = []; const real = globalThis.setTimeout; globalThis.setTimeout = (fn, ms) => { fired.push([fn, ms]); return 0; };'
     # The beat's timers alone: a toast hides itself by a timer of its own.
     ' const beats = () => fired.filter(([fn]) => fn.constructor.name === "AsyncFunction");'
     ' try { m.scheduleLiveRefresh(250, m.refreshRoutingState); await beats()[0][0](); await beats()[1][0](); globalThis.__paceNow += 3000; await beats()[2][0]();'
     ' globalThis.__stubReturns["topology-render.refreshTopology"] = async () => {}; globalThis.__paceNow += 6000; await beats()[3][0](); } finally { globalThis.setTimeout = real; }'
     ' return beats().map((f) => f[1]); })()',
     '[250,3000,3000,6000,1500]',
     "#735: такт картины после отказа ждёт вдвое дольше (1,5 → 3 → 6 с), такт до конца ожидания не читает; ответ возвращает 1,5 с"),
    ("monitor_backs_off_after_a_failure", 'globalThis.__fetchReply["/api/system-monitor"] = { __status: 503, error: "the controller is busy" };',
     'await (async () => { const seen = []; const step = async (ms) => { globalThis.__paceNow += ms; await m.refreshSystemMonitor(); seen.push([calls().length, m.MONITOR_PACE.delay()]); };'
     ' await step(0); await step(1000); await step(1000); await step(4000);'
     # A new object: the fetch shim keeps the answer it copied under the full path of ?since=.
     ' globalThis.__fetchReply = { "/api/system-monitor": MON() }; await step(8000); await step(0);'
     ' return [seen, F().systemMonitor.status.textContent]; })()',
     '[[[1,2000],[1,2000],[2,4000],[3,8000],[4,1000],[5,1000]],"Refresh failed: the controller is busy"]',
     "#735: монитор после отказа «занят» ждёт 2, потом 4, потом 8 с и до того не спрашивает; ответ возвращает такт 1 с"),
    ("monitor_wait_tops_at_thirty_seconds", 'globalThis.__fetchReply["/api/system-monitor"] = { __status: 504, error: "slow" };',
     'await (async () => { const waits = []; for (let i = 0; i < 7; i++) { await m.refreshSystemMonitor(); waits.push(m.MONITOR_PACE.delay()); globalThis.__paceNow += 30000; } return [waits, calls().length]; })()',
     '[[2000,4000,8000,16000,30000,30000,30000],7]',
     "#735: ожидание растёт вдвое до 30 с и дальше не растёт — открытая страница всё равно спрашивает дважды в минуту"),
    ("on_demand_waits_after_a_failure_but_not_a_forced_read", 'globalThis.__fetchReply["/api/on-demand/groups"] = { __status: 503, error: "busy" };',
     'await (async () => { const standalone = window.ROUTER_STANDALONE; window.ROUTER_STANDALONE = true; const latest = st.ui.latestOnDemand;'
     ' try { st.ui.latestOnDemand = { answer: { groups: [] }, at: 0 }; await m.refreshOnDemand(); const a = calls().length; await m.refreshOnDemand(); const b = calls().length;'
     ' await m.refreshOnDemand(true); return [a, b, calls().length, m.ON_DEMAND_PACE.delay()]; } finally { window.ROUTER_STANDALONE = standalone; st.ui.latestOnDemand = latest; } })()',
     '[1,1,2,10000]',
     "#735: после отказа групп по запросу такт ждёт (5 → 10 с), хотя прежний ответ старый; negative: чтение после записи оператора (force) не ждёт"),
    ("schedule_live_refresh", '', '(() => { m.scheduleLiveRefresh(); m.scheduleLiveRefresh(250); return [...globalThis.__timers]; })()', '["timeout:1500","timeout:250"]', "планирование: такт 1.5 с или заданная задержка"),
    ("groups_before_machine_draw", '',
     """await (async()=>{
       const {BOARD_VIEW:b}=await import(pathToFileURL(process.env.JS_ROOT+"/board-view.js").href);
       const held=st.ui.latestOnDemand;
       try {
         b.machine="box"; st.ui.latestOnDemand=null;
         const reads=[];
         __fetchReply["/api/state"]={config:{}};
         __fetchReply["/api/on-demand/groups"]={groups:[{id:"g1"}]};
         __stubReturns["topology-render.renderAll"]=()=>reads.push(st.ui.latestOnDemand?.answer?.groups[0]?.id);
         await m.loadState();
         return reads;
       } finally { b.machine=null; st.ui.latestOnDemand=held; }
     })()""", '["g1"]', "#772: the first machine drawing knows its groups"),
    ("load_state", 'globalThis.__fetchReply["/api/state"] = { config: { X: "1" }, appVersion: "9" };', 'await (async () => { await m.loadState(); return [st.state.appVersion, named(), [...globalThis.__timers]]; })()', '["9",["renderAll"],["timeout:1500"]]', "первая загрузка: состояние целиком, полная перерисовка, опрос запланирован"),
    ("single_server_writes_gone", '', '["saveConfig", "action", "renderLiveCards", "tokenSpeedState"].filter((k) => k in m)', '[]',
     "negative: ни сохранения формы одиночного сервера (/api/config с рестартом), ни его старт/стоп (/api/action), ни их карточек — ушли с ячейками контроллера (шаг 6.9)"),
    ("monitor_remote_source_url_and_html", 'globalThis.__fetchReply["/api/topology/client-monitor?hostId=box-a&kind=nvidia-smi"] = { time: 1700000000, source: "box-a", html: "<b>smi</b>" };',
     'await (async () => { await m.refreshMonitor("nvidia-smi"); const h = F().monitorNvidia.innerHTML; return [calls()[0].path, h.includes("monitor-stamp"), h.includes("] box-a</span>"), h.endsWith("<b>smi</b>"), m.monitorInflight["nvidia-smi"]]; })()',
     '["/api/topology/client-monitor?hostId=box-a&kind=nvidia-smi",true,true,true,false]', "nvidia-smi с удалённым источником идёт через client-monitor хоста; html-ответ с меткой времени и источником"),
    ("monitor_text_output_and_no_output", '', 'await (async () => { globalThis.__fetchReply["/api/topology/client-monitor?hostId=box-a&kind=nvidia-smi"] = { output: "GPU 0" }; await m.refreshMonitor("nvidia-smi"); const a = F().monitorNvidia.textContent; globalThis.__fetchReply["/api/topology/client-monitor?hostId=box-a&kind=nvidia-smi"] = {}; await m.refreshMonitor("nvidia-smi"); return [a.endsWith("nvidia-smi\\n\\nGPU 0"), F().monitorNvidia.textContent.endsWith("no output")]; })()',
     '[true,true]', "текстовый ответ — с меткой и именем монитора; пустой — «no output»"),
    ("monitor_failure_keeps_snapshot", '', 'await (async () => { globalThis.__fetchReply["/api/topology/client-monitor?hostId=box-a&kind=nvidia-smi"] = { output: "GPU 0" }; await m.refreshMonitor("nvidia-smi"); F().monitorNvidia.textContent = "[t] box-a\\n\\nGPU 0"; F().monitorNvidia.innerHTML = "PREV"; globalThis.__fetchReply["/api/topology/client-monitor?hostId=box-a&kind=nvidia-smi"] = { __status: 502, error: "scout down" }; await m.refreshMonitor("nvidia-smi"); const h = F().monitorNvidia.innerHTML; return [/^<span class="monitor-stamp">\\[[^\\]]+\\] Refresh failed: scout down\\. The data below is older<\\/span>/.test(h), h.endsWith("PREV")]; })()',
     '[true,true]', "отказ при живом снимке — пометка с причиной и прежний снимок ниже"),
    ("monitor_failure_without_snapshot", 'globalThis.__fetchReply["/api/topology/client-monitor?hostId=box-a&kind=nvidia-smi"] = { __status: 502, error: "scout down" };', 'await (async () => { F().monitorNvidia.textContent = "hover to start"; await m.refreshMonitor("nvidia-smi"); return F().monitorNvidia.textContent; })()', '"scout down"', "negative: отказ без снимка — просто причина"),
    ("monitor_unknown_kind_and_inflight", '', 'await (async () => { await m.refreshMonitor("other"); const a = calls().length; m.monitorInflight["nvidia-smi"] = true; await m.refreshMonitor("nvidia-smi"); m.monitorInflight["nvidia-smi"] = false; return [a, calls().length]; })()', '[0,0]', "negative: неизвестный монитор и запрос в полёте — ни одного запроса"),
    ("start_stop_monitor", '', '(() => { F().monitorIntervalNvidia.value = "3"; m.startMonitor("nvidia-smi"); const a = [...globalThis.__timers]; m.stopMonitor("nvidia-smi"); m.startMonitor(""); return [a, m.monitorState["nvidia-smi"], globalThis.__timers.length]; })()', '[["interval:3000"],null,1]', "старт монитора — интервал из настройки, стоп — обнуление; пустой вид — ничего"),
    ("start_monitor_system_routes_to_series", 'globalThis.__fetchReply["/api/system-monitor"] = MON();', 'await (async () => { m.startMonitor("system"); await new Promise((r) => setImmediate(r)); return [[...globalThis.__timers], calls()[0].path.startsWith("/api/system-monitor")]; })()', '[["interval:1000"],true]', "монитор «system» — это серия: опрос раз в секунду"),
    ("system_monitor_full_then_partial_merge", 'globalThis.__fetchReply["/api/system-monitor"] = MON();',
     'await (async () => { await m.refreshSystemMonitor(); const a = [calls()[0].path.startsWith("/api/system-monitor"), st.ui.latestSystemMonitor.samples.length]; globalThis.__fetchReply["/api/system-monitor?since=1000"] = MON({ partial: true, time: 1650, newestSample: 1650, samples: [{ time: 1650 }], incidents: [] }); await m.refreshSystemMonitor(); const s = st.ui.latestSystemMonitor; return [...a, calls()[1].path, s.samples.map((x) => x.time), "tokenGenSamples" in s, s.incidents.map((x) => x.time), s.partial]; })()',
     '[true,2,"/api/system-monitor?since=1000",[1650],false,[500,1640],true]',
     "серия: первый ответ целиком; дальше ?since=; частичный ответ дописывается и режется по retention (600 с от 1650 → 990 и 1000 выпали), инциденты — старый и свежий — остаются: их режут по СВОЕМУ retention (сутки), не по окну сэмплов; negative: серии tokenGenSamples (скорости одиночного сервера контроллера) больше нет — склейка её не заводит"),
    ("host_rows_merge",
     '',
     '[m.mergeHostRows({ "box-a": [{ t: 1 }, { t: 2 }] }, { "box-a": [{ t: 2 }, { t: 3 }], "box-b": [{ t: 7 }] }), m.mergeHostRows({ "box-a": [{ t: 1 }, { t: 5 }] }, { "box-a": [{ t: 700 }] }, 600), m.mergeHostRows(null, null)]',
     '[{"box-a":[{"t":1},{"t":2},{"t":3}],"box-b":[{"t":7}]},{"box-a":[{"t":700}]},{}]',
     "строки машин доливаются по каждой своей: повтор не дублируется, новая машина приходит вся; держатся 10 минут по её собственным часам"),
    ("hosts_held",
     '',
     '[m.hostsHeld({ "box-a": [{ t: 1 }, { t: 1002 }], "box-b": [{ t: 5 }], "box-c": [] }), m.hostsHeld(null)]',
     '["box-a:1002,box-b:5",""]',
     "что у доски есть по каждой машине — последняя строка; пустая машина не называется: её пришлют целиком"),
    ("system_monitor_asks_hosts_since",
     'globalThis.__fetchReply["/api/system-monitor"] = MON({ hosts: { "box-a": [{ t: 5000 }] } });',
     'await (async () => { await m.refreshSystemMonitor(); const url = "/api/system-monitor?since=1000&hostsSince=" + encodeURIComponent("box-a:5000"); globalThis.__fetchReply[url] = MON({ partial: true, time: 1001, newestSample: 1001, samples: [], incidents: [], hosts: { "box-a": [{ t: 5001 }], "box-b": [{ t: 9 }] } }); await m.refreshSystemMonitor(); return [calls()[1].path, st.ui.latestSystemMonitor.hosts]; })()',
     '["/api/system-monitor?since=1000&hostsSince=box-a%3A5000",{"box-a":[{"t":5000},{"t":5001}],"box-b":[{"t":9}]}]',
     "следующий опрос называет, что есть по машинам (hostsSince), и доливает ответ; negative: пока машин нет — адрес прежний (см. пины выше)"),
    ("system_monitor_full_replaces", 'globalThis.__fetchReply["/api/system-monitor"] = MON();', 'await (async () => { await m.refreshSystemMonitor(); globalThis.__fetchReply["/api/system-monitor?since=1000"] = MON({ newestSample: 2000, samples: [{ time: 2000 }] }); await m.refreshSystemMonitor(); return [st.ui.latestSystemMonitor.samples.map((x) => x.time), calls().length]; })()', '[[2000],2]', "ответ без partial заменяет серию целиком"),
    ("system_monitor_render_side_effects", 'globalThis.__fetchReply["/api/system-monitor"] = MON();', 'await (async () => { await m.refreshSystemMonitor(); return [named(), globalThis.__clientsDyn?.innerHTML ?? null, F().topologyLlamaClientsCount.textContent]; })()', '[["refreshTopologyActivityState"],null,""]', "на доске после серии: активность пересчитана; negative: блок клиентов llama и их счётчик (одиночного сервера контроллера) не трогаются — их нет на странице с шага 6.9"),
    ("system_monitor_forgets_the_gone_form", 'globalThis.__fetchReply["/api/system-monitor"] = MON(); st.ui.topologyProxyFormOpen = true;', 'await (async () => { await m.refreshSystemMonitor(); return [named().length, st.ui.latestSystemMonitor.samples.length]; })()', '[1,2]', "формы своего порта нет (2026-11-07): старый флаг её открытости доску больше не держит — серия принята, доска пересчитана"),
    ("system_monitor_failure_status", 'globalThis.__fetchReply["/api/system-monitor"] = { __status: 504, error: "slow" };', 'await (async () => { await m.refreshSystemMonitor(); return [F().systemMonitor.status.textContent, m.MONITOR_PACE.inflight]; })()', '["Refresh failed: slow",false]', "negative: отказ серии — статус в панели, сторож снят"),
    ("topology_monitor_guards", 'globalThis.__fetchReply["/api/system-monitor"] = MON();', 'await (async () => { await m.refreshTopologyMonitor(); const a = calls().length; m.startTopologyMonitor(); await new Promise((r) => setImmediate(r)); const b = calls().length; m.startSystemMonitor(); await new Promise((r) => setImmediate(r)); const c = calls().length; await m.refreshTopologyMonitor(); return [a, b, c, calls().length, [...globalThis.__timers], named().length]; })()', '[1,2,3,3,["interval:1000","interval:1000"],3]',
     "опрос доски: идёт, пока нет монитора системы; старт — раз в секунду; при запущенном мониторе системы опрос доски молчит (иначе два цикла тянули бы серию наперегонки)"),
    ("save_retention_clamps_and_posts", 'globalThis.__fetchReply["/api/system-monitor/settings"] = { monitor: MON({ samples: [] }) };', 'await (async () => { const inp = F().systemMonitorRetention; inp.value = "5"; await m.saveSystemMonitorRetention(); const a = [inp.value, calls()[0].body]; inp.value = "9999"; await m.saveSystemMonitorRetention(); return [...a, inp.value, calls()[1].body.retentionSeconds, st.ui.latestSystemMonitor.samples.length]; })()',
     '["60",{"retentionSeconds":60},"3600",3600,0]', "retention серии: зажим 60..3600, POST, монитор из ответа применён"),
    ("controller_monitor_widgets_gone", '', '["renderGpuUsers", "editClientLabel"].filter((k) => k in m)', '[]', "negative: панели «кто на GPU» и подписи клиентов одиночного сервера контроллера больше нет — ни целей на странице, ни вызовов (шаг 6.9)"),
]


_fail = []


def check(cond, msg):
    print(("  ok  " if cond else " FAIL ") + msg)
    if not cond:
        _fail.append(msg)


def main():
    if len(PINS) < 28:
        print(f"js polling FAILED: всего {len(PINS)} пинов — снимок урезан")
        return 1
    node = find_node()
    if node is None:
        print("js polling: SKIPPED — node не найден: " + ", ".join(node_search_paths()))
        return 0

    def blocks(pins, sink):
        return [f"try {{ reset(); {setup}\n  {sink}[{json.dumps(pid)}] = {expr}; }} "
                f"catch (e) {{ {sink}[{json.dumps(pid)}] = {{ __threw: String(e && e.message || e) }}; }}"
                for pid, setup, expr, _exp, _msg in pins]

    # Pins don't depend on each other: the same set run in reverse order
    # must give the same values.
    probe = (PREAMBLE + "\n".join(blocks(PINS, "out")) + "\nconst rev = {};\n"
             + "\n".join(blocks(list(reversed(PINS)), "rev"))
             + emit("{ out, rev }"))
    harness = ROOT / "scripts" / "_js_harness.mjs"
    path = ROOT / "scripts" / ".probe_js_polling.tmp.mjs"
    path.write_text(probe)
    try:
        env = {**os.environ, "JS_ROOT": str(ROOT / "static" / "js"), "JS_STUBS": STUBS,
               "LANG": "en_US.UTF-8", "LC_ALL": "en_US.UTF-8", "TZ": "UTC"}
        run = subprocess.run(
            probe_args(node, harness, path), capture_output=True, text=True, env=env, cwd=ROOT, timeout=120)
    finally:
        path.unlink(missing_ok=True)
    if run.returncode != 0:
        print(run.stdout); print(run.stderr)
        print(f"js polling FAILED: node вышел с кодом {run.returncode}")
        return 1
    for line in run.stderr.splitlines():
        if line.startswith("monitor ms"):
            print(line)
    both = json.loads(run.stdout.strip().splitlines()[-1])
    got, rev = both["out"], both["rev"]
    print("опрос: живое состояние, мониторы, слияние серии, пользователи GPU:")
    for pid, _s, _e, expected, msg in PINS:
        want, have = json.loads(expected), got.get(pid, "\0missing")
        check(have == want, msg if have == want else
              f"{msg}\n        ожидалось {json.dumps(want, ensure_ascii=False)[:200]}"
              f"\n        получено  {json.dumps(have, ensure_ascii=False)[:200]}")
        if have != rev.get(pid, "\0missing"):
            _fail.append(f"пин {pid} зависит от порядка")
    print(f"порядок: {len(PINS)} пинов дают те же значения в обратном порядке" if not _fail else "")
    print()
    if _fail:
        print(f"FAILED ({len(_fail)}):")
        for m in _fail:
            print("  - " + m.splitlines()[0])
        return 1
    print(f"js polling OK: настоящий модуль в node, {len(PINS)} пинов опроса значениями")
    return 0


if __name__ == "__main__":
    sys.exit(main())
