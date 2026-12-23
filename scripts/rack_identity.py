"""#733/#737. Take one of five assemblies of one name by its six dots: the question names that very one before consent."""
import json
import os
import time

from rack_confirm import RackConfirm


class RackIdentity(RackConfirm):
    wanted = "c20000004"
    refused = "c30000001"
    setup_copies = r"""(async (action, reverse, name, lang) => {
      await setLang(lang);
      document.documentElement.dir=lang==="ar"?"rtl":"ltr";
      (await import('/static/js/dialog-llamas.js')).initDialogLlamas();
      const [from,to]=probe.reading.groups;
      const copies=from.cells.slice();
      if(reverse)copies.reverse();
      for(const {cellId} of [...copies,{cellId:"c30000001"}])node.servers.push({...node.servers[0],cellId,model:cellId});
      probe.view.name=id=>id==="c30000001"?"":name;
      if(!name)for(const copy of copies)delete copy.name;
      const out=action==="remove";
      const group=out?from:to;
      from.cells=action==="add"?[]:copies;
      from.transfers=[];
      from.admits=[];
      const ids=g=>({cards:g.cards,on:g.on,cellIds:g.cells.map(c=>c.cellId)});
      if(action==="transfer"){
        to.transfers=copies.map(({cellId})=>({cellId,fromGroupId:from.id,may:true,
          expected:{hostId:node.id,from:ids(from),to:ids(to),runningCard:null,revision:copies[0].run.revision}}));
      }else if(action==="add"){
        to.admits=copies.map(({cellId})=>({cellId,may:true}));
        to.admits.push({cellId:"c30000001",may:false,error:"No free slot"});
      }
      const get=window.fetch;
      window.fetch=async(path,opts={})=>{
        if(!opts.method || opts.method==="GET")return get(path,opts);
        const body=JSON.parse(opts.body);
        probe.wire.push([opts.method,path,body]);
        const member=copies.find(c=>c.cellId===body.cellId);
        from.cells=from.cells.filter(c=>c!==member);
        if(!out)to.cells.push(member);
        to.transfers=[];to.admits=[];
        const record=g=>({groupId:g.id,on:g.on,cellIds:ids(g).cellIds});
        return Response.json({ok:true,committed:true,revision:"new",transition:"none",cellId:body.cellId,
          from:record(from),to:record(to)});
      };
      await probe.refreshOnDemand("preview");draw();await next();
      return [group.id,to.transfers[0]?.expected];
    })"""

    @staticmethod
    def label(name, cell):
        return f"{name} · {cell}" if name else cell

    def named(self, case):
        """A screen reader tells the five rows apart too: the name of each has the ID of its assembly, and no other row's has it."""
        names = [n["name"]["value"] for n in self.c.call("Accessibility.getFullAXTree")["nodes"]
                 if n["role"]["value"] == "button" and not n["ignored"]]
        copies = [[name for name in names if f"c2000000{i}" in name] for i in range(5)]
        print(case, copies)
        assert all(len(of) == 1 for of in copies) and len({of[0] for of in copies}) == 5, copies

    def denied(self, case, group, finger):
        """An assembly the group refuses, let go over it: the reason stands under the group's heading, nothing is asked and nothing is sent."""
        c = self.c
        self.carry(self.refused, group, finger)
        words = c.eval(f"""panel().querySelector('.on-demand-list-item--top[data-od-list-group="{group}"] .on-demand-drop-notice')?.innerText""")
        self.rack.screenshot(case+"-denied")
        assert words and "No free slot" in words, words
        assert c.eval("confirmOverlay.hidden && !probe.asks.length && probe.wire.every(x=>x[0]==='GET')")

    def test_identity(self, action, finger, keyboard, size, name, lang, cancel, reverse):
        width, height = size
        order = "reversed" if reverse else "original"
        case = f"{order}-{width}-{lang}-{action}-{'finger' if finger else 'mouse'}"
        self.start("dialog", True)
        self.rack.output = os.getenv("IDENTITY_SHOTS")
        c = self.c
        c.call("Emulation.setDeviceMetricsOverride", dict(width=width, height=height, deviceScaleFactor=1, mobile=False))
        # The wanted one stands last of the five, and first of them when `reverse`: a low window has it out of sight at one of the two.
        group, expected = c.eval(f"{self.setup_copies}(...{json.dumps([action, reverse, name, lang])})")
        self.drag.settle()
        self.named(case)
        if action == "add" and not cancel:
            self.denied(case, group, finger)
        self.carry(self.wanted, "" if action == "remove" else group, finger)
        time.sleep(.3)
        self.rack.screenshot(case+"-question")
        said = c.eval("confirmText.innerText.split('\\n')[0]")
        assert said == self.label(name, self.wanted), said
        assert c.eval("probe.asks.length===1 && probe.wire.every(x=>x[0]==='GET')")
        if keyboard:
            if not cancel:
                c.key("Tab", 9)
            self.enter()
        else:
            c.click("#confirmCancel" if cancel else "#confirmDelete")
        c.eval("next()")
        wire, asks, errors, writes = c.eval("[probe.wire.filter(x=>x[0]!=='GET'),probe.asks,probe.errors,writes]")
        body = dict(groupId=group, cellId=self.wanted)
        if action == "transfer":
            body = dict(fromGroupId=self.target, toGroupId=group, cellId=self.wanted, expected=expected)
        print(case, "consent", asks, wire)
        assert not errors and not writes and len(asks) == 1, (errors, writes, asks)
        assert wire == ([] if cancel else [["POST", "/api/on-demand/group/"+action, body]]), wire

    def run(self, url):
        name = "author/Qwen · Q4"
        for action, finger, keyboard, size, label, lang, cancel, reverse in (
                ("transfer", False, True, (1440, 300), name, "ru", False, False),
                ("transfer", False, False, (1440, 300), name, "ru", False, True),
                ("transfer", True, False, (390, 740), name, "ru", False, False),
                ("remove", False, True, (1440, 300), name, "ru", False, True),
                ("remove", False, False, (1440, 300), name, "ru", False, False),
                ("add", False, True, (1432, 952), name, "ru", True, True),
                ("add", True, False, (360, 640), 'A<&>" · Q4', "ar", False, False),
                ("add", True, False, (390, 740), "", "ru", False, False),
                ("remove", True, True, (360, 640), "W" * 100 + " · Q4", "ru", True, True)):
            self.c.open(url)
            try:
                self.test_identity(action, finger, keyboard, size, label, lang, cancel, reverse)
            finally:
                self.c.call("Page.close")
        print("OK: one of five assemblies of one name, by the mouse and by a finger")
