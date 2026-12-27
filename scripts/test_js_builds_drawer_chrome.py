#!/usr/bin/env python3
"""#733. Open saved assemblies across models on the isolated rack page. Optional BUILDS_SHOTS directory."""
import base64
import http.server
import os
import tempfile
import threading
from pathlib import Path

from test_js_machine_rack import BoardPage, Chrome, PAGE, ROOT, RackTest

FIXTURE = r"""
const {ui} = await import("/static/js/state.js");
const {MACHINE_MODELS} = await import("/static/js/machine-models.js");
const names=["North","East","South","West","Ocean","Ocean"];
node.servers=names.map((name,i)=>({...server,cellId:"c"+i,phase:i===0||i===3?"running":"stopped",
  slotConfig:{MODEL_FILE:name+"/Lab/Q4/model.gguf"},gpuMem:i===0||i===3?{0:256}:{}}));
const group=(index,ids)=>({id:"g"+index,hostId:"box",cards:[index],on:index===0,
  sliceMinutes:5,waitSeconds:10,cells:ids.map(cellId=>({cellId,mark:cellId==="c0"?"open":"held"}))});
ui.latestOnDemand={answer:{groups:[group(0,["c0","c1"]),group(1,["c2"])]}};
setState({models:[],artifacts:[]});
MACHINE_MODELS.pick("North");
Object.assign(window,{choice:MACHINE_MODELS,pick:MACHINE_PICK,MachineLane,ui});
"""


class BuildsTest(RackTest):
    def run(self):
        self.prepare(1432)
        c = self.c
        c.click("#machine-edge-builds .edge-label")
        rows = """[...document.querySelectorAll('#machine-edge-builds [data-machine-pick]')].map(el=>el.dataset.machinePick)"""
        expected = ["c0", "c1", "c2", "c3", "c4", "c5"]
        got = c.eval(rows)
        assert got == expected, got
        assert c.eval("choice.picked") == "North"
        c.eval('document.querySelector(\'#machine-edge-builds [data-machine-pick="c5"]\').scrollIntoView({block:"nearest"})')
        c.click('#machine-edge-builds [data-machine-pick="c5"]')
        c.eval("patch()")
        got = c.eval("[pick.cellId,b.inspected,choice.picked]")
        assert got == ["c5", "c5", "Ocean"], got
        assert c.eval(rows) == expected
        assert c.eval("""document.querySelector('#machine-edge-builds [data-machine-pick="c5"]').getAttribute('aria-pressed')""") == "true"
        c.eval("""Promise.all(document.querySelector('#machine-edge-builds').getAnimations({subtree:true})
              .filter(a=>a instanceof CSSTransition).map(a=>a.finished)).then(()=>true)""")
        if directory := os.getenv("BUILDS_SHOTS"):
            c.eval("document.fonts.ready.then(()=>new Promise(resolve=>requestAnimationFrame(()=>resolve(true))))")
            bounds = c.eval("""document.querySelector('#machine-edge-builds .edge-panel').getBoundingClientRect().toJSON()""")
            clip = {key: bounds[key] for key in ("x", "y", "width", "height")}
            data = c.call("Page.captureScreenshot", {"clip": dict(clip, scale=1)})["data"]
            Path(directory, "stage1-list.png").write_bytes(base64.b64decode(data))
        c.eval("node.servers[4].phase='starting'; patch()")
        assert c.eval(rows) == expected
        assert c.eval("[pick.cellId,b.inspected,choice.picked]") == got
        c.eval("node.servers[4].phase='loading';patch()")
        # #737: a state that comes on a report goes to the row's hint and accessible name; at its right stands its size alone.
        word = c.eval("import('/static/js/i18n.js').then(i=>i.t('loading'))")
        said = c.eval("""(el=>[el.querySelector('.build-data').innerText===el.querySelector('.ui-legend-figure').innerText,el.title,el.ariaLabel])(
          document.querySelector('#machine-edge-builds [data-machine-pick="c4"]'))""")
        assert said[0] and word in said[1] and word in said[2], (word, said)
        c.eval("node.servers[4].phase='error';draw()")
        c.eval('document.querySelector(\'#machine-edge-builds [data-machine-pick="c4"]\').scrollIntoView({block:"nearest"})')
        c.click('#machine-edge-builds [data-machine-pick="c4"]')
        assert c.eval("[pick.cellId,b.inspected]") == ["c4", "c4"]
        c.eval("node.servers.push({cellId:'custom',phase:'stopped',slotConfig:{MODEL_FILE:'/outside/file.gguf'}});draw()")
        c.eval('document.querySelector(\'#machine-edge-builds [data-machine-pick="custom"]\').scrollIntoView({block:"nearest"})')
        c.click('#machine-edge-builds [data-machine-pick="custom"]')
        assert c.eval("[pick.cellId,b.inspected,choice.picked]") == ["custom", "custom", ""]
        self.measure_list()
        self.phone()
        print("builds drawer Chrome OK: 6 rows, c5 selected, North → Ocean, selection retained across updates")


    def phone(self):
        """An administrator sees a group, its switch and the menu, and can add a group on the other card (#772)."""
        c = self.c
        c.eval("""(async()=>{
          const {ON_DEMAND}=await import("/static/js/on-demand-view.js");
          ON_DEMAND.admin=()=>true;
          ui.latestOnDemand.answer.groups.length=1;
          node.servers.length=2;
          node.gpus.forEach(card=>card.name="NVIDIA GeForce RTX 4090");
        })()""")
        for width in (340, 360, 390, 430):
            self.prepare(width)
            for lang in ("de", "ru", "en", "es", "ar", "zh"):
                c.eval(f"setLang('{lang}').then(draw).then(()=>document.fonts.ready).then(()=>true)")
                caption = c.eval("""(()=>{
                  const cap=document.querySelector(".machine-builds .on-demand-list-cap");
                  const card=cap.querySelector("b"), range=document.createRange();
                  range.selectNodeContents(card);
                  return [card.innerText,range.getClientRects().length,cap.clientWidth,cap.scrollWidth];
                })()""")
                assert "RTX 4090" in caption[0] and caption[1] <= 2 and caption[2] >= caption[3], (width, lang, caption)
                label = c.eval("""(()=>{
                  const add=document.querySelector(".machine-builds .on-demand-list-add .ui-btn");
                  const edge=add.getBoundingClientRect(), range=document.createRange();
                  range.selectNodeContents(add);
                  const ink=range.getBoundingClientRect();
                  return [add.innerText,ink.left>=edge.left && ink.right<=edge.right &&
                    ink.top>=edge.top && ink.bottom<=edge.bottom,add.clientWidth,add.scrollWidth];
                })()""")
                assert "RTX 4090" in label[0] and label[1] and label[2] >= label[3], (width, lang, label)
        print("group headings and add buttons OK: four phone widths in six languages")

    def measure_list(self):
        result = self.c.eval("""(()=>{
          node.servers = Array.from({length:96},(_,i)=>({...node.servers[1],cellId:'c'+i}));
          draw();
          const net=performance.getEntriesByType('resource').length;
          const times=[];
          const map=MachineLane.machineHeadOf(node).map;
          const lanes=map.lanes();
          for(let i=0;i<20;i++){
            const start=performance.now();
            map.legendHtml(map.rack.legend(lanes));
            times.push(performance.now()-start);
          }
          const ids=[...document.querySelectorAll('#machine-edge-builds [data-machine-pick]')].map(el=>el.dataset.machinePick);
          return [ids.length,new Set(ids).size,performance.getEntriesByType('resource').length-net,times];
        })()""")
        assert result[:3] == [96, 96, 0], result
        times = sorted(result[3])
        print(f"96 unique assemblies, 20 list + HTML passes (ms): min {times[0]:.2f}, median {(times[9]+times[10])/2:.2f}, max {times[-1]:.2f}")


class Runner:
    def run(self):
        binary = Chrome.find()
        if not binary:
            print("SKIPPED: Chrome not found")
            return
        links = [line.replace('href="/css/', 'href="/static/css/') for line in
                 (ROOT / "static/index.html").read_text().splitlines() if 'href="/css/' in line]
        http.server.ThreadingHTTPServer.request_queue_size = 512
        with tempfile.TemporaryDirectory() as directory, http.server.ThreadingHTTPServer(("127.0.0.1", 0), BoardPage) as server:
            server.harness = Path(directory, "page.html")
            server.harness.write_text('<!doctype html><html>' + "".join(links)
                                      + PAGE.replace("setState({models:[],artifacts:[]});", FIXTURE)
                                      .replace("b.bind(document,{", "b.bind(document,{models:MACHINE_MODELS,"))
            server.daemon_threads = True
            threading.Thread(target=server.serve_forever, daemon=True).start()
            chrome = Chrome(binary)
            try:
                chrome.open(BoardPage.machine_url(server))
                BuildsTest(chrome).run()
            finally:
                chrome.close()
                server.shutdown()


if __name__ == "__main__":
    Runner().run()
