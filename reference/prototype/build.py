from pathlib import Path
import base64,sys
here=Path(__file__).resolve().parent
def build():
    css=(here/'atlas.css').read_text(encoding='utf8')
    for font in ['latin','cyrillic']:
        encoded=base64.b64encode((here/'assets'/(font+'.woff2')).read_bytes()).decode('ascii')
        css=css.replace('__FONT_'+font+'__',encoded)
    return (here/'layout.html').read_text(encoding='utf8').replace('__STYLE__',css).replace('__SCRIPT__',(here/'atlas.js').read_text(encoding='utf8')).encode('utf8')
if __name__=='__main__':
    dest=here.parent/'Atlas-Next.html'
    data=build()
    if sys.argv[1:]==['--check']:
        if data!=dest.read_bytes():raise SystemExit('Reference HTML differs from split sources')
        print('PASS · exact prototype rebuild')
    elif len(sys.argv)==1:
        dest.write_bytes(data)
        print(dest)
    else: raise SystemExit('Usage: python3 prototype/build.py [--check]')
