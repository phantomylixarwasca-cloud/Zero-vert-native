import random
def group(quads):
    groups=[]
    for i,q in enumerate(quads):
        if groups:
            ids,old=groups[-1]
            bounds=(min(q[0],old[0]),min(q[1],old[1]),max(q[2],old[2]),max(q[3],old[3]))
            if len(ids)*6<1536 and bounds[2]-bounds[0]<=1024 and bounds[3]-bounds[1]<=1024:
                ids.append(i);groups[-1]=(ids,bounds);continue
        if len(groups)>=160:return []
        groups.append(([i],q))
    return groups
def overlap(q,v):return not(q[2]<v[0] or q[0]>v[2] or q[3]<v[1] or q[1]>v[3])
rng=random.Random(630)
checks=active=saved=total=0
for s in range(20):
    qs=[]
    for i in range(12000):
        x,y=(rng.randrange(10000),rng.randrange(10000)) if s%2 else ((i//120%10)*960+rng.randrange(360),(i//120//10)*960+rng.randrange(360))
        qs.append((x,y,x+80,y+96))
    g=group(qs)
    for _ in range(50):
        x,y=rng.randrange(10000),rng.randrange(10000)
        v=(x-128,y-128,x+608,y+398)
        visible=[ids for ids,b in g if overlap(b,v)]
        ids=[i for group_ids in visible for i in group_ids]
        if not g or len(visible)>8 or len(ids)>len(qs)*.65:ids=list(range(len(qs)))
        else:active+=1
        assert ids==sorted(set(ids))
        assert {i for i,q in enumerate(qs) if overlap(q,v)}.issubset(ids)
        saved+=len(qs)-len(ids);total+=len(qs);checks+=1
assert active>0
print("REGIONAL_EQUIVALENCE",checks,"views; active",active,"synthetic vertices skipped",saved*6,"of",total*6)
