# A1 — durable decision understanding, contract v1

Scope: current Scalens Rust learning module. Root owns observations, decisions and acceptance. A1 is a bounded walking skeleton; provider dispatch/workplace/cancellation are explicit fakes in its consumer trial. Existing UnderstandingReceipt (9 fields/free conflict strings), PreparedDelegation and production admission are unchanged in A1. D later connects this verified aggregate to actual admission. Never advertise A1 as production prevention.

## Product behavior

Useful questions contain the missing fact/decision/conflict, actual owner, alternatives with consequences and dependencies. Zero questions is valid. Root records reviewed understanding before sealing (nonaligned receipts cannot reach successful seal). Accept answer only from declared owner with evidence, after dependencies close. An aligned reply cannot delete earlier unresolved questions. Reopening preserves finite rounds. Stale binding cannot authorize the next step.

## Public Rust seam

New public learning::decisions module. Public boundary uses serde_json::Value;typed serde structs/enums with deny_unknown_fields internally if useful. Reuse learning::Result/contract,brief::digest and learning::store lock/read/write_atomic. No dependencies/services/Worker-writable state/duplicate job ledger/arbitrary file paths.
Pure functions create(request:&Value)->Result<Value>,apply(record:&Value,event:&Value)->Result<Value>,check(record:&Value,binding:&Value)->Result<Value>.
LearningCycle methods decision_create(&self,request:&Value)->Result<Value>,decision_apply(&self,lineage_id:&str,event:&Value)->Result<Value>,decision_read(&self,lineage_id:&str)->Result<Value>.
Root adds CLI learning decision-create --request FILE,decision-apply --lineage-id ID --event FILE,decision-status --lineage-id ID. Same --state-root/learning namespace. Unknown ID returns missing-state error,never creates ready record. File decision-ID.json;ID literal ASCII alnum or hyphen,1..80chars. Namespace selected by Root-owned learning state root. Existing lock+atomic sync own CAS/write together.

## Exact inputs

Create: {schema_version:1,lineage_id:string,input_digest:64lowerhex,max_rounds:2}. Exactly2 rounds(initial+one rebrief). New independent intent requires new Root-owned lineage. Program cannot detect Root falsely declaring old decision a new intent.

Every event: {schema_version:1,event_id:string,expected_revision:u64,action:object}. event_id literal1..80chars. Exact replay of SAME complete event returns identical current record despite stale expected_revision. Reuse event_id with different bytes refuses. New event requires expected_revision==current revision. All refusals leave bytes unchanged. Maximum32events;exhaustion refuses rather than truncates.

Actions tagged by type:
- observe: {type:"observe",packet_id:string,receipt_digest:64lowerhex,status:"aligned"|"needs_context"|"conflict",questions:[Question]}. Distinct receipt consumes1round;same receipt under different event/packet refuses. Round3 refuses. Ready cannot observe again until rebind. Nonaligned requires>=1question;aligned requires no new questions and ALL previously declared current questions answered. Second unresolved observation is stored,then exhausted. Repeated question ID requires exact same definition;never overwrite changed question. First question-free aligned is ready.
- answer: {type:"answer",question_id:string,actor:string,evidence:string,resolution:string}. Exact declared owner,nonempty evidence/resolution,all dependencies answered. Only pending current question,not exhausted. Root reviews meaning externally;nonempty evidence is no proof of real owner identity. Answer does NOT make ready;another aligned reviewed observe is required.
- rebind: {type:"rebind",input_digest:64lowerhex,reason:string}. Different digest required. Preserve rounds/events;clear current question set,old questions/answers retained through prior immutable events. State invalidated (exhausted if round budget spent). Same digest refuses. New preparation follows changed source/meaning/skills;no old seal carried forward.

Question exact: {id:string,kind:"missing_fact"|"decision"|"conflict",owner:string,missing:string,alternatives:[string],depends_on:[id],evidence:[string]}. id literal1..80;owner/missing nonempty<=2000chars;alternatives/evidence entries<=2000chars,0..8entries. Decision needs>=2alternatives with consequences;conflict>=2evidence handles;facts need no invented choice. Maximum16questions cumulative per input,refuse overflow. Dependencies refer to declared questions(same batch allowed),unique,no self-edge/cycles. Validate complete batch before mutation. Inaccessible source is a valid missing_fact with Root/source owner.

## Record and check

Record exact fields: schema_version,lineage_id,input_digest,max_rounds,revision,rounds_used,state,questions,events,record_digest. revision0,rounds0,state awaiting_understanding initially. State vocabulary awaiting_understanding,needs_context,conflict,ready,invalidated,exhausted. questions retain definition and accepted answer(or null);events retain all exact accepted events including rebind history. record_digest=brief::digest(record without record_digest).
Read/apply/check validate shape,digest,IDs,budgets,state consistency;unknown/tampered records refuse. For replay validation recover INITIAL input_digest from record? Add ONE explicit immutable field initial_input_digest to record;initial equals create input. Replay bounded events from this immutable create identity,compare reconstructed record including derived state. Recomputed hash on forged ready is insufficient.

check binding exact {schema_version:1,lineage_id:string,input_digest:64lowerhex,revision:u64,record_digest:64lowerhex}. Return {allowed:bool,reason:string,state:string}. allowed iff identity,input,revision,digest all match current AND ready. Mismatch allowed=false;invalid shape typed error. No mutation or semantic approval claim.

## Root acceptance frozen before implementation

R1 zero-question aligned→ready;current binding allows after serialization/persistent reopen.
R2 missing question survives reopen;wrong owner/empty answer/unknown dependency/cycle refuse without mutation. Answer requires fresh aligned observation.
R3 second unresolved→exhausted;third observe/answer refuse;new packet ID/rebind preserves rounds. Exact replay idempotent;changed duplicate refuses.
R4 rebind invalidates ready/current binding;history retains prior questions/evidence;old digest cannot allow.
R5 aligned with pending question refuses;malformed/unknown/tampered records including forged ready with recomputed hash refuse.
R6 existing learning/understanding unchanged. CLI persists through existing store. Root fake execution consumer increments effect counter only after check.allowed;clearly fake,not provider.

## Execution

Response-only patch draft: complete new decisions.rs Rust code plus short integration snippets;no writes/shell/tests/descendants. Root applies code and mechanical CLI/export links,tests outside Worker workspace,then full gate. Source budget18unique files/180KiB cumulative;output<=1000code lines;600s/phase,one rebrief/one correction. Bound Ponytail then Worker before understanding;implementation role. Missing fact→named Context Request. Root owns acceptance/feedback/settlement. Root input_digest binds frozen material source/meaning/skills;actual packet derivation and production dispatch join belong to D,not this skeleton.

