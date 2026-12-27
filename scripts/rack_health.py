"""#705. Chrome acceptance for the health of a model disk on the machine page."""
import base64
import os
from pathlib import Path


class DiskHealthTest:
    def __init__(self, chrome):
        self.c = chrome

    def shot(self, name):
        if directory := os.getenv("RACK_SHOTS"):
            image = self.c.call("Page.captureScreenshot")["data"]
            Path(directory, f"health-{name}.png").write_bytes(base64.b64decode(image))

    def run(self, width):
        c = self.c
        c.eval("""window.g=b.train.gauge; g.paused=true; g.arm();
          window.disk=node.modelCache.disk; disk.mount='/mnt/nvme';disk.device='md127';
          window.health=()=>document.querySelector('.rack-health')?.innerText.replace(/\\s/g,' ');
          window.drives=[17,28].map((percent_used,i)=>({name:'nvme'+i+'n1',model:'Test SSD',serial:'DEMO-'+i,
            percent_used,avail_spare:100,spare_thresh:10,media_errors:0,num_err_log_entries:1,unsafe_shutdowns:50,
            hours:11504,warnings:0,temperature:317+i,wctemp:355,cctemp:358,total_data_read:38500000000000,total_data_written:115700000000000}));
          draw()""")
        assert c.eval("health()") == "—", "old scout"
        for rows, expected in (("[{}]", "—"), ("[drives[0],{}]", "—"), ("[{percent_used:0}]", "100 %"),
                               ("[{percent_used:255}]", "0 %"), ("drives", "72 %")):
            c.eval(f"disk.drives={rows};patch()")
            assert c.eval("health()") == expected, (rows, c.eval("health()"))
        c.eval("selectCell('c1');finish()")
        for theme in ("dark", "llm"):
            c.eval(f"document.documentElement.dataset.theme='{theme}'")
            for index in range(5):
                c.eval(f"g.index={index};g.paint()")
                assert c.eval("health()") == "72 %"
                assert c.eval("""[...document.querySelectorAll('.ui-lane')].every(l=>{
                  const visible=[...l.querySelectorAll('.rack-now,.rack-left,.rack-health,.rack-missing,.ui-lane-metric')].filter(e=>e.offsetHeight);
                  return visible.length===1 && visible[0].matches(l.dataset.tId==='cache'?'.rack-health':
                    ['.rack-now','.rack-left','.is-load,.rack-missing','.is-memory,.rack-missing','.is-power,.rack-missing'][g.index])})"""), c.eval(
                    "[...document.querySelectorAll('.ui-lane')].map(l=>[l.dataset.tId,l.innerText])")
                assert c.eval("document.querySelector('.rack-disk-key b').innerText.includes('183,0\u00a0ГиБ')")
                # Temporarily include the label in hit testing. A bar above it hides the text even with a nonzero width.
                assert c.eval("""(()=>{const key=document.querySelector('.rack-disk-key b'), r=key.getBoundingClientRect();
                  key.style.pointerEvents='auto';
                  const visible=[r.left+2,r.right-2].every(x=>document.elementFromPoint(x,r.top+r.height/2)===key);
                  key.style.removeProperty('pointer-events');
                  return visible})()"""), "free amount obscured"
                self.shot(f"{width}-{theme}-{index}")
            point = c.eval("""(()=>{const r=document.querySelector('.rack-health').getBoundingClientRect();
                              return {x:r.left+r.width/2,y:r.top+r.height/2}})()""")
            c.call("Input.dispatchMouseEvent", {"type":"mouseMoved", **point})
            words = c.eval("document.querySelector('.rack-smart:popover-open').innerText")
            for item in ["DEMO-0", "DEMO-1", "83", "72", "43,9", "81,9", "84,9", "115,7", "38,5"]:
                assert item in words, (item, words)
            self.shot(f"{width}-{theme}-hover")
            c.call("Input.dispatchMouseEvent", {"type":"mouseMoved", "x":1,"y":1})
            c.eval("document.querySelector('[data-t-id=cache] .ui-lane-head').focus()")
            c.key("Enter", 13)
            assert c.eval("document.querySelector('.rack-detail .rack-smart').innerText") == words
            assert c.eval("document.querySelector('.rack-detail').innerText.includes('183,0\u00a0ГиБ')")
            self.shot(f"{width}-{theme}-details")
            c.key("Escape", 27)
            assert c.eval("document.activeElement.matches('.ui-lane-head')")
        if width == 390:
            c.call("Emulation.setTouchEmulationEnabled", {"enabled": True})
            c.call("Input.dispatchTouchEvent", {"type": "touchStart", "touchPoints": [point]})
            c.call("Input.dispatchTouchEvent", {"type": "touchEnd", "touchPoints": []})
            c.eval("new Promise(resolve=>setTimeout(resolve,400))")
            assert c.eval("document.querySelector('.rack-detail .rack-smart').innerText") == words
            self.shot(f"{width}-touch")
            c.call("Emulation.setTouchEmulationEnabled", {"enabled": False})
        print("OK disk health", width, c.eval("location.href"))
