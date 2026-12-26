"""#701. How long the bars of two unlike cards are, in pixels, and what stands on the short one: by a real pointer and a real finger.

The page and its modules are real (test_js_machine_rack.py); a card of 24576 MiB stands beside one of 32607. What a node test cannot say is
measured here: the widths, a line and a handle on the bar, the strip of a part's new place, whether the row's warning covers a word and can be
read itself, and where a part can be let go.
"""
import re


class RackBars:
    windows = ((1877, 952, "ru", False), (1432, 900, "en", False), (1440, 300, "de", False), (393, 852, "ar", True))
    languages = ("ru", "en", "de", "es", "zh", "ar")
    share = 24576 / 32607
    wagon = '[data-wagon="wave0"] strong'
    cancel = '[data-train-action="cancel"]'

    fixture = """(async()=>{
      const {Lane}=await import("/static/js/ui-parts.js");
      const G=2**30, run=(cellId,model,card,mib,ram)=>({cellId,phase:"running",status:"running",pid:4000+mib,model,requestsProcessing:1,
        slotConfig:{MODEL_FILE:model+"/Lab/Q4/"+model+".gguf"},gpuIndexes:[card],gpuMem:{[card]:mib},ramBytes:ram*G});
      const [small,large]=node.gpus;
      Object.assign(small,{name:"NVIDIA GeForce RTX 3090",memoryUsedMiB:24576,memoryFreeMiB:0});
      Object.assign(large,{name:"NVIDIA GeForce RTX 5090",memoryTotalMiB:32607,memoryUsedMiB:20480,memoryFreeMiB:12127});
      node.servers=[server(),run("c2","Model-B",0,22000,2),run("c3","Model-C",1,20480,1)];
      function server(){return {...node.servers[0]}}
      window.cards=(...list)=>{node.gpus=list.map(i=>[small,large][i]);report()};
      window.sized=mib=>{large.memoryTotalMiB=mib;report()};
      const box=e=>{if(!e)return null;const r=e.getBoundingClientRect();return [r.left,r.top,r.right,r.bottom]};
      const shown=e=>e.checkVisibility({visibilityProperty:true,opacityProperty:true})&&e.getClientRects().length>0;
      const lane=id=>document.querySelector(`.ui-lane[data-t-id="${id}"]`);
      window.lanes=()=>Object.fromEntries([...document.querySelectorAll(".machine-rack-lanes .ui-lane")].map(l=>[l.dataset.tId,{row:box(l.querySelector(".ui-lane-line")),
        bar:box(l.querySelector(".ui-lane-bar")),strip:box(l.querySelector(".train-length"))}]));
      // The warning of the card's row and every word that is on its bar at that moment.
      window.warned=id=>{const l=lane(id),w=l.querySelector(".rack-warning"),at=box(w),row=box(l.querySelector(".ui-lane-line"));
        const words=[...l.querySelectorAll(".ui-lane-blk > *,.train-caption,[data-train-segment]")].filter(e=>shown(e)&&e.textContent.trim());
        const meet=b=>at[0]<b[2]-.5&&at[2]>b[0]+.5&&at[1]<b[3]&&at[3]>b[1];
        const lines=new Set([...(()=>{const r=document.createRange();r.selectNodeContents(w);return r.getClientRects()})()].filter(r=>r.top<at[3]-1).map(r=>Math.round(r.top)));
        // What of its words is in sight: a line past the second is laid out under the box and cut off.
        const seen=(_,i)=>{const r=document.createRange();r.setStart(w.firstChild,i);r.setEnd(w.firstChild,i+1);return r.getBoundingClientRect().bottom<=at[3]+1};
        return {text:w.textContent,read:[...w.textContent].filter(seen).join(""),shown:shown(w),lines:lines.size,inside:at[0]>=row[0]-.5&&at[2]<=row[2]+.5&&at[1]>=box(l)[1]-.5&&at[3]<=box(l)[3]+.5,
          words:words.length,covers:words.filter(e=>meet(box(e))).map(e=>e.textContent)}};
      window.lit=()=>[...document.querySelectorAll(".ui-lane-lead")].filter(shown).map(e=>[e.closest(".ui-lane").dataset.tId,...box(e)]);
      window.drops=()=>{const f=document.querySelector(".machine-rack-lanes").getBoundingClientRect(), b=box(document.querySelector('.ui-lane[data-t-id="gpu-0"] [data-lane-owner="c2"]'));
        const runs=[...document.querySelectorAll(".machine-rack-flow path")].map(p=>/^M([\\d.]+) ([\\d.]+)H([\\d.]+)/.exec(p.getAttribute("d"))).filter(Boolean)
          .map(([,x1,y,x2])=>[f.left+ +x1,f.top+ +y,f.left+ +x2]).filter(([,y])=>y>b[1]&&y<b[3]);
        return {count:runs.length,inside:runs.every(([x1,,x2])=>x1>=b[0]-1&&x2<=b[2]+1)}};
      // A handle is drawn for a build whose shares are set by hand: the lane is the page's own part, with the length of the short card's.
      window.handle=()=>{const l=lane("gpu-0"),made=document.createElement("div");
        made.innerHTML=new Lane({label:"GPU 0",total:100,blocks:[{value:50,series:1}],rack:{bar:parseFloat(l.style.getPropertyValue("--lane-bar")),slots:0},grips:[{at:50,on:true,title:"half"}]}).html();
        l.before(made.firstChild);const m=l.previousElementSibling,g=box(m.querySelector(".ui-lane-grip")),b=box(m.querySelector(".ui-lane-bar"));m.remove();
        return [(g[0]+g[2])/2-b[0],b[2]-b[0]]};
      window.answer=(card,short=2)=>{const place=card===null?{place:"ram"}:{place:"card",card};
        pendingPlan({parts:[{kind:"part",aliasId:"wave0",name:"Experts",part:{unit:"GiB"},bytes:9*G,now:place,
          places:[...[0,1].map(card=>({place:"card",card,may:true,takesValue:false})),{place:"ram",may:true,takesValue:true},{place:"ssd",may:false,error:"Not supported"}]}],
          train:{engineId:"E1",config:{...node.servers[0].slotConfig,card},values:{wave0:"30"},changes:card===null?[]:[place],changedBytes:9*G,layout:{cards:[0],primary:0,modes:[]},
            memory:{modelBytes:40*G,residentExpertsBytes:9*G,ramWeightsBytes:9*G,ramCacheBytes:0,cards:[{card:0,weightsBytes:22*G,cacheBytes:G,totalBytes:23*G,shortGiB:short,freeMiB:21000}]}}})};
      draw();report();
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
                print("OK", "bars", width, height, lang, "touch" if touch else "mouse", flush=True)
            finally:
                rack.c.call("Page.close")

    def run(self, width, height, lang, touch):
        self.touch = touch
        self.rack.prepare(width, touch)
        self.c.call("Emulation.setDeviceMetricsOverride", dict(width=width, height=height, deviceScaleFactor=1, mobile=touch))
        self.c.eval(f"setLang('{lang}').then(draw)")
        self.c.eval(self.fixture)
        self.name = f"bars-{width}"
        self.lengths(self.share)
        self.on_the_bar()
        self.reports()
        self.warnings(lang)
        if width == 1432:
            self.similar_cards()
            self.rack.prepare(width, touch)
            self.c.eval(f"sized(32607);setLang('{lang}').then(draw)")
        self.wagons()

    def lengths(self, small, cards=("gpu-0", "gpu-1")):
        """Every bar begins where its row does; the short card's ends at its share of it, all the others' at the row's end."""
        lanes = self.c.eval("lanes()")
        assert [one for one in lanes if one.startswith("gpu")] == list(cards) and len(lanes) == len(cards) + 2, lanes
        for name, lane in lanes.items():
            (left, _, right, _), bar = lane["row"], lane["bar"]
            want = (right - left) * (small if name == "gpu-0" else 1)
            assert abs(bar[0] - left) < .5 and abs(bar[2] - bar[0] - want) <= 1, (name, want, lane)

    def on_the_bar(self):
        lane = self.c.eval("lanes()['gpu-0']")
        left, right = lane["bar"][0], lane["bar"][2]
        held = self.c.eval("""[...document.querySelectorAll('.ui-lane[data-t-id="gpu-0"] .ui-lane-blk')].map(e=>e.getBoundingClientRect()).map(r=>[r.left,r.right])""")
        # The bar has a line of 1 px round it. The card is full: other processes first, then the build's 22000 MiB of 24576.
        assert len(held) == 2 and abs(held[0][0] - left) <= 1.1 and abs(held[-1][1] - right) <= 1.1, ("a full card's blocks fill its bar", held, lane)
        assert abs(held[1][1] - held[1][0] - (right - left - 2) * 22000 / 24576) <= 1, (held, lane)
        drops = self.c.eval("drops()")
        assert drops["inside"] and (drops["count"] or self.touch), ("on a phone the words may leave a drop no room", drops)
        if not self.touch:  # A phone draws no lines between the lanes.
            self.move(self.spot(self.block))
            leads = {one[0]: one[1:] for one in self.c.eval("lit()")}
            assert abs(leads["gpu-0"][0] - right) <= 1 and leads["gpu-0"][2] > lane["row"][2], ("the line leaves where the bar's free part starts", leads, lane)
            self.move((2, 2))
        at, whole = self.c.eval("handle()")
        assert abs(at - whole / 2) < 1 and abs(whole - (right - left)) < 1, (at, whole)

    block = '.ui-lane[data-t-id="gpu-0"] .ui-lane-blk[data-lane-owner="c2"]'

    def reports(self):
        """The second card leaves the report and comes back; then another card stands in its place while its block stays the same."""
        self.c.eval("cards(0)")
        self.lengths(1, ("gpu-0",))
        self.c.eval("cards(0,1)")
        self.lengths(self.share)
        self.c.eval("window.stays=document.querySelector('.ui-lane[data-t-id=\"gpu-0\"]')")
        for mib in (49152, 24576, 32607):
            self.c.eval(f"sized({mib})")
            self.lengths(24576 / mib)
        assert self.c.eval("stays.isConnected"), "the lane was written anew, so this says nothing of one that stays"

    def similar_cards(self):
        """#772. A full bar and one just shy of full leave the same room for a forecast and its warning."""
        for width in (930, 1024, 1240, 1440, 340, 390):
            self.rack.prepare(width, width < 700)
            for lang in self.languages:
                self.c.eval(f"setLang('{lang}').then(draw)")
                for mib in (24576, 24600):
                    self.c.eval(f"sized({mib});selectCell('c1');window.neighbor=lanes()['gpu-1'].row;answer(null,17.9)")
                    note = self.c.eval("warned('gpu-0')")
                    assert note["inside"] and not note["covers"] and re.search(r"17[.,٫]9", note["read"]), (width, lang, mib, note)
                    assert self.c.eval("JSON.stringify(neighbor)===JSON.stringify(lanes()['gpu-1'].row)")
                    if width >= 930:
                        assert note["text"] == note["read"], (width, lang, mib, note)
                        assert self.c.eval("Array.from(document.querySelectorAll('[data-t-id=gpu-0] :is(.train-caption,.rack-warning)')).every(el=>el.scrollHeight<=el.clientHeight+1&&el.scrollWidth<=el.clientWidth+1)"), (width, lang, mib)
                    self.c.eval("selectCell('')")

    def warnings(self, lang):
        """A plan that is short of memory, in every language: over the forecast's words, and over the figures of what the card holds. Its words are read
        whole beside the bar; the phone has room there for the figure alone, and the row opened by a press says the rest."""
        for one in (lang, *(other for other in self.languages if other != lang)):
            self.c.eval(f"setLang('{one}').then(draw)")
            self.c.eval("selectCell('c1');answer(null)")
            seen = [self.c.eval("warned('gpu-0')")]
            if one == lang:
                self.rack.screenshot(self.name + "-short")
                self.press('.ui-lane[data-t-id="gpu-0"] .ui-lane-head')
                said = self.c.eval("document.querySelector('.rack-detail')?.innerText")
                assert said and seen[0]["text"] in said, ("the opened row says the warning whole", said)
                self.c.key("Escape", 27)
            self.c.eval("selectCell('')")
            words = seen[0]["text"].replace("'", "\\'")
            self.c.eval(f"document.querySelector('.ui-lane[data-t-id=\"gpu-0\"] .rack-warning').textContent='{words}'")
            seen.append(self.c.eval("warned('gpu-0')"))
            for step in seen:
                assert step["text"] and step["shown"] and step["words"] and step["lines"] <= 2 and step["inside"] and not step["covers"], (one, step)
                assert step["read"] == step["text"] or self.touch and re.search(r"\b2[.,]0\b", step["read"]), (one, step)
            self.c.eval("report()")
        self.c.eval(f"setLang('{lang}').then(draw)")

    def wagons(self):
        """A part goes to the short card, let go on its bar and past the bar's end; «Cancel» gives the lanes back as they were; and from the card to RAM."""
        self.c.eval("selectCell('c1');answer(null)")
        for share in (.4, .97):
            self.carry("gpu-0", share)
            assert self.c.eval("requests.at(-1).placement?.card") == 0, (share, self.c.eval("requests.at(-1)"))
            self.c.eval("answer(0)")
            lane = self.c.eval("lanes()['gpu-0']")
            assert lane["strip"] and [round(v) for v in lane["strip"]] == [round(v) for v in lane["bar"]], ("the strip is as long as the bar", lane)
            self.lengths(self.share)
            self.rack.screenshot(f"{self.name}-carried-{share}")
            self.press(self.cancel)
            self.c.eval("answer(null)")
            assert self.c.eval("!b.train.draft && !writes.length")
            self.lengths(self.share)
        self.carry("gpu-0", .97)
        self.c.eval("answer(0)")
        self.carry("ram", .5)
        assert self.c.eval("requests.at(-1).placement?.place") == "ram", self.c.eval("requests.at(-1)")
        self.c.eval("answer(null)")
        self.lengths(self.share)

    def spot(self, selector, share=.5):
        return self.c.eval(f"""(()=>{{const e=document.querySelector('{selector}');e.scrollIntoView({{block:"center"}});const r=e.getBoundingClientRect();
          return [r.x+r.width*{share},r.y+r.height/2]}})()""")

    def carry(self, lane, share):
        """The wagon carried to this place of the row: by the mouse in one move, by the finger as a tap on it and a tap on the row."""
        row = f'.ui-lane[data-t-id="{lane}"] .ui-lane-line'
        if self.touch:
            self.finger(self.spot(self.wagon))
            self.finger(self.spot(row, share))
            return
        # Both ends have to be in the window before the wagon is taken, in a low one too: nothing may scroll while it is carried.
        self.c.eval(f"""document.querySelector('{self.wagon}').scrollIntoView({{block:"end"}})""")
        ends = [self.c.eval(f"(()=>{{const r=document.querySelector('{one}').getBoundingClientRect();return [r.x+r.width*{part},r.y+r.height/2]}})()")
                for one, part in ((self.wagon, .5), (row, share))]
        for kind, (x, y), held in (("mousePressed", ends[0], 1), ("mouseMoved", ends[1], 1), ("mouseReleased", ends[1], 0)):
            self.c.call("Input.dispatchMouseEvent", dict(type=kind, x=x, y=y, button="left", buttons=held, clickCount=1))

    def press(self, selector):
        if self.touch:
            self.finger(self.spot(selector))
        else:
            self.spot(selector)
            self.c.click(selector)

    def move(self, at):
        self.c.call("Input.dispatchMouseEvent", dict(type="mouseMoved", x=at[0], y=at[1]))

    def finger(self, at):
        self.c.call("Input.dispatchTouchEvent", dict(type="touchStart", touchPoints=[dict(x=at[0], y=at[1])]))
        self.c.call("Input.dispatchTouchEvent", dict(type="touchEnd", touchPoints=[]))
