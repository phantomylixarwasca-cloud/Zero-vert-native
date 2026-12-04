"""Reference first-fit equivalence test. Simulated grid, not game benchmark."""
import random
r=random.Random(0x602)
def place(sizes,guarded):
    w,h=22,15
    occupied=set()
    positions=[]
    reads=invalid=0
    page=0
    for a,b in sizes:
        while True:
            found=False
            for y in range(h):
                for x in range(w):
                    if (x,y) in occupied:continue
                    possible=x+a<=w and y+b<=h
                    for ix in range(a):
                        if guarded and not possible:break
                        for iy in range(b):
                            if guarded and not possible:break
                            reads+=1
                            if x+ix>=w or y+iy>=h:invalid+=1
                            if (x+ix,y+iy) in occupied:possible=False
                    if possible:
                        occupied.update((x+ix,y+iy) for ix in range(a) for iy in range(b))
                        positions.append((page,x,y))
                        found=True
                        break
                if found:break
            if found:break
            page+=1
            occupied.clear()
    return positions,reads,invalid
before=after=bad=0
for _ in range(60):
    sizes=[(r.randint(1,7),r.randint(1,6)) for _ in range(180)]
    x=place(sizes,False);y=place(sizes,True)
    assert x[0]==y[0] and y[2]==0
    before+=x[1];after+=y[1];bad+=x[2]
print(f"SYNTHETIC_EQUIVALENCE 10800 items; original reads={before}, guarded={after}, original OOB={bad}, guarded OOB=0")
