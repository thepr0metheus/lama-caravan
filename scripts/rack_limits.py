"""#653. Whose RAM limits the rack draws, by a real pointer, real keys and a real finger, and where their words stand.

The page and its modules are real (test_js_machine_rack.py); three builds run, each with a soft and a hard limit. What is measured is what a person
sees: a line or a word counts while it is visible, and a reading is watched frame by frame.
"""


class RackLimits:
    windows = ((1877, 952, "ru", False), (1432, 900, "en", False), (1440, 300, "de", False), (393, 852, "ar", True))
    languages = ("ru", "en", "de", "es", "zh", "ar")
    # On a machine of 128 GiB: the words at their lines' ends, both at the lane's end, both at its start, and one past the lane.
    limits = ((88, 96.8), (126, 127.9), (31, 32), (100, 200))

    fixture = """(()=>{
      const G=2**30, limits=(charge,high,max)=>({chargeBytes:charge*G,highBytes:high*G,maxBytes:max*G});
      const run=(cellId,model,card,mib,ram,memory)=>({cellId,phase:"running",status:"running",pid:4000+mib,model,slotConfig:{MODEL_FILE:model+"/Lab/Q4/"+model+".gguf"},
        gpuIndexes:[card],gpuMem:{[card]:mib},ramBytes:ram*G,memory});
      node.cpu.ram.usedGb=45;
      window.held=(high,max)=>{node.servers=[run("c1","Model-A",1,20480,30,limits(30,high,max)),run("c2","Model-B",0,9000,2,limits(2,88,96.8)),run("c3","Model-C",0,4000,1,limits(1,24,26))];draw()};
      window.seen=()=>{
        const box=e=>{const r=e.getBoundingClientRect();return [r.left,r.top,r.right,r.bottom]}, shown=e=>e.checkVisibility({visibilityProperty:true,opacityProperty:true});
        const lines=[...document.querySelectorAll(".ui-lane-limit")].filter(shown), words=[...document.querySelectorAll(".ui-lane-limit-words > span")].filter(shown), places=words.map(box);
        const lane=document.querySelector('[data-t-id="ram"].ui-lane'), bar=box(lane.querySelector(".ui-lane-bar"));
        const drawer=document.querySelector("#machine-edge-builds[data-open] .edge-panel"), covered=drawer?Math.max(0,...places.map(w=>w[2]-box(drawer)[0])):0;
        const next=[...lane.nextElementSibling.querySelectorAll(".ui-lane-label,small,.rack-capacity,.machine-lane-pic,.ui-lane-bar,.rack-facts > *")].filter(shown).map(box);
        const meet=(a,b)=>a[0]<b[2] && a[2]>b[0] && a[1]<b[3] && a[3]>b[1];
        return {owners:[...new Set([...lines,...words.map(e=>e.parentElement)].map(e=>e.dataset.laneOwner))].join("+"),lines:lines.length,words:words.map(e=>e.innerText),covered,
          fits:places.every(w=>w[0]>=bar[0]-.6 && w[2]<=bar[2]+.6 && !meet(w,bar) && !next.some(n=>meet(w,n))) && !(places.length>1 && meet(places[0],places[1]))};
      };
      window.watch=()=>{window.frames=new Set();const tick=()=>{if(!window.frames)return;frames.add(seen().owners);requestAnimationFrame(tick)};requestAnimationFrame(tick)};
      held(88,96.8);
    })()"""

    def __init__(self, rack):
        self.rack = rack
        self.c = rack.c

    @classmethod
    def run_cases(cls, make, url):
        for width, height, lang, touch in cls.windows:
            rack = make()
            rack.c.open(url)
            try:
                cls(rack).run(width, height, lang, touch)
                print("OK", "limits", width, height, lang, "touch" if touch else "mouse", flush=True)
            finally:
                rack.c.call("Page.close")

    def run(self, width, height, lang, touch):
        self.rack.prepare(width, touch)
        self.c.call("Emulation.setDeviceMetricsOverride", dict(width=width, height=height, deviceScaleFactor=1, mobile=touch))
        self.c.eval(f"setLang('{lang}').then(draw)")
        self.c.eval(self.fixture)
        assert self.seen() == {"owners": "", "lines": 0, "words": [], "covered": 0, "fits": True}, self.seen()
        come = self.finger if touch else self.mouse
        for owner, lane in (("c1", "ram"), ("c2", "gpu-0")):
            come(self.block(owner, lane))
            self.shows(owner)
            self.readings(owner)
        if touch:
            self.finger(".machine-rack-lanes .rack-header")
        else:
            self.list_and_keys(lang)
            self.c.call("Input.dispatchMouseEvent", dict(type="mouseMoved", x=2, y=2))
        assert self.seen()["owners"] == "", self.seen()
        self.places(come)

    @staticmethod
    def block(owner, lane):
        return f'[data-t-id="{lane}"].ui-lane .ui-lane-blk[data-lane-owner="{owner}"]'

    def seen(self):
        return self.c.eval("seen()")

    def shows(self, owner):
        seen = self.seen()
        assert seen["owners"] == owner and seen["lines"] == 2 and len(seen["words"]) == 2 and seen["fits"], (owner, seen)

    def readings(self, owner):
        """Two readings with the pointer standing still: no frame without the lines, none with another's."""
        frames = self.c.eval("""(async()=>{watch();const next=()=>new Promise(done=>requestAnimationFrame(()=>requestAnimationFrame(done)));
          for(let i=0;i<2;i+=1){await next();node.cpu.ram.usedGb+=.1;node.servers[0].memory.chargeBytes+=2**27;report();await next()}
          const seen=[...frames];window.frames=null;return seen})()""")
        assert frames == [owner], (owner, frames)
        self.shows(owner)

    def list_and_keys(self, lang):
        self.c.click("#machine-edge-builds .edge-label")
        self.c.eval("Promise.all(document.getAnimations().filter(a=>a instanceof CSSTransition).map(a=>a.finished)).then(()=>true)")
        row = '.machine-builds .build-pick[data-lane-owner="{}"]'
        self.mouse(row.format("c3"))
        self.shows("c3")
        self.beside_the_drawer(row.format("c1"), lang)
        self.mouse(row.format("c3"))
        # A click chooses the build and leaves its focus on the row: with the mouse away there is nothing, after a reading and a whole drawing too.
        self.c.click(row.format("c3"))
        self.c.call("Input.dispatchMouseEvent", dict(type="mouseMoved", x=2, y=2))
        for again in ("true", "report()", "draw()"):
            self.c.eval(again)
            assert self.seen()["owners"] == "" and self.c.eval("!!document.querySelector('.ui-lane-blk.is-on')"), (again, self.seen())
        # The mouse lies on a row while the keys go down the list, and in a low window the list slides under it.
        x, y = self.mouse(row.format("c3"))
        self.shows("c3")
        met = []
        while "c2" not in met and len(met) < 30:
            self.c.key("Tab", 9)
            self.c.eval("new Promise(done=>requestAnimationFrame(()=>setTimeout(done,60)))")
            keys, lies = self.c.eval(f"[document.activeElement,document.elementFromPoint({x},{y})].map(e=>e?.closest('[data-lane-owner]')?.dataset.laneOwner||'')")
            assert self.seen()["owners"] == (keys or lies), (keys, lies, self.seen())
            met.append(keys)
        assert "c2" in met, met
        self.readings("c2")
        # The mouse stirs where it lies: the light is its own again.
        self.c.call("Input.dispatchMouseEvent", dict(type="mouseMoved", x=x + 3, y=y))
        assert self.seen()["owners"] == (lies or keys), (keys, lies, self.seen())
        self.c.key("Escape", 27)
        self.c.eval("document.activeElement.blur()")

    def beside_the_drawer(self, row, own):
        """The list lies over the end of the lanes and of the lines: the words end where it begins, in every language, wherever the limits fall (#653)."""
        for lang in self.languages:
            self.c.eval(f"setLang('{lang}').then(draw)")
            for high, hard in self.limits:
                self.c.eval(f"held({high},{hard})")
                self.mouse(row)
                self.shows("c1")
                assert self.seen()["covered"] == 0, (lang, high, self.seen())
        self.c.eval(f"held(88,96.8);setLang('{own}').then(draw)")

    def places(self, come):
        """The words of every language in the room under the bar, wherever the limits fall."""
        for lang in self.languages:
            self.c.eval(f"setLang('{lang}').then(draw)")
            for high, hard in self.limits:
                self.c.eval(f"held({high},{hard})")
                come(self.block("c1", "ram"))
                self.shows("c1")

    def mouse(self, selector):
        x, y = self.spot(selector)
        self.c.call("Input.dispatchMouseEvent", dict(type="mouseMoved", x=x, y=y))
        return x, y

    def finger(self, selector):
        x, y = self.spot(selector)
        self.c.call("Input.dispatchTouchEvent", dict(type="touchStart", touchPoints=[dict(x=x, y=y)]))
        self.c.call("Input.dispatchTouchEvent", dict(type="touchEnd", touchPoints=[]))

    def spot(self, selector):
        return self.c.eval(f"""(()=>{{const e=document.querySelector('{selector}');e.scrollIntoView({{block:"center"}});const r=e.getBoundingClientRect();
          return [r.x+r.width/2,r.y+r.height/2]}})()""")
