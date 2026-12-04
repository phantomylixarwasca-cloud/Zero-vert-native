#!/usr/bin/env python3
"""Embed individually uploaded HUD sprites. The original APK assets stay unchanged."""
from pathlib import Path
import base64, subprocess, shutil, sys
root=Path(sys.argv[1])/'smali_classes2/com/zerosievert/test'
here=Path(__file__).parent
mapping={
  "select": "001b04820e88ad56e85ef27a0c",
  "r2": "00e054820e8da693a86a570cba",
  "fire_left": "00a5a8820e87bbc23f9318442c",
  "x": "007e90820ea6e09e41de0c9922",
  "l2": "00e114820e84a0cb8c69153ca1",
  "l3": "00f258820e83d35d39e1ea86aa",
  "y": "00feac820e9e2864cc3b400153",
  "a": "00784c820e8a40ec6b60362201",
  "b": "0074bc820e8dece0b360ddd8b8",
  "l1": "00346c820e80ccf7882291fe35",
  "r1": "00a528820ea340a4adfd58b1ff",
  "r3": "00f564820eb1c70b8093a4f3b7",
  "map": "006f58820eb48aacd91e18698a",
  "pda": "004070820ea1a3b8ca66d2e092",
  "start": "004a38820e80c890726f651e5a",
  "up": "00c1f0820eb38aab2095d91d0d",
  "ls": "00a170820e86fddc19cc0a00e7",
  "rs": "00a170820e86fddc19cc0a00e7",
  "ls_cap": "008dd4820eb475f19183d85353",
  "rs_cap": "00e114820e84a0cb8c69153ca1"
}
# Use the JDK ImageIO already available for the Android compiler.
# No external image-processing dependencies are needed.
import tempfile
java_source=r'''
import java.awt.*;
import java.awt.image.BufferedImage;
import java.io.*;
import javax.imageio.ImageIO;
public class HudPng {
    public static void main(String[] args) throws Exception {
        BufferedImage src=ImageIO.read(new File(args[0]));
        if(src==null) throw new IOException("Invalid PNG: "+args[0]);
        int w=src.getWidth(), h=src.getHeight();
        boolean cap=args[2].equals("ls_cap");
        if(cap){
            int d=Math.max(1,(int)(Math.min(w,h)*.39));
            src=src.getSubimage((w-d)/2,(h-d)/2,d,d);
            w=d;h=d;
        }
        int x0=w,y0=h,x1=-1,y1=-1;
        for(int y=0;y<h;y++) for(int x=0;x<w;x++){
            if((src.getRGB(x,y)>>>24)>12){
                x0=Math.min(x0,x); y0=Math.min(y0,y);
                x1=Math.max(x1,x); y1=Math.max(y1,y);
            }
        }
        if(x1<x0||y1<y0)throw new IOException("Empty PNG: "+args[0]);
        src=src.getSubimage(x0,y0,x1-x0+1,y1-y0+1);
        double scale=192.0/Math.max(src.getWidth(),src.getHeight());
        w=Math.max(1,(int)Math.round(src.getWidth()*scale));
        h=Math.max(1,(int)Math.round(src.getHeight()*scale));
        BufferedImage out=new BufferedImage(w,h,BufferedImage.TYPE_INT_ARGB);
        Graphics2D g=out.createGraphics();
        g.setRenderingHint(RenderingHints.KEY_INTERPOLATION,RenderingHints.VALUE_INTERPOLATION_BICUBIC);
        g.setRenderingHint(RenderingHints.KEY_RENDERING,RenderingHints.VALUE_RENDER_QUALITY);
        g.drawImage(src,0,0,w,h,null);
        g.dispose();
        for(int y=0;y<h;y++)for(int x=0;x<w;x++){
            int p=out.getRGB(x,y), alpha=p>>>24;
            if(cap){
                double dx=(x+.5-w/2.0)/(w/2.0),dy=(y+.5-h/2.0)/(h/2.0);
                if(dx*dx+dy*dy>1) alpha=0;
            }
            if(alpha==0){out.setRGB(x,y,0);continue;}
            out.setRGB(x,y,(alpha<<24)|(p&0x00f8f8f8));
        }
        if(!ImageIO.write(out,"png",new File(args[1])))throw new IOException("PNG writer missing");
    }
}
'''
with tempfile.TemporaryDirectory(prefix='hud-png-') as tmp:
    tmp=Path(tmp)
    source=tmp/'HudPng.java'
    source.write_text(java_source)
    subprocess.run(['javac',str(source)],check=True)
    data={}
    for name,ident in mapping.items():
        path=here/('file_000000'+ident+'.png')
        assert path.is_file(),path
        target=tmp/(name+'.png')
        subprocess.run(['java','-Djava.awt.headless=true','-cp',str(tmp),'HudPng',str(path),str(target),name],check=True)
        png=target.read_bytes()
        assert png.startswith(b'\x89PNG\r\n\x1a\n'),name
        data[name]=base64.b64encode(png).decode()
        print('Prepared HUD sprite:',name,len(png),'bytes',flush=True)
code=r'''.class public final Lcom/zerosievert/test/HudTextures;
.super Ljava/lang/Object;
.field private static final cache:Ljava/util/HashMap;
.method static constructor <clinit>()V
    .locals 1
    new-instance v0,Ljava/util/HashMap;
    invoke-direct {v0},Ljava/util/HashMap;-><init>()V
    sput-object v0,Lcom/zerosievert/test/HudTextures;->cache:Ljava/util/HashMap;
    return-void
.end method
.method private static bitmap(Ljava/lang/String;)Landroid/graphics/Bitmap;
    .locals 5
    sget-object v0,Lcom/zerosievert/test/HudTextures;->cache:Ljava/util/HashMap;
    invoke-virtual {v0,p0},Ljava/util/HashMap;->get(Ljava/lang/Object;)Ljava/lang/Object;
    move-result-object v1
    check-cast v1,Landroid/graphics/Bitmap;
    if-eqz v1,:load
    return-object v1
    :load
'''
for i,(name,b64) in enumerate(data.items()):
    code+=f'''    const-string v2,"{name}"
    invoke-virtual {{p0,v2}},Ljava/lang/String;->equals(Ljava/lang/Object;)Z
    move-result v2
    if-eqz v2,:next_{i}
    const-string v2,"{b64}"
    goto/16 :decode
    :next_{i}
'''
code+=r'''    const/4 v1,0x0
    return-object v1
    :decode
    const/4 v3,0x0
    invoke-static {v2,v3},Landroid/util/Base64;->decode(Ljava/lang/String;I)[B
    move-result-object v2
    array-length v4,v2
    invoke-static {v2,v3,v4},Landroid/graphics/BitmapFactory;->decodeByteArray([BII)Landroid/graphics/Bitmap;
    move-result-object v1
    invoke-virtual {v0,p0,v1},Ljava/util/HashMap;->put(Ljava/lang/Object;Ljava/lang/Object;)Ljava/lang/Object;
    return-object v1
.end method
.method public static draw(Landroid/graphics/Canvas;Lcom/zerosievert/test/ControlLayout$Definition;Landroid/graphics/RectF;FZFFZ)Z
    .locals 9
    move-object v0,p0
    move-object v1,p2
    iget-object v2,p1,Lcom/zerosievert/test/ControlLayout$Definition;->id:Ljava/lang/String;
    # The directional pad is drawn once at its upper region.
    const-string v3,"down"
    invoke-virtual {v2,v3},Ljava/lang/String;->equals(Ljava/lang/Object;)Z
    move-result v3
    if-nez v3,:done
    const-string v3,"left"
    invoke-virtual {v2,v3},Ljava/lang/String;->equals(Ljava/lang/Object;)Z
    move-result v3
    if-nez v3,:done
    const-string v3,"right"
    invoke-virtual {v2,v3},Ljava/lang/String;->equals(Ljava/lang/Object;)Z
    move-result v3
    if-nez v3,:done
    const-string v3,"up"
    invoke-virtual {v2,v3},Ljava/lang/String;->equals(Ljava/lang/Object;)Z
    move-result v3
    if-eqz v3,:normal_bounds
    new-instance v3,Landroid/graphics/RectF;
    invoke-direct {v3,v1},Landroid/graphics/RectF;-><init>(Landroid/graphics/RectF;)V
    invoke-virtual {v1},Landroid/graphics/RectF;->width()F
    move-result v4
    iget v5,v3,Landroid/graphics/RectF;->left:F
    sub-float/2addr v5,v4
    iput v5,v3,Landroid/graphics/RectF;->left:F
    iget v5,v3,Landroid/graphics/RectF;->right:F
    add-float/2addr v5,v4
    iput v5,v3,Landroid/graphics/RectF;->right:F
    iget v5,v3,Landroid/graphics/RectF;->bottom:F
    add-float/2addr v5,v4
    add-float/2addr v5,v4
    iput v5,v3,Landroid/graphics/RectF;->bottom:F
    move-object v1,v3
    :normal_bounds
    invoke-static {v2},Lcom/zerosievert/test/HudTextures;->bitmap(Ljava/lang/String;)Landroid/graphics/Bitmap;
    move-result-object v3
    if-nez v3,:found
    const/4 v0,0x0
    return v0
    :found
    new-instance v4,Landroid/graphics/Paint;
    const/4 v5,0x3
    invoke-direct {v4,v5},Landroid/graphics/Paint;-><init>(I)V
    const/high16 v5,0x437f0000
    mul-float/2addr v5,p3
    float-to-int v5,v5
    invoke-virtual {v4,v5},Landroid/graphics/Paint;->setAlpha(I)V
    const/4 v5,0x0
    invoke-virtual {v0,v3,v5,v1,v4},Landroid/graphics/Canvas;->drawBitmap(Landroid/graphics/Bitmap;Landroid/graphics/Rect;Landroid/graphics/RectF;Landroid/graphics/Paint;)V
    invoke-virtual {p1},Lcom/zerosievert/test/ControlLayout$Definition;->stick()Z
    move-result v3
    if-eqz v3,:done
    const-string v3,"ls"
    invoke-virtual {v2,v3},Ljava/lang/String;->equals(Ljava/lang/Object;)Z
    move-result v3
    if-eqz v3,:right
    const-string v2,"ls_cap"
    goto :cap
    :right
    const-string v2,"rs_cap"
    :cap
    invoke-static {v2},Lcom/zerosievert/test/HudTextures;->bitmap(Ljava/lang/String;)Landroid/graphics/Bitmap;
    move-result-object v3
    if-eqz v3,:done
    invoke-virtual {v1},Landroid/graphics/RectF;->width()F
    move-result v6
    const v7,0x3e99999a
    mul-float/2addr v7,v6
    move/from16 v8,p5
    mul-float/2addr v8,v7
    invoke-virtual {v1},Landroid/graphics/RectF;->centerX()F
    move-result v2
    add-float/2addr v2,v8
    move/from16 v8,p6
    mul-float/2addr v8,v7
    invoke-virtual {v1},Landroid/graphics/RectF;->centerY()F
    move-result v1
    add-float/2addr v1,v8
    const v7,0x3e570a3d
    mul-float/2addr v7,v6
    new-instance v6,Landroid/graphics/RectF;
    sub-float v8,v2,v7
    sub-float v5,v1,v7
    add-float/2addr v2,v7
    add-float/2addr v1,v7
    invoke-direct {v6,v8,v5,v2,v1},Landroid/graphics/RectF;-><init>(FFFF)V
    const/4 v5,0x0
    invoke-virtual {v0,v3,v5,v6,v4},Landroid/graphics/Canvas;->drawBitmap(Landroid/graphics/Bitmap;Landroid/graphics/Rect;Landroid/graphics/RectF;Landroid/graphics/Paint;)V
    :done
    const/4 v0,0x1
    return v0
.end method
'''
(root/'HudTextures.smali').write_text(code)
p=root/'PadPainter.smali'
s=p.read_text()
anchor='.method public control(Landroid/graphics/Canvas;Lcom/zerosievert/test/ControlLayout$Definition;Landroid/graphics/RectF;FZFFZ)V\n    .locals 10\n'
assert s.count(anchor)==1
s=s.replace(anchor,anchor+'''    invoke-static/range {p1 .. p8},Lcom/zerosievert/test/HudTextures;->draw(Landroid/graphics/Canvas;Lcom/zerosievert/test/ControlLayout$Definition;Landroid/graphics/RectF;FZFFZ)Z
    move-result v0
    if-eqz v0,:vector_fallback
    return-void
    :vector_fallback
''')
p.write_text(s)
print('Embedded',len(data),'individual PNG textures, including unified directional pad and independent analog caps.')
