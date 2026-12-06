import sys, zipfile, struct, zlib
out = sys.argv[1]

def png(w, h, rgb):
    raw = b''.join(b'\x00' + bytes(rgb) * w for _ in range(h))
    def chunk(t, d): return struct.pack('>I', len(d)) + t + d + struct.pack('>I', zlib.crc32(t + d) & 0xffffffff)
    return b'\x89PNG\r\n\x1a\n' + chunk(b'IHDR', struct.pack('>IIBBBBB', w, h, 8, 2, 0, 0, 0)) + chunk(b'IDAT', zlib.compress(raw)) + chunk(b'IEND', b'')

P = 'xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main" xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships" xmlns:p="http://schemas.openxmlformats.org/presentationml/2006/main"'
REL = 'http://schemas.openxmlformats.org/officeDocument/2006/relationships'

def para(text, bullet=None):
    ppr = '' if bullet is None else ('<a:pPr><a:buChar char="•"/></a:pPr>' if bullet else '<a:pPr><a:buNone/></a:pPr>')
    runs = ''.join(f'<a:r><a:t>{t}</a:t></a:r>' for t in (text if isinstance(text, list) else [text]))
    return f'<a:p>{ppr}{runs}</a:p>'

def sp(paras):
    return f'<p:sp><p:txBody><a:bodyPr/>{"".join(paras)}</p:txBody></p:sp>'

def slide(shapes):
    return f'<?xml version="1.0" encoding="UTF-8" standalone="yes"?><p:sld {P}><p:cSld><p:spTree>{"".join(shapes)}</p:spTree></p:cSld></p:sld>'

pic = '<p:pic><p:nvPicPr><p:cNvPr id="4" name="Picture"/></p:nvPicPr><p:blipFill><a:blip r:embed="rIdImg"/></p:blipFill><p:spPr><a:xfrm><a:off x="0" y="0"/><a:ext cx="1905000" cy="952500"/></a:xfrm></p:spPr></p:pic>'

slide1 = slide([sp([para('Welcome to Photosynthesis')]), sp([para('Plants turn light into energy.'), para('Chlorophyll', True), para(['Carbon ', 'dioxide']), para('Water &amp; light', True)]), pic, sp([para('1 / 2')])])
slide2 = slide([sp([para('Key equation')]), sp([para('6CO2 + 6H2O → C6H12O6 + 6O2'), para('&lt;script&gt;alert(1)&lt;/script&gt;')])])
notes1 = f'<?xml version="1.0" encoding="UTF-8"?><p:notes {P}><p:cSld><p:spTree>{sp([para("Ask learners what plants eat.")])}{sp([para("1")])}</p:spTree></p:cSld></p:notes>'

files = {
 '[Content_Types].xml': '<?xml version="1.0" encoding="UTF-8"?><Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types"><Default Extension="png" ContentType="image/png"/><Default Extension="xml" ContentType="application/xml"/><Default Extension="rels" ContentType="application/vnd.openxmlformats-package.relationships+xml"/><Override PartName="/ppt/presentation.xml" ContentType="application/vnd.openxmlformats-officedocument.presentationml.presentation.main+xml"/></Types>',
 '_rels/.rels': f'<?xml version="1.0" encoding="UTF-8"?><Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="rId1" Type="{REL}/officeDocument" Target="ppt/presentation.xml"/></Relationships>',
 'ppt/presentation.xml': f'<?xml version="1.0" encoding="UTF-8"?><p:presentation {P}><p:sldIdLst><p:sldId id="256" r:id="rId2"/><p:sldId id="257" r:id="rId3"/></p:sldIdLst></p:presentation>',
 'ppt/_rels/presentation.xml.rels': f'<?xml version="1.0" encoding="UTF-8"?><Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="rId3" Type="{REL}/slide" Target="slides/slide2.xml"/><Relationship Id="rId2" Type="{REL}/slide" Target="slides/slide1.xml"/></Relationships>',
 'ppt/slides/slide1.xml': slide1,
 'ppt/slides/slide2.xml': slide2,
 'ppt/slides/_rels/slide1.xml.rels': f'<?xml version="1.0" encoding="UTF-8"?><Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="rIdImg" Type="{REL}/image" Target="../media/image1.png"/><Relationship Id="rIdN" Type="{REL}/notesSlide" Target="../notesSlides/notesSlide1.xml"/><Relationship Id="rIdX" Type="{REL}/image" Target="https://evil.test/x.png" TargetMode="External"/></Relationships>',
 'ppt/notesSlides/notesSlide1.xml': notes1,
}
with zipfile.ZipFile(out, 'w', zipfile.ZIP_DEFLATED) as z:
    for name, data in files.items():
        z.writestr(name, data)
    z.writestr('ppt/media/image1.png', png(8, 4, (212, 175, 55)))
