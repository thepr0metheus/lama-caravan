"""#733. Pick one of five copies in the group menu by its public name, before consent."""
import json
import os
import time

from rack_confirm import RackConfirm


class RackIdentity(RackConfirm):
    wanted = "c20000004"
    setup_copies = r"""(async (action, reverse, name, lang) => {
      const {t}=await import('/static/js/i18n.js');
      await setLang(lang);
      document.documentElement.dir=lang==="ar"?"rtl":"ltr";
      (await import('/static/js/dialog-llamas.js')).initDialogLlamas();
      const [from,to]=probe.reading.groups;
      const copies=from.cells.slice();
      if(reverse)copies.reverse();
      for(const {cellId} of copies)node.servers.push({...node.servers[0],cellId,model:cellId});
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
      const card="GPU "+group.cards[0];
      const toggle=[...panel().querySelectorAll('.on-demand-list-line button[aria-haspopup="menu"]')]
        .find(b=>b.ariaLabel.includes(card));
      toggle.scrollIntoView({block:"center"});toggle.focus();
      window.openGroup=toggle;
      const menu=()=>panel().querySelector('.on-demand-list-line [role="menu"]:not([hidden])');
      const items=()=>[...menu().querySelectorAll('[role="menuitem"]')];
      const choice=t(out?"onDemandListTransferOut":"onDemandListTransferIn");
      window.pickByText=word=>items().find(b=>b.firstChild.textContent===word);
      Object.assign(window,{menu,items,choice,card});
      return [toggle.ariaLabel,group.id,to.transfers[0]?.expected];
    })"""

    def reach(self, expression, keyboard, wheel):
        c = self.c
        if keyboard:
            for _ in range(15):
                if c.eval(f"document.activeElement===({expression})"):
                    break
                c.key("Tab", 9)
                c.eval("next()")
            assert c.eval(f"document.activeElement===({expression}) && document.activeElement.matches(':focus-visible')")
        elif wheel:
            self.wheel(expression)
        else:
            c.eval(f"({expression}).scrollIntoView({{block:'center'}});next()")
        x, y, hit = c.eval(f"""(el=>{{
          const r=el.getBoundingClientRect(),x=r.x+r.width/2,y=r.y+r.height/2;
          return [x,y,el.contains(document.elementFromPoint(x,y))];
        }})({expression})""")
        assert hit, (expression, x, y)
        return x, y

    def press(self, expression, keyboard, shot=None, wheel=False):
        x, y = self.reach(expression, keyboard, wheel)
        if shot:
            visible = self.c.eval(f"""(b=>{{
              const range=document.createRange();
              range.selectNodeContents(b.firstChild);
              return [...range.getClientRects()].filter(r=>r.width).map(r=>[
                r.top,r.bottom,b.contains(document.elementFromPoint(r.x+r.width/2,r.y+r.height/2))]);
            }})({expression})""")
            print(shot, "text hits", visible)
            self.rack.screenshot(shot)
            assert visible and all(hit for _, _, hit in visible), visible
        if keyboard:
            self.enter()
        else:
            for kind in ("mousePressed", "mouseReleased"):
                self.c.call("Input.dispatchMouseEvent", dict(type=kind, x=x, y=y, button="left", clickCount=1))
        self.c.eval("next()")

    def wheel(self, item):
        c = self.c
        c.eval("menu().scrollIntoView({block:'end'});next()")
        x, y, delta = c.eval(f"""(()=>{{
          const box=menu().getBoundingClientRect(), target={item}.getBoundingClientRect();
          return [box.x+box.width/2,box.bottom-20,target.bottom-box.bottom+8];
        }})()""")
        assert delta > 0, delta
        c.call("Input.dispatchMouseEvent", dict(type="mouseWheel", x=x, y=y, deltaX=0, deltaY=delta))
        time.sleep(.2)
        print(item, "wheel", delta, c.eval("menu().scrollTop"))
        assert c.eval("menu().scrollTop>0")

    def geometry(self, case):
        boxes = self.c.eval("""items().map(b=>{
          const r=b.getBoundingClientRect(),range=document.createRange();
          range.selectNodeContents(b);
          const lines=[...range.getClientRects()].filter(l=>l.width);
          return [r.height, b.scrollWidth-b.clientWidth,
            lines.every(l=>l.left>=r.left && l.right<=r.right && l.top>=r.top && l.bottom<=r.bottom)];
        })""")
        print(case, "bounds", boxes)
        assert all(ok and not overflow for _, overflow, ok in boxes), boxes

    def inspect(self, case, group, name):
        c = self.c
        self.drag.settle()
        entries = c.eval("""items().map(b=>[b.firstChild.textContent,b.ariaLabel,b.disabled,b.ariaDescription])""")
        names = [n["name"]["value"] for n in c.call("Accessibility.getFullAXTree")["nodes"]
                 if n["role"]["value"] == "menuitem"]
        print(case, entries, names)
        self.rack.screenshot(case+"-choices")
        for i in range(5):
            label = self.label(name, f"c2000000{i}")
            accessible = label + " · " + group
            assert [label, accessible, False, None] in entries and names.count(accessible) == 1, (label, entries, names)

    @staticmethod
    def label(name, cell):
        return f"{name} · {cell}" if name else cell

    def refused(self, case, group):
        c = self.c
        item = 'pickByText("c30000001")'
        assert c.eval(f"[{item}.disabled,{item}.ariaLabel,{item}.ariaDescription,{item}.querySelector('small').innerText]") == [
            True, "c30000001 · " + group, "No free slot", "No free slot"]
        self.press(item, False, case+"-denied")
        assert c.eval("confirmOverlay.hidden && !probe.asks.length && probe.wire.every(x=>x[0]==='GET')")

    def test_identity(self, action, keyboard, size, name, lang, cancel, reverse):
        width, height = size
        order = "reversed" if reverse else "original"
        case = f"{order}-{width}-{lang}-{action}-{'key' if keyboard else 'mouse'}"
        self.start("dialog", True)
        self.rack.output = os.getenv("IDENTITY_SHOTS")
        c = self.c
        c.call("Emulation.setDeviceMetricsOverride", dict(width=width, height=height, deviceScaleFactor=1, mobile=False))
        # Same requested copy at both ends of the menu. Tab must also reach the bottom in a short window.
        args = json.dumps([action, reverse, name, lang])
        group, group_id, expected = c.eval(f"{self.setup_copies}(...{args})")
        if keyboard:
            for kind in ("keyDown", "keyUp"):
                c.call("Input.dispatchKeyEvent", dict(type=kind, key="Tab", windowsVirtualKeyCode=9, modifiers=8))
        self.press("openGroup", keyboard)
        self.press("pickByText(choice)", keyboard)
        self.inspect(case, group, name)
        label = self.label(name, self.wanted)
        item = f"pickByText({json.dumps(label)})"
        self.geometry(case)
        if action == "add" and not keyboard:
            self.refused(case, group)
        self.press(item, keyboard, case+"-picked", wheel=height == 300)
        time.sleep(.3)
        self.rack.screenshot(case+"-question")
        assert c.eval("confirmText.innerText.split('\\n')[0]") == label
        assert c.eval("probe.asks.length===1 && probe.wire.every(x=>x[0]==='GET')")
        if keyboard:
            if not cancel:
                c.key("Tab", 9)
            self.enter()
        else:
            c.click("#confirmCancel" if cancel else "#confirmDelete")
        c.eval("next()")
        wire, asks, errors, writes = c.eval("[probe.wire.filter(x=>x[0]!=='GET'),probe.asks,probe.errors,writes]")
        body = dict(groupId=group_id, cellId=self.wanted)
        if action == "transfer":
            body = dict(fromGroupId=self.target, toGroupId=group_id, cellId=self.wanted, expected=expected)
        print(case, "consent", asks, wire)
        assert not errors and not writes and len(asks) == 1, (errors, writes, asks)
        assert wire == ([] if cancel else [["POST", "/api/on-demand/group/"+action, body]]), wire

    def run(self, url):
        name = "author/Qwen · Q4"
        for action, keyboard, size, label, lang, cancel, reverse in (
                ("transfer", True, (1440, 300), name, "ru", False, False),
                ("transfer", True, (1440, 300), name, "ru", False, True),
                ("transfer", False, (1440, 300), name, "ru", False, False),
                ("remove", True, (1440, 300), name, "ru", False, True),
                ("remove", False, (1440, 300), name, "ru", False, False),
                ("add", True, (1432, 952), name, "ru", True, True),
                ("add", False, (360, 640), 'A<&>" · Q4', "ar", False, False),
                ("add", False, (390, 740), "", "ru", False, False),
                ("remove", True, (360, 640), "W" * 100 + " · Q4", "ru", True, True)):
            self.c.open(url)
            try:
                self.test_identity(action, keyboard, size, label, lang, cancel, reverse)
            finally:
                self.c.call("Page.close")
        print("OK: group candidate identities, accessibility tree, Tab and wheel")
