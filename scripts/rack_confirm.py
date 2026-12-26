"""#733. A short screen must never leave a working confirmation button out of sight."""
import os
import time

from rack_transfer import RackTransfer


class RackConfirm(RackTransfer):
    setup = r"""(async()=>{
      (await import('/static/js/dialog-llamas.js')).initDialogLlamas();
      const {closeConfirmModal}=await import('/static/js/llama-edit.js');
      confirmCancel.onclick=closeConfirmModal;
      document.addEventListener("keydown",e=>{
        if(e.key==="Escape" && !confirmOverlay.hidden)closeConfirmModal();
      });
      node.gpus.forEach(g=>g.name="Stand Card 24GB");
      for(const {cellId} of probe.reading.groups[0].cells)
        node.servers.push({...node.servers[0],cellId,model:cellId});
      probe.view.name=()=>"author/Qwen · Q4"+(document.documentElement.lang==="ru"?"":"W".repeat(240));
      await probe.refreshOnDemand("preview");draw();await next();
      window.menu=()=>row().closest("[data-machine-legend]").querySelector('[data-t="on-demand-list-menu"][data-t-id="'+owner()+'"]');
      window.toggle=()=>menu().querySelector("[data-ui-menu-toggle]");
      window.list=()=>menu().querySelector(".ui-menu-list");
      probe.clicks=[];
      document.addEventListener("click", e=>probe.clicks.push(e.target.id),true);
    })()"""

    geometry = r"""(id=>{
      const el=document.getElementById(id), box=el.getBoundingClientRect();
      const range=document.createRange();range.selectNodeContents(el);
      const lines=[...range.getClientRects()].filter(r=>r.width);
      const visible=r=>r.top>=box.top && r.bottom<=box.bottom &&
        el.contains(document.elementFromPoint(r.x+r.width/2,r.y+r.height/2));
      return {bounds:[box.x,box.top,box.right,box.bottom],hit:visible(box),
        first:visible(lines[0]),last:visible(lines.at(-1)),scroll:el.scrollTop,
        overflow:el.scrollWidth-el.clientWidth,focus:el.matches(":focus-visible") && getComputedStyle(el).outlineStyle!=="none"};
    })"""

    def enter(self):
        self.c.call("Input.dispatchKeyEvent", dict(type="keyDown", key="Enter", windowsVirtualKeyCode=13, text="\r"))
        self.c.call("Input.dispatchKeyEvent", dict(type="keyUp", key="Enter", windowsVirtualKeyCode=13))

    def question(self, width, height, theme, lang, menu=False):
        self.start("dialog", True)
        self.rack.output = os.getenv("CONFIRM_SHOTS")
        c = self.c
        c.call("Emulation.setDeviceMetricsOverride", dict(width=width, height=height, deviceScaleFactor=1, mobile=False))
        c.eval(f"""setLang('{lang}').then(()=>{{
          const root=document.documentElement;root.lang='{lang}';root.dir='{"rtl" if lang=="ar" else "ltr"}';root.dataset.theme='{theme}'
        }})""")
        c.eval(self.setup)
        assert c.eval("panel().querySelectorAll('.build-line [data-machine-pick]').length===6")
        if height == 300 and lang == "ru":
            # Four pixels of the target in the middle band are not enough to drop. Keep going up, even then.
            self.drag.settle()
            assert c.eval("""(id=>{
              const list=panel().querySelector("[data-machine-legend]"), before=list.scrollTop, box=list.getBoundingClientRect();
              const last=[...list.children].filter(el=>!el.hidden && el.dataset.odListGroup===id).at(-1);
              const edge=box.top+box.height/4;
              list.scrollTop+=last.getBoundingClientRect().bottom-edge-4;
              const {lean,at}=spot(id), visible=last.getBoundingClientRect().bottom-edge;
              list.scrollTop=before;
              return visible>0 && visible<8 && lean && at[1]<edge;
            })('%s')""" % self.target), "keep scrolling up to the group"
        if menu:
            # A menu left open does not stand in the way of a drag, and stays open under its question.
            c.eval("toggle().scrollIntoView({block:'center'});toggle().focus()")
            self.enter()
            assert c.eval("!list().hidden")
        self.invoke("drag", self.target)
        time.sleep(.3)
        _, asks, owner = self.observed(0)
        assert len(asks) == 1 and self.cell in asks[0] and owner == self.source, asks
        title, words = c.eval("[confirmTitle.innerText,confirmText.innerText]")
        assert asks == [title + " " + words] and all(part in words for part in ("author/Qwen", "GPU 1", "GPU 0")), asks
        if lang == "ru":
            assert "останется выключенной" in words and "не запускает" in words
        c.eval("probe.clicks.length=0")

    def bounds(self, name, element):
        result = self.c.eval(f"{self.geometry}('{element}')")
        print(name, element, result)
        left, top, right, bottom = result["bounds"]
        width, height = self.c.eval("[innerWidth,innerHeight]")
        assert 0 <= top < bottom <= height and 0 <= left < right <= width, result
        assert result["hit"] and not result["overflow"], result
        return result

    def read(self, name, element):
        first = self.bounds(name, element)
        assert first["first"], first
        if not first["last"]:
            x, y, right, bottom = first["bounds"]
            self.c.call("Input.dispatchMouseEvent", dict(type="mouseWheel", x=(x+right)/2, y=(y+bottom)/2,
                                                         deltaX=0, deltaY=4000))
            time.sleep(.2)
            last = self.bounds(name, element)
            assert last["last"] and last["scroll"] > 0, last
            self.rack.screenshot(name+"-end")

    def check(self, name, action):
        c = self.c
        self.rack.screenshot(name)
        cancel = self.bounds(name, "confirmCancel")
        # The keyboard stands on «Cancel» at once. After a mouse its frame is drawn at the first key, which the steps below press.
        assert c.eval("document.activeElement===confirmCancel")
        yes = self.bounds(name, "confirmDelete")
        assert all(box["first"] and box["last"] for box in (cancel, yes)), (cancel, yes)
        self.read(name, "confirmTitle")
        self.read(name, "confirmText")
        assert c.eval("""confirmOverlay.scrollWidth === confirmOverlay.clientWidth &&
                       confirmText.getBoundingClientRect().bottom <= confirmCancel.parentElement.getBoundingClientRect().top""")
        c.key("Tab", 9)
        self.rack.screenshot(name+"-tab")
        assert self.bounds(name, "confirmDelete")["focus"]
        for event in ("keyDown", "keyUp"):
            c.call("Input.dispatchKeyEvent", dict(type=event, key="Tab", windowsVirtualKeyCode=9, modifiers=8))
        assert self.bounds(name, "confirmCancel")["focus"]
        if action == "escape":
            c.key("Escape", 27)
        elif action == "enter":
            c.key("Tab", 9)
            self.enter()
        else:
            c.click("#confirmCancel" if action == "cancel" else "#confirmDelete")
        c.eval("next()")
        accept = action in ("enter", "click")
        if accept:
            c.eval("probe.finish();next()")
        wire, asks, owner = self.observed(int(accept))
        clicks = c.eval("probe.clicks")
        print(name, action, clicks, wire)
        assert clicks == ([] if action == "escape" else ["confirmDelete" if accept else "confirmCancel"]), clicks
        assert len(asks) == 1 and owner == (self.target if accept else self.source)
        assert c.eval("confirmOverlay.hidden && !confirmOverlay.contains(document.activeElement)")
        if action in ("escape", "cancel"):
            # The question took its own Escape and its own click: the menu under it stands. The next Escape is the menu's, and the keyboard goes back
            # to its button.
            assert c.eval("!list().hidden"), "the menu under the question closed with it"
            c.key("Escape", 27)
            assert c.eval("list().hidden && document.activeElement===toggle()")

    def shared(self):
        c = self.c
        c.call("Emulation.setDeviceMetricsOverride", dict(width=1440, height=300, deviceScaleFactor=1, mobile=False))
        c.eval(r"""(async()=>{
          window.dialogs=await import('/static/js/dialogs.js');
          window.files=Array.from({length:10},(_,i)=>i+"-"+"cache".repeat(28)+".gguf").join("\n");
        })()""")
        for name, call in (
                ("question", 'appConfirm("Continue?",{danger:false})'),
                ("files", 'appConfirm("Delete these files?",{detail:files})'),
                ("input", 'appPrompt("Name",{text:"Enter a new name",needed:"A name is required"})'),
                ("warning", 'appConfirm("First line"+" warning".repeat(120)+" last line")'),
                ("reopen", 'appConfirm("Another warning".repeat(80))')):
            c.eval(f"window.result=dialogs.{call};void 0")
            time.sleep(.25)
            self.rack.screenshot(name)
            self.read(name, "confirmTitle")
            self.read(name, "confirmText")
            self.bounds(name, "confirmCancel")
            self.bounds(name, "confirmDelete")
            if name == "files":
                self.read(name, "confirmPath")
            if name == "input":
                self.read(name, "confirmInputWhy")
                assert c.eval("document.activeElement===confirmInput && confirmDelete.disabled")
                c.key("x", 88)
                assert c.eval("confirmInput.value==='x' && !confirmDelete.disabled")
            c.click("#confirmCancel")
            c.eval("next()")
            assert c.eval("confirmOverlay.hidden && !confirmOverlay.querySelector('.modal').matches(':focus-within')")
            assert c.eval("result") is (None if name == "input" else False)
        print("OK: shared dialog, #257, input, warnings")

    def plan_start(self):
        """#772 H209. The shared question returns the keyboard even if a redraw replaced Start."""
        c = self.c
        # A click outside an open drawer closes it and returns focus to its tab.
        if c.eval('document.querySelector("#machine-edge-builds").hasAttribute("data-open")'):
            c.click("#machine-edge-builds [data-drawer-close]")
            c.eval("next()")
        c.eval("""(async()=>{
          const {MachinePlanStart}=await import('/static/js/machine-plan.js');
          const {appConfirm}=await import('/static/js/dialogs.js');
          const start=new MachinePlanStart();
          const plan={on:true,cellId:'new',key:()=>'new',begin(){},clear(){this.on=false}};
          window.started=0;
          start.run=async()=>{window.started++;return true};
          start.bind(document,{plan,target:()=>({question:"Start?"}),
            confirm:question=>appConfirm(question,{danger:false,scene:"start"})});
          document.body.insertAdjacentHTML("beforeend",'<button data-machine-plan-start="new" data-t="machine-plan-start" data-t-id="new">Start</button>');
          window.startButton=()=>document.querySelector('[data-machine-plan-start="new"][data-t-id="new"]');
          startButton().focus();
          await next();
        })()""")
        self.enter()
        c.eval("next()")
        assert c.eval("document.activeElement===confirmDelete")
        c.eval("startButton().replaceWith(startButton().cloneNode(true))")
        self.enter()
        c.eval("next()")
        assert c.eval("started===1 && confirmOverlay.hidden && document.activeElement===startButton()")
        print("OK: Enter on Start, Enter on its question, focus back on Start")

    def run(self, url):
        for width, height, theme, lang, action in (
                (1440, 300, "dark", "ru", "click"), (1440, 300, "llm", "ru", "enter"),
                (1440, 300, "dark", "de", "cancel"), (1440, 300, "llm", "ar", "escape"),
                (360, 640, "llm", "de", "escape"), (390, 740, "dark", "ar", "cancel"),
                (1432, 952, "dark", "ru", "enter")):
            self.c.open(url)
            try:
                self.question(width, height, theme, lang, menu=action in ("escape", "cancel"))
                self.check(f"{width}x{height}-{theme}-{lang}", action)
                if width == 1432:
                    self.shared()
                    self.plan_start()
            finally:
                self.c.call("Page.close")
        print("OK: the question of a drag, real keyboard, mouse and wheel")
