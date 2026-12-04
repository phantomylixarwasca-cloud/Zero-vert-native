"""Model the runtime GML candidate-cache algorithm; not Android performance."""
import random, math
rng=random.Random(64)
def overlaps(b,c):
    return not (b[2]<c[0] or b[0]>c[2] or b[3]<c[1] or b[1]>c[3])
def select(groups,cam,ids):
    visible=[]
    count=0
    total=sum(g[1] for g in groups)
    for i in ids:
        b,n=groups[i]
        if overlaps(b,cam):
            visible.append(i)
            count+=n
            if len(visible)>8:break
    return None if len(visible)>8 or count>total*.65 else visible
checks=hits=old_tests=new_tests=0
for s in range(20):
    groups=[]
    for i in range(160):
        x,y=rng.randint(-2048,10000),rng.randint(-2048,10000)
        groups.append(((x,y,x+rng.randint(1,1024),y+rng.randint(1,1024)),rng.randint(1,256)*6))
    cache=None
    x=y=0
    for t in range(200):
        if t%20==0:x,y=rng.randint(-2048,10000),rng.randint(-2048,10000)
        else:x+=rng.randint(-24,24);y+=rng.randint(-24,24)
        cam=(x-128,y-128,x+720+128,y+420+128)
        key=(math.floor(cam[0]/256),math.floor(cam[1]/256),math.ceil(cam[2]/256),math.ceil(cam[3]/256),len(groups))
        if cache is None or cache[0]!=key:
            outer=tuple(v*256 for v in key[:4])
            ids=[i for i,(b,n) in enumerate(groups) if overlaps(b,outer)]
            cache=(key,ids)
            new_tests+=len(groups)
        else:hits+=1
        ids=cache[1]
        assert [i for i,(b,n) in enumerate(groups) if overlaps(b,cam)]==[i for i in ids if overlaps(groups[i][0],cam)]
        assert select(groups,cam,range(len(groups)))==select(groups,cam,ids)
        old_tests+=len(groups);new_tests+=len(ids);checks+=1
assert checks==4000 and hits>0 and new_tests<old_tests
print("CAMERA_CACHE_EQUIVALENCE",checks,"views",hits,"cache hits",old_tests,"baseline full-scan candidates vs",new_tests,"cached candidates (synthetic upper bounds)")
