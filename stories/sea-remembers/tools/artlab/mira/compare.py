"""Lay out Bevy or Humanoit camera crops beside matching concept cells."""
from pathlib import Path
from PIL import Image, ImageDraw
import sys

ROOT = Path(__file__).resolve().parents[3]
source = ROOT / "target" / (sys.argv[1] if len(sys.argv)>1 else "mira-orbit")
destination = Path(sys.argv[2]) if len(sys.argv)>2 else ROOT/"docs/sea-remembers/artlab"
destination.mkdir(parents=True,exist_ok=True)
label = sys.argv[3] if len(sys.argv)>3 else "BEVY"
for kind in ("face","body"):
    ref = Image.open(ROOT/f"assets/artlab/mira/mira-{kind}-eight.png")
    width = 360 if kind=="face" else 272
    height = 360 if kind=="face" else 488
    board = Image.new("RGB",(width*4, height*4+4*26),"#19202a")
    for i in range(8):
        cell = i%4
        row = i//4
        x0 = (cell*ref.width)//4
        y0 = row*ref.height//2
        concept = ref.crop((x0,y0,x0+ref.width//4,y0+ref.height//2))
        render = Image.open(source/f"{kind}-{i}.png")
        # Keep the lens fixed. Crop unused horizontal space, never warp a view.
        for n,im in enumerate([concept,render]):
            x=width*cell
            y=(row*2+n)*(height+26)
            half=round(im.height*width/height/2)
            if n:
                mid=im.width//2
            elif kind=="face":
                # A square crop inside a square cell used to clamp every
                # requested center to the middle, offsetting the front by 30px.
                mid=[251,224,227,223,242,220,216,215][i]
                im=ref.crop((0,y0,ref.width,y0+ref.height//2))
                mid+=x0
            else:
                mid=[247,202,172,128,245,202,167,132][i]
                mid=max(half,min(im.width-half,mid))
            tile=im.crop((mid-half,0,mid+half,im.height)).resize((width,height),Image.Resampling.LANCZOS)
            board.paste(tile,(x,y+26))
            pen=ImageDraw.Draw(board,'RGBA')
            pen.text((x+9,y+6),f"{label if n else 'CONCEPT'}     {i*45} deg",fill='#ffdfb6')
            for j in range(1,12):
                pen.line((x+width*j/12,y+26,x+width*j/12,y+26+height-1),fill=(50,43,34,46))
                pen.line((x,y+26+height*j/12,x+width-1,y+26+height*j/12),fill=(50,43,34,46))
    board.save(destination/f"mira-{kind}-grid.jpg", quality=94,subsampling=0)
