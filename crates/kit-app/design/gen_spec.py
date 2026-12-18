"""Generate spec/NAME.md and spec/_shared.md from the static board copies. Usage: python3 -I gen_spec.py BOARDS_DIR"""
import sys,os,re,json
from playwright.sync_api import sync_playwright
here=os.path.dirname(os.path.abspath(__file__)); bd=sys.argv[1]; sp=os.path.join(here,'spec')
names=sys.argv[2:] or "Overview Projects Sessions Session Usage Loaded Context Insights Live Settings States Palette Turnoff AiRun".split()
canvas=json.load(open(os.path.join(here,'source','canvas.json')))
css=re.search(r'<style>(.*?)</style>',open(os.path.join(here,'source','Overview.dc.html'),encoding='utf-8').read(),re.S).group(1)
v2=os.path.join(here,'source','SessionV2.dc.html'); extra_section=''
if os.path.exists(v2):
    v2css=re.search(r'<style>(.*?)</style>',open(v2,encoding='utf-8').read(),re.S).group(1)
    if v2css.startswith(css): extra_section="\n## Extra CSS of the Session v2 boards\n\nThe 10 Session v2 boards (SessionV2, SessionV2Token, Agent, AgentIdle, SessionNone, LogFiltered, LogExpanded, LogEmpty, LogDebug, LogLoading) embed the same stylesheet as above followed by this block (query box, log rows, level marks, chips, hover card, scroll bars, ...), copied verbatim from the end of the `<style>` block of SessionV2.dc.html.\n\n```css\n"+v2css[len(css):]+"\n```\n"
open(os.path.join(sp,'_shared.md'),'w',encoding='utf-8').write("# Shared CSS (identical in the 14 original boards; the 10 Session v2 boards add the block under \"Extra CSS of the Session v2 boards\")\n\n- Every one of the 14 original boards embeds the same stylesheet, copied verbatim below from the `<style>` block of the board file (Overview).\n- Fonts loaded by the boards: Google Fonts `Space Grotesk` 500/600/700, `Be Vietnam Pro` 400/500/600/700, `JetBrains Mono` 500.\n- Board frame: a 1440x810 box, 2.5px solid #1C1917 border, with a 32px fake title bar (three 12px dots coral/butter/mint with 1.5px ink border, title \"Kanban Kit Monitor\") then a 232px nav rail and the content column (60px top bar with the search input 420px wide and the pill \"Sample data\").\n- Tokens: see `source/ds/tokens.css` and `tokens.json` for the older teal design-system file shipped in the same artifact; the boards themselves use the `:root` variables below (candy palette), not the teal file.\n- Computed border widths in the per-board trees are snapped to whole px by Chrome at 1x (1.5px shows as 1px, 2.5px as 2px); the authored widths are --border-thin 1.5px, --border-base 2px, --border-thick 2.5px (the board frame uses 2.5px).\n- Motion rules are the `.nb*` keyframes and `:hover` rules in this CSS (bars grow, flame flickers, hand spins, etc.). The PNGs are taken with animations disabled (end state).\n\n```css\n"+css+"\n```\n"+extra_section)
JS=r"""()=>{
const out=[];
function walk(el,depth){
 const tag=el.tagName.toLowerCase();
 if(['style','link','script','title','meta'].includes(tag))return;
 if(el.closest&&el.closest('svg')&&tag!=='svg')return;
 const r=el.getBoundingClientRect(); const cs=getComputedStyle(el);
 if(cs.display==='none'){return}
 const own=[...el.childNodes].filter(n=>n.nodeType===3).map(n=>n.textContent.replace(/\s+/g,' ').trim()).filter(Boolean).join(' ');
 const hasBg=cs.backgroundColor!=='rgba(0, 0, 0, 0)'||cs.backgroundImage!=='none';
 const bw=parseFloat(cs.borderTopWidth)||0, hasBorder=bw>0&&cs.borderTopStyle!=='none';
 const hasShadow=cs.boxShadow!=='none';
 const keep=tag==='svg'||tag==='input'||tag==='a'||tag==='button'||own||hasBg||hasBorder||hasShadow;
 let d=depth;
 if(keep&&r.width>0&&r.height>0){
  const f=n=>Math.round(n*100)/100;
  const o={d:depth,tag,cls:(typeof el.className==='string'?el.className:''),box:[f(r.x),f(r.y),f(r.width),f(r.height)]};
  if(tag==='svg'){o.icon=el.getAttribute('aria-label')||'';}
  if(tag==='a')o.href=el.getAttribute('href');
  if(tag==='input'){o.ph=el.placeholder;o.type=el.type;o.val=el.value;o.checked=el.checked}
  if(own)o.text=own;
  if(hasBg)o.bg=cs.backgroundColor+(cs.backgroundImage!=='none'?' + '+cs.backgroundImage:'');
  if(hasBorder)o.border=cs.borderTopWidth+' '+cs.borderTopStyle+' '+cs.borderTopColor;
  if(hasShadow)o.shadow=cs.boxShadow;
  const rad=cs.borderTopLeftRadius; if(parseFloat(rad)>0)o.radius=rad;
  if(own||tag==='input'){o.font=cs.fontFamily.split(',')[0].replace(/"/g,'')+' '+cs.fontSize+'/'+cs.lineHeight+' w'+cs.fontWeight+' '+cs.color+(cs.letterSpacing!=='normal'?' ls '+cs.letterSpacing:'')+(cs.textTransform!=='none'?' '+cs.textTransform:'')}
  if(tag!=='svg'){const p=cs.padding; if(p!=='0px')o.pad=p; if(cs.display.includes('flex')||cs.display.includes('grid')){o.disp=cs.display+(cs.display.includes('grid')?' cols '+cs.gridTemplateColumns+' rows '+cs.gridTemplateRows:' '+cs.flexDirection)+' gap '+cs.gap}}
  out.push(o); d=depth+1;
 }
 if(tag==='svg')return;
 for(const c of el.children)walk(c,d);
}
walk(document.body,0); return out;}"""
with sync_playwright() as p:
    b=p.chromium.launch(executable_path='/Applications/Google Chrome.app/Contents/MacOS/Google Chrome')
    for n in names:
        pg=b.new_page(viewport={'width':1440,'height':810})
        pg.goto('file://'+os.path.join(bd,n+'.html')); pg.wait_for_load_state('networkidle'); pg.wait_for_timeout(300)
        nodes=pg.evaluate(JS); pg.close()
        title=[v['title'] for k,v in canvas['boards'].items() if k.startswith(n+'.')][0]
        L=[f"# Board {n}: {title}\n",
           "- Source: `source/%s.dc.html`; picture: `boards/%s.png`; rectangles: `boards/%s.rects.json`.\n"%(n,n,n),
           "- Canvas size 1440x810 (canvas.json). Shared CSS, fonts, frame and motion rules: `spec/_shared.md`.",
           "- Coordinates below are CSS px from the board's top-left, `[x,y,w,h]`, read from the DOM (getBoundingClientRect).",
           "- Colours are computed values (rgb); the candy palette hex values are in `_shared.md` (`--candy-*`, `--ink` #1C1917, `--bg-canvas` #FFF9F0, `--bg-surface` #FFFDF8, `--bg-muted` #F3ECE0).",
           "- Every text string is copied exactly from the DOM, diacritics kept. Numbers in this board are static sample data in the HTML (no formulas); bar heights and widths are the percentages in the element's inline style (see the `source` file).",
           "","## Element tree (hierarchy = nesting; one element per bullet)\n"]
        for o in nodes:
            ind='  '*o['d']
            k=o['tag']; name=('icon "%s"'%o['icon']) if k=='svg' else k+('.'+o['cls'].replace(' ','.') if o['cls'] else '')
            parts=[f"{name} {o['box']}"]
            if 'href' in o and o['href']: parts.append(f"link -> {o['href']}")
            if 'text' in o: parts.append(f"text: \"{o['text']}\"")
            if k=='input': parts.append(f"input type={o['type']} placeholder=\"{o['ph']}\" value=\"{o['val']}\" checked={o['checked']}")
            for key,lab in (('bg','bg'),('border','border'),('shadow','shadow'),('radius','radius'),('font','font'),('pad','padding'),('disp','layout')):
                if key in o: parts.append(f"{lab}: {o[key]}")
            L.append(ind+'- '+'; '.join(parts))
        icons=sorted({o['icon'] for o in nodes if o['tag']=='svg' and o.get('icon')})
        links=sorted({(o['href']) for o in nodes if o.get('href')})
        L+=["","## Icons and stickers used (aria-label names)\n"]+['- '+i for i in icons]
        L+=["","## Where controls lead (href values)\n"]+['- '+l for l in links]
        L+=["","## Motion and hover","- Hover: `.nb:hover` moves the element by translate(-1px,-1px) and grows the shadow to 5px 5px 0 #1C1917 (90ms, cubic-bezier(.2,.8,.2,1)); `.nav:hover` sets background var(--bg-muted); see `_shared.md`.","- Icon animation classes (`nb-*`) present in this board's markup: "+(', '.join(sorted(set(re.findall(r'class=\"(nb-[a-z0-9-]+)\"',open(os.path.join(here,'source',n+'.dc.html'),encoding='utf-8').read()))))or 'none')+".","- Reduced motion: transitions off under prefers-reduced-motion (see `_shared.md`)."]
        open(os.path.join(sp,n+'.md'),'w',encoding='utf-8').write('\n'.join(L)+'\n')
        print(n,len(nodes))
    b.close()
