#include <stdint.h>
#include <stdio.h>
typedef struct {uint64_t tag,bits;} Value;
extern void assign_literal(Value *,const Value *);
extern void assign_copy(Value *,const Value *);
extern Value read_slot(const Value *);
static int equal(Value a,Value b){return a.tag==b.tag&&a.bits==b.bits;}
int main(void){
    Value state[3]={{1,11},{3,0x400921fb54442d18},{1,99}};
    Value untouched=state[2];
    assign_literal(&state[0],0);
    if(!equal(read_slot(&state[0]),(Value){2,UINT64_C(0x1122334455667788)}))return 1;
    assign_copy(&state[0],&state[1]);
    if(!equal(read_slot(&state[0]),state[1]))return 2;
    state[1]=(Value){1,42};assign_copy(&state[0],&state[1]);
    if(!equal(read_slot(&state[0]),state[1]))return 3;
    assign_copy(&state[0],&state[0]);
    if(!equal(read_slot(&state[0]),state[1])||!equal(state[2],untouched))return 4;
    puts("ARM64 state assignment/readback: 4/4 passed; persistent caller slots, alias safe");
    return 0;
}
