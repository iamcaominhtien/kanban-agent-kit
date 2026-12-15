import re,sys,glob,os
src=os.path.join(os.path.dirname(os.path.abspath(__file__)),'source'); out=sys.argv[1]; os.makedirs(out,exist_ok=True)
for f in glob.glob(src+'/*.dc.html'):
    t=open(f,encoding='utf-8').read()
    t=re.sub(r'<script[^>]*>.*?</script>','',t,flags=re.S)
    t=re.sub(r'</?(x-dc|helmet)>','',t)
    t=t.replace('<body>','<body style="margin:0">')
    open(os.path.join(out,os.path.basename(f).replace('.dc.html','.html')),'w',encoding='utf-8').write(t)
