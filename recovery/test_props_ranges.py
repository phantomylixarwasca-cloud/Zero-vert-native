import random
def groups(quads):
    result=[]
    for i,(l,t,r,b) in enumerate(quads):
        if result:
            o,n,x0,y0,x1,y1=result[-1]
            merged=(min(l,x0),min(t,y0),max(r,x1),max(b,y1))
            if n<768 and merged[2]-merged[0]<=768 and merged[3]-merged[1]<=768:
                result[-1]=(o,n+6,*merged)
                continue
        result.append((i*6,6,l,t,r,b))
    return result
def intersects(a,b):
    return not(a[2]<b[0] or a[0]>b[2] or a[3]<b[1] or a[1]>b[3])
rng=random.Random(6201)
checks=0
for scenario in range(50):
    quads=[]
    for i in range(3000):
        x,y=rng.randrange(10000),rng.randrange(10000)
        if scenario%2==0:
            x=(i//100%10)*960+rng.randrange(400)
            y=(i//100//10)*960+rng.randrange(400)
        quads.append((x,y,x+rng.randrange(1,200),y+rng.randrange(1,200)))
    g=groups(quads)
    assert sum(v[1] for v in g)==len(quads)*6
    assert [i for o,n,*_ in g for i in range(o//6,(o+n)//6)]==list(range(len(quads)))
    for _ in range(20):
        x,y=rng.randrange(10000),rng.randrange(10000)
        view=(x-128,y-128,x+608,y+398)
        required={i for i,q in enumerate(quads) if intersects(q,view)}
        retained=[i for o,n,*bounds in g if intersects(bounds,view) for i in range(o//6,(o+n)//6)]
        assert required.issubset(retained)
        assert retained==sorted(set(retained))
        checks+=1
print("ORDERED RANGE TEST",checks,"views; no visible quad omitted or order changed")
