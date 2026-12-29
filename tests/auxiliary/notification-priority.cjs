// Actual publisher + card stack + message box in a lightweight DOM harness.
// The production notification payload is kept immutable; the log still holds
// its original chronologically ordered engine entries and read IDs.
'use strict';
const test=require('node:test'),assert=require('node:assert/strict');
const fs=require('node:fs'),path=require('node:path'),vm=require('node:vm');
function fixture(entries) {
    const sounds=[],timers=new Map();let next=0,modalHtml='';
    const stack={innerHTML:'',querySelector:()=>null,querySelectorAll:()=>[],closest:()=>null};
    const badge={textContent:'',classList:{toggle(){}}};
    const ui=vm.createContext({
        document:{getElementById:id=>id==='notifStack'?stack:id==='hudMsgboxBadge'?badge:null,querySelectorAll:()=>[]},
        gameState:{patients:[{uid:'0',name:'甲',status:'deceased'},{uid:'1',name:'乙',status:'active'}],
            settings:{notifAutoDismissSec:8,keepUnreadInStack:true},screen:'game',
            notifications:[],extractedNotifId:null,lastSeenNoticeId:0,readNoticeIds:new Set()},
        snapshot:{notice_log:entries}, audioEngine:{notification:t=>sounds.push(t)},
        formatTime:n=>String(n),escapeHtml:s=>String(s),getSlotLabel:s=>s,
        getSelectablePatient:id=>id==='1'?{uid:id}:null,selectPatient(){},closeModal(){},
        setTimeout:(cb,ms)=>{timers.set(++next,{cb,ms});return next;},clearTimeout:id=>timers.delete(id),
        showModalHTML:html=>{modalHtml=html;}, receiptSummary:()=>'',signedPoints:n=>String(n)
    });
    const root=path.resolve(__dirname,'../..');
    for(const name of ['web/features/notifications.js','web/state/action-controller.js'])
        vm.runInContext(fs.readFileSync(path.join(root,name),'utf8'),ui,{filename:name});
    const ids=()=>Array.from(ui.gameState.notifications,n=>n.noticeId);
    return {ui,sounds,timers,stack,badge,ids,get modalHtml(){return modalHtml;}};
}
const entry=(id,kind,text,patient=1,at=480)=>({id,kind,text,patient,at,slot:patient===0?'':'op-01'});
test('a death and new critical warning survive a long batch of ordinary arrivals, use urgent audio and keep engine log order',()=>{
    const entries=[entry(1,'change','不幸去世',0),
        entry(2,'change','已转为危重，需立即处理'),
        ...Array.from({length:7},(_,i)=>entry(3+i,'admit','新患者'+i))];
    const f=fixture(entries),before=JSON.stringify(entries);
    f.ui.publishNotices(entries);
    assert.deepEqual(f.ids().sort((a,b)=>a-b),[1,2,6,7,8,9]);
    assert.match(f.stack.innerHTML,/患者死亡.*不幸去世/s);
    assert.match(f.stack.innerHTML,/notif-urgent/);
    assert.deepEqual(f.sounds,['return_urgent']);
    assert.equal(f.ui.getUnreadNoticeCount(),9);
    assert.equal(f.badge.textContent,'9');
    assert.equal(f.timers.size,6);
    const death=f.ui.gameState.notifications.find(n=>n.noticeId===1);
    f.ui.handleNotifClick(death.id);
    assert.equal(f.ui.getUnreadNoticeCount(),8,'death unavailable chart is explicitly read, even if keepUnread is enabled');
    assert.match(f.stack.innerHTML,/危重提醒.*已转为危重/s);
    // Active urgent notice retains the existing keep-unread policy if jumping.
    const critical=f.ui.gameState.notifications.find(n=>n.noticeId===2);
    f.ui.handleNotifClick(critical.id);
    assert.equal(f.ui.getUnreadNoticeCount(),8);
    f.ui.openMessageBoxModal();
    assert.equal(f.ui.getUnreadNoticeCount(),0);
    assert.match(f.modalHtml,/患者死亡.*不幸去世/s);
    assert.match(f.modalHtml,/危重提醒.*已转为危重/s);
    assert(f.modalHtml.indexOf('新患者6')<f.modalHtml.indexOf('不幸去世'),'message box remains newest first');
    assert.equal(JSON.stringify(entries),before);
});
test('same priority remains newest first, ordinary-only bursts still keep latest six, critical warning text is strict',()=>{
    const ordinary=Array.from({length:8},(_,i)=>entry(i+1,'admit',i===0?'危重 · 剩余约 20 分钟':'普通'+i));
    const f=fixture(ordinary);f.ui.publishNotices(ordinary);
    assert.deepEqual(f.ids(),[8,7,6,5,4,3]);
    assert.match(f.stack.innerHTML,/普通7/);
    const more=[entry(9,'change','危重 · 剩余约 20 分钟'),entry(10,'change','危重 · 剩余约 19 分钟'),
        entry(11,'admit','普通到诊')];
    f.ui.snapshot.notice_log.push(...more);f.ui.publishNotices(more);
    assert.match(f.stack.innerHTML,/发出时.*剩余约 19 分钟/);
    const newest=f.ui.gameState.notifications.find(n=>n.noticeId===10);
    f.ui.dismissNotification(newest.id,false);
    assert.match(f.stack.innerHTML,/发出时.*剩余约 20 分钟/);
    assert.equal(f.ui.getUnreadNoticeCount(),11,'auto/silent dismissal does not mark history read');
    assert(f.timers.size<=6);
});

test('only saved countdown events are identified as past readings on both surfaces',()=>{
    const entries=[entry(1,'admit','危重 · 剩余约 10 分钟'),entry(2,'change','危重 · 剩余约 20 分钟')];
    const f=fixture(entries), before=JSON.stringify(entries);
    f.ui.publishNotices(entries);
    assert.match(f.stack.innerHTML,/发出时[^<]*剩余约 20 分钟/);
    f.ui.openMessageBoxModal();
    assert.match(f.modalHtml,/发出时[^<]*剩余约 20 分钟/);
    assert.doesNotMatch(f.modalHtml,/发出时[^<]*剩余约 10 分钟/);
    assert.equal(JSON.stringify(entries),before);
});
