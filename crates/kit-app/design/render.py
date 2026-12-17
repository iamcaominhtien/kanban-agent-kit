"""Render boards (static copies made by build_static.py) to PNG + rects.json.
Usage: python3 render.py BOARDS_DIR [NAME ...]   (no NAME: the 14 original boards; env BOARD_OUT: output folder)"""
import sys,os,json
from playwright.sync_api import sync_playwright
bd=sys.argv[1]; out=os.environ.get('BOARD_OUT') or os.path.join(os.path.dirname(os.path.abspath(__file__)),'boards')
names=sys.argv[2:] or "Overview Projects Sessions Session Usage Loaded Context Insights Live Settings States Palette Turnoff AiRun".split()
JS=r"""()=>{
const res=[];const root=document.body;
const all=root.querySelectorAll('*');
for(const el of all){
 const tag=el.tagName.toLowerCase(); if(['style','link','script','title','meta','head','path','circle','rect','g','line','polyline','polygon','text','defs','ellipse'].includes(tag)&&!(tag==='text'))continue;
 if(el.closest('svg')&&tag!=='svg')continue;
 const r=el.getBoundingClientRect(); if(r.width<=0||r.height<=0)continue;
 const cs=getComputedStyle(el); if(cs.display==='none'||cs.visibility==='hidden'||cs.opacity==='0')continue;
 const own=[...el.childNodes].filter(n=>n.nodeType===3).map(n=>n.textContent.trim()).filter(Boolean).join(' ');
 const hasBg=cs.backgroundColor!=='rgba(0, 0, 0, 0)'||cs.backgroundImage!=='none';
 const hasBorder=parseFloat(cs.borderTopWidth)>0&&cs.borderTopStyle!=='none';
 const hasShadow=cs.boxShadow!=='none';
 const interactive=['a','button','input','select','textarea','svg','img'].includes(tag)||el.hasAttribute('tabindex');
 if(!(own||hasBg||hasBorder||hasShadow||interactive))continue;
 let label=tag; if(el.className&&typeof el.className==='string')label+='.'+el.className.trim().split(/\s+/).join('.');
 if(tag==='svg')label='icon '+(el.getAttribute('aria-label')||'');
 if(tag==='a')label+=' -> '+el.getAttribute('href');
 if(tag==='input')label+=' placeholder="'+(el.placeholder||'')+'" type='+el.type;
 const o={label,x:+(r.x).toFixed(2),y:+(r.y).toFixed(2),w:+(r.width).toFixed(2),h:+(r.height).toFixed(2)};
 if(own)o.text=own; if(hasBg)o.bg=cs.backgroundColor; if(hasBorder)o.border=cs.borderTopWidth+' '+cs.borderTopColor; if(hasShadow)o.shadow=cs.boxShadow; if(parseFloat(cs.borderTopLeftRadius)>0)o.radius=cs.borderTopLeftRadius;
 if(own)o.font=cs.fontFamily.split(',')[0]+' '+cs.fontSize+'/'+cs.lineHeight+' '+cs.fontWeight+' '+cs.color;
 res.push(o);}
return res;}"""
with sync_playwright() as p:
    b=p.chromium.launch(executable_path='/Applications/Google Chrome.app/Contents/MacOS/Google Chrome'); 
    for n in names:
        pg=b.new_page(viewport={'width':1440,'height':810})
        pg.goto('file://'+os.path.join(bd,n+'.html')); pg.wait_for_load_state('networkidle'); pg.evaluate('document.fonts.ready'); pg.wait_for_timeout(500)
        fonts=pg.evaluate("[...document.fonts].filter(f=>f.status==='loaded').map(f=>f.family+' '+f.weight)")
        pg.screenshot(path=os.path.join(out,n+'.png'),animations='disabled',clip={'x':0,'y':0,'width':1440,'height':810})
        rects=pg.evaluate(JS)
        json.dump({'board':n,'viewport':[1440,810],'source':'DOM getBoundingClientRect','fontsLoaded':fonts,'scrollSize':pg.evaluate('[document.documentElement.scrollWidth,document.documentElement.scrollHeight]'),'rects':rects},open(os.path.join(out,n+'.rects.json'),'w'),ensure_ascii=False,indent=1)
        print(n,len(rects),fonts[:3],pg.evaluate('[document.documentElement.scrollWidth,document.documentElement.scrollHeight]'))
        pg.close()
    b.close()
