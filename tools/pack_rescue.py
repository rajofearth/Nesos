"""Convert embedded JPEG textures to PNG for the default Bevy image loader."""
import io, json, struct
from pathlib import Path
from PIL import Image
for name in ['metal_toolbox','medical_box','wooden_military_crate','vintage_radio_transceiver']:
    p = Path('assets') / (name+'.glb')
    data=p.read_bytes()
    n=struct.unpack_from('<I',data,12)[0]
    doc=json.loads(data[20:20+n])
    blob=data[28+n:]
    views=doc['bufferViews']
    images={i['bufferView']:i for i in doc['images']}
    out=bytearray()
    for i,v in enumerate(views):
        offset=v.get('byteOffset',0)
        b=blob[offset:offset+v['byteLength']]
        if i in images:
            im=Image.open(io.BytesIO(b))
            if 'diff' not in images[i].get('name',''):
                im.thumbnail((512,512))
            buf=io.BytesIO()
            im.save(buf,format='PNG')
            b=buf.getvalue()
            images[i]['mimeType']='image/png'
        v.update(byteOffset=len(out),byteLength=len(b))
        out+=b
        out+=bytes(-len(out)%4)
    doc['buffers'][0]['byteLength']=len(out)
    j=json.dumps(doc,separators=(',',':')).encode()
    j+=b' '*(-len(j)%4)
    p.write_bytes(struct.pack('<4sIII4s',b'glTF',2,28+len(j)+len(out),len(j),b'JSON')+j+struct.pack('<I4s',len(out),b'BIN\0')+out)
