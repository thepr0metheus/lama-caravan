"""#787. A lane with no bar says why, and the words are read whole: a shelf whose disk the scout did not measure, a card or RAM it does not report.

The page and its modules are real (test_js_machine_rack.py). A node test sees the words. Whether they are cut, and whether something lies on
them, is measured here, at every width where the rack lays its lanes another way: what is under the middle of each piece of the warning, and
what is under the words of the bar's row.
"""
import json


class RackUnmeasured:
    widths = (1440, 1280, 1024, 930, 660, 390, 340)
    languages = ("ru", "en", "de", "es", "zh", "ar")
    # What nobody said → the lanes that must say it, in their order: both shelves, the second one alone, a card and RAM, a machine before its first report.
    cases = {
        "both shelves": ("node.modelCache.disk=node.modelCache.work.disk=null", ["cache", "work"]),
        "the second shelf": ("node.modelCache.work.disk=null", ["work"]),
        "a card and RAM": ("Object.assign(node.gpus[1],{memoryTotalMiB:null,memoryUsedMiB:null,memoryFreeMiB:null});node.cpu.ram={}", ["gpu-1", "ram"]),
        "a machine that waits": ("Object.assign(node,{role:'host',waiting:true,gpus:[],cpu:{},modelCache:null})", ["ram"]),
    }

    fixture = """(()=>{
      const G=2**30;
      window.settled=()=>new Promise(done=>requestAnimationFrame(()=>requestAnimationFrame(done)));
      // The lanes that say something: whether their words are cut, and what lies on them. An element that lets the pointer through covers words as well.
      window.said=()=>{
        const all=[...document.querySelectorAll('.machine-rack-lanes, .machine-rack-lanes *')], was=all.map(e=>e.style.pointerEvents);
        all.forEach(e=>{e.style.pointerEvents='auto'});
        const pieces=el=>{const r=document.createRange();r.selectNodeContents(el);return [...r.getClientRects()].filter(p=>p.width>0)};
        const seen=el=>pieces(el).filter(p=>p.top<el.getBoundingClientRect().bottom-1)
          .every(p=>[.02,.2,.4,.5,.6,.8,.98].every(at=>document.elementFromPoint(p.left+p.width*at,p.top+p.height/2)===el));
        const whole=el=>el.scrollHeight<=el.clientHeight&&el.scrollWidth<=el.clientWidth;
        const lanes=[...document.querySelectorAll('.machine-rack-lanes .ui-lane')].map(lane=>{
          const w=lane.querySelector('.rack-warning'), c=lane.querySelector('.train-caption'), key=lane.querySelector('.rack-disk-key b');
          const row=lane.getBoundingClientRect(), box=w.getBoundingClientRect();
          return {id:lane.dataset.tId,bar:!!lane.querySelector('.ui-lane-bar'),free:key?key.innerText:null,warning:w.textContent,
            whole:!w.textContent||whole(w)&&seen(w)&&box.left>=row.left&&box.right<=row.right, caption:c?c.textContent:null, read:!c||seen(c)}});
        all.forEach((e,i)=>{e.style.pointerEvents=was[i]});
        return lanes};
      // A build whose experts lie on the disk: its forecast is written on the shelf's own row.
      window.onDisk=()=>pendingPlan({parts:[{kind:'part',aliasId:'wave0',name:'Experts',part:{unit:'GiB'},bytes:72*G,now:{place:'ssd'},
          places:[{place:'card',card:0,may:true,takesValue:false},{place:'ram',may:true,takesValue:true},{place:'ssd',may:true,takesValue:false}]}],
        train:{engineId:'E1',config:{...node.servers[0].slotConfig},values:{wave0:'30'},changes:[],changedBytes:0,layout:{cards:[0],primary:0,modes:[]},
          memory:{modelBytes:90*G,residentExpertsBytes:0,ramWeightsBytes:0,ramCacheBytes:0,cards:[{card:0,weightsBytes:18*G,cacheBytes:G,totalBytes:19*G,shortGiB:0,freeMiB:21000}]}}});
    })()"""

    def __init__(self, rack):
        self.rack = rack
        self.c = rack.c

    @classmethod
    def run_cases(cls, make, url):
        for name, (change, silent) in {**cls.cases, "a forecast": (cls.cases["both shelves"][0], ["cache", "work"]), "a late report": (None, None)}.items():
            rack = make()
            rack.c.open(url)
            try:
                case = cls(rack)
                rack.prepare(cls.widths[0])
                rack.c.eval(cls.fixture)
                if change is None:
                    case.late()
                else:
                    case.whole(name, change, silent)
                print("OK", "unmeasured", name, flush=True)
            finally:
                rack.c.call("Page.close")

    def whole(self, name, change, silent):
        self.c.eval(f"{change};draw()")
        if name == "a forecast":
            self.c.eval("selectCell('c1');onDisk()")
        for lang in self.languages:
            self.c.eval(f"setLang('{lang}').then(draw)")
            for width in self.widths:
                self.c.call("Emulation.setDeviceMetricsOverride", dict(width=width, height=900, deviceScaleFactor=1, mobile=False))
                self.c.eval("settled()")
                lanes = {lane["id"]: lane for lane in self.c.eval("said()")}
                at = (name, lang, width, json.dumps(lanes, ensure_ascii=False))
                assert [one for one, lane in lanes.items() if lane["warning"]] == silent, at
                assert all(lanes[one]["whole"] and lanes[one]["read"] and not lanes[one]["bar"] and lanes[one]["free"] is None for one in silent), at
                # The other shelf was measured: its key stays, and says how much is free.
                assert name != "the second shelf" or "183" in lanes["cache"]["free"] and lanes["cache"]["bar"], at
                assert (name == "a forecast") == (lanes.get("cache", {}).get("caption") is not None), at
                if lang in ("ru", "de"):
                    self.rack.screenshot(f"unmeasured-{name.replace(' ', '-')}-{lang}-{width}")

    def late(self):
        """The disk is measured by a later report, then found full, then not measured again: each report is read by a page that stays as it is."""
        shelves = lambda: [[lane["bar"], lane["free"], bool(lane["warning"]), lane["whole"]] for lane in self.c.eval("said()") if lane["id"] in ("cache", "work")]
        known, unsaid = [True, "Свободно · 183,0\u00a0ГиБ", False, True], [False, None, True, True]
        self.c.eval("window.disk=node.modelCache.disk;window.other={...disk,device:'sda'};node.modelCache.work.disk=other;draw()")
        assert shelves() == [known, known], shelves()
        for step, first, second, expected in (
                ("the first shelf's disk is lost", "null", "other", [unsaid, known]),
                ("the second's too", "null", "null", [unsaid, unsaid]),
                ("a full disk is measured, not unknown", "disk", "{...other,freeBytes:0}", [known, [True, "Свободно · 0,0\u00a0ГиБ", False, True]])):
            self.c.eval(f"node.modelCache.disk={first};node.modelCache.work.disk={second};patch();settled()")
            assert shelves() == expected, (step, shelves())
