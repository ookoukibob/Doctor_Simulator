const {dismissStartupAnnouncement} = require('../support/browser.cjs');
// File:// regression and comparable synchronous browser timing, no player saves.
'use strict';
const {chromium} = require('playwright');
const assert = require('node:assert/strict');
const path = require('node:path');
const {pathToFileURL} = require('node:url');
const baselineOnly = process.argv.includes('--baseline');
const mobile = process.argv.includes('--mobile');

(async () => {
    const browser = await chromium.launch(process.env.CHROMIUM ? {executablePath:process.env.CHROMIUM} : {});
    try {
        const viewport = mobile ? {width:390,height:844} : {width:1366,height:850};
        const page = await browser.newPage({viewport, isMobile:mobile, hasTouch:mobile, reducedMotion:'reduce', offline:true});
        const errors = [];
        page.on('pageerror', e => errors.push(e.message));
        await page.goto(pathToFileURL(path.join(__dirname,'../../index.html')).href);await dismissStartupAnnouncement(page);
        await page.waitForSelector('#btnEncyclopedia');
        await page.click('#btnEncyclopedia');
        await page.waitForSelector('#btnDrugReference');

        const result = await page.evaluate(() => {
            const check = (condition, info) => { if (!condition) throw Error(info); };
            const eq = (actual, expected, info) => check(JSON.stringify(actual) === JSON.stringify(expected), info);
            const measure = (fn,n=20,k=1) => {
                const values = [];
                for(let i=-3;i<n;i++){
                    const start = performance.now();
                    for(let j=0;j<k;j++) fn();
                    if(i>=0) values.push((performance.now()-start)/k);
                }
                values.sort((a,b)=>a-b);
                return {median:values[Math.floor(n/2)], p95:values[Math.ceil(n*.95)-1], samples:n, iterations:k};
            };
            const s = snapshot;
            const ids = s.cases.map((c,i)=>i);
            const container = document.querySelector('#screenContainer');
            const buttons = () => [...container.querySelectorAll('[data-encyclopedia-id]')];
            const groups = () => [...container.querySelectorAll('.encyclopedia-group')].map(group=>({
                title:group.querySelector('h3').textContent,
                rows:[...group.querySelectorAll('[data-encyclopedia-id]')].map(b=>({
                    id:b.dataset.encyclopediaId, title:b.firstChild.textContent.trim(),
                    counts:b.querySelector('span').textContent
                }))
            }));
            function expectedCollection(view) {
                return Object.fromEntries(view.collection.map(i => {
                    const c = view.cases[i];
                    return [c.id,{seenVariantIds:view.variants[i] || [c.id],records:[{
                        correctDiagnosis:getCorrectDiagnosisText(c),correctTreatment:getCorrectTreatmentText(c)
                    }]}];
                }));
            }
            function verify(view) {
                const expected = expectedCollection(view);
                eq(gameState.encyclopedia, expected, 'collection and correct records differ from direct projection');
                const byId = new Map(view.cases.map(c=>[c.id,c]));
                const rows = Object.entries(expected);
                const wanted = view.departments.flatMap(dept => {
                    const items = rows.filter(([id])=>byId.get(id).department===dept.id);
                    return items.length ? [{title:dept.name, rows:items.map(([id,entry])=>({
                        id,title:byId.get(id).title,
                        counts:'已见 '+entry.seenVariantIds.length+' 个版本 · '+entry.records.length+' 条诊疗记录'
                    }))}] : [];
                });
                eq(groups(),wanted,'department order, row order, names or counts changed');
            }
            const projected = (n, variants={}) => ({...s,collection:ids.slice(0,n),variants});
            const fresh = v => ({...v,collection:[...v.collection],
                variants:Object.fromEntries(Object.entries(v.variants).map(([k,a])=>[k,[...a]]))});

            const timings = [];
            for(const n of [0,220,1832,2032]) {
                const v = projected(n);
                syncView(v);
                renderEncyclopediaScreen();
                verify(v);
                if(!n) check(container.textContent.includes('还没有收录病例')&&!buttons().length,'uncollected case leaked');
                const sync = measure(()=>syncView(fresh(v)),30,5);
                const repeat = measure(()=>renderEncyclopediaScreen(),20);
                const cold = measure(()=>{container.replaceChildren();renderEncyclopediaScreen();},20);
                verify(v);
                timings.push({n,sync,repeat,cold,buttons:buttons().length});
            }

            const i = ids[0], id = s.cases[i].id;
            const whole = projected(2032,{[i]:[id,id+'__v2']});
            syncView(whole); renderEncyclopediaScreen(); verify(whole);
            const first = buttons().find(b=>b.dataset.encyclopediaId===id);
            const projection = gameState.encyclopedia;
            first.focus();
            syncView(fresh(whole));
            renderEncyclopediaScreen();
            const keptProjection=gameState.encyclopedia===projection;
            const keptNode=buttons().find(b=>b.dataset.encyclopediaId===id)===first;
            const keptFocus=document.activeElement===first;
            verify(whole);
            // Actual click includes a child span: compatible with one delegated handler.
            buttons().find(b=>b.dataset.encyclopediaId===id).querySelector('span').click();
            const detail = document.querySelector('#encyclopediaDetailBody');
            check(detail.querySelectorAll('[data-variant-id]').length===2,'variant switch count');
            check(detail.querySelector('.encyclopedia-record').textContent.includes(projection[id].records[0].correctDiagnosis),'detail diagnosis differs');
            check(detail.querySelector('.encyclopedia-record').textContent.includes(projection[id].records[0].correctTreatment),'detail treatment differs');
            detail.querySelectorAll('[data-variant-id]')[1].click();
            check(detail.querySelectorAll('[data-variant-id]')[1].classList.contains('selected'),'variant switch changed');
            document.querySelector('#encyclopediaClose').click();

            // Changing only variants, only collection/order, or the static catalog must invalidate.
            const changedVariants = projected(2032,{[i]:[id,id+'__v2',id+'__v3']});
            syncView(changedVariants); renderEncyclopediaScreen(); verify(changedVariants);
            const partial = {...changedVariants, collection:[ids[2],ids[0],ids[1]]};
            syncView(partial); renderEncyclopediaScreen(); verify(partial);
            check(buttons().length===3,'stale full collection survived reset');
            const replacement = {...partial,cases:s.cases.map((c,k)=>k===i?{...c,title:c.title+'（测试目录变更）'}:c)};
            syncView(replacement); renderEncyclopediaScreen(); verify(replacement);
            check(buttons().some(b=>b.textContent.includes('测试目录变更')),'stale title from previous catalog');
            const medicationCase = ids.find(k => s.cases[k].correctDrugIds?.some(id => s.drugs.some(d=>d.id===id)));
            const drugId = s.cases[medicationCase].correctDrugIds.find(id=>s.drugs.some(d=>d.id===id));
            const drugReplacement = {...whole,drugs:s.drugs.map(d=>d.id===drugId?{...d,displayName:'测试目录药名'}:d)};
            syncView(drugReplacement); renderEncyclopediaScreen(); verify(drugReplacement);
            // Restore the checked catalog and reset completely. No cached details may
            // make a formerly collected chart appear in the now-empty list.
            syncView(projected(0)); renderEncyclopediaScreen(); verify(projected(0));
            check(buttons().length===0&&Object.keys(gameState.encyclopedia).length===0,'old collection leaked after reset');
            syncView(whole); renderEncyclopediaScreen(); verify(whole);

            // Real reference drawer: search fields, empty result, pagination, global names and focus.
            document.querySelector('#btnDrugReference').click();
            const input = document.querySelector('#drugReferenceSearch');
            const count = document.querySelector('#drugReferenceCount');
            const results = document.querySelector('#drugReferenceResults');
            const prev = document.querySelector('#drugReferencePrev'), next = document.querySelector('#drugReferenceNext');
            const text = value=>Array.isArray(value)?value.map(text).filter(Boolean).join('；'):typeof value==='string'?value.trim():'';
            const norm = value=>text(value).normalize('NFKC').toLowerCase();
            const names = DRUGS.filter(d=>d&&(text(d.displayName)||text(d.name)));
            function verifyDrugs(keyword,pageIndex) {
                const matches=names.filter(d=>[d.displayName,d.name,d.aliases,d.outpatient?.genericName,d.outpatient?.tradeName].some(v=>norm(v).includes(norm(keyword))));
                const pages=Math.max(1,Math.ceil(matches.length/12)), p=Math.min(pages-1,Math.max(0,pageIndex));
                const rows=matches.slice(p*12,p*12+12);
                eq([...results.querySelectorAll('summary')].map(d=>d.textContent),rows.map(d=>
                    (text(d.displayName)||text(d.name))+(d.catalogOnly===true?' · 资料条目 · 未纳入开方目录':'')),'reference search/page names or order');
                const label=matches.length?('找到 '+matches.length+' 种（共 '+names.length+' 种） · 显示第 '+(p*12+1)+'–'+(p*12+rows.length)+' 种 · 第 '+(p+1)+'/'+pages+' 页'):('找到 0 种（共 '+names.length+' 种）');
                eq(count.textContent,label,'reference count text');
                check(prev.disabled===(p===0)&&next.disabled===(p+1>=pages),'reference pagination end states');
            }
            const type = value => {input.value=value;input.dispatchEvent(new Event('input',{bubbles:true}));};
            verifyDrugs('',0); next.click(); verifyDrugs('',1); prev.click(); verifyDrugs('',0);
            type('氟哌啶醇'); verifyDrugs('氟哌啶醇',0);
            check(results.textContent.includes('氟哌啶醇注射液/片'),'reference global drug name changed');
            type('不可能匹配_999999'); verifyDrugs('不可能匹配_999999',0);
            check(results.textContent.includes('未找到匹配的药品'),'empty state');
            type(''); verifyDrugs('',0);
            const search=measure(()=>{type('氟哌啶醇');type('');},30,5);
            const paginate=measure(()=>{next.click();prev.click();},30,5);
            const row=results.querySelector('details');
            row.open=true; type(''); 
            const keptDrugRows=results.querySelector('details')===row && row.open;
            // Unit-shaped input still goes through the real production function.
            const referenceFixture=[{displayName:'ＡＢＣ',aliases:['ＸＹＺ']},{name:'Second',outpatient:{tradeName:'ＴＥＳＴ'}},{}];
            check(getDrugReferencePage(referenceFixture,'xyz',0).rows[0]===referenceFixture[0],'NFKC aliases');
            check(getDrugReferencePage(referenceFixture,'test',99).rows[0]===referenceFixture[1],'trade name and page clamping');
            document.querySelector('#drugReferenceClose').click();
            check(document.activeElement===document.querySelector('#btnDrugReference'),'drawer dismiss focus restore');
            return {timings, reference:{catalogTotal:names.length,search,paginate},reuse:{keptProjection,keptNode,keptFocus,keptDrugRows}};
        });
        console.log(JSON.stringify({browser:browser.version(),viewport,...result},null,2));
        assert.deepEqual(errors,[]);
        if (!baselineOnly) assert.deepEqual(result.reuse,{keptProjection:true,keptNode:true,keptFocus:true,keptDrugRows:true},
            'unchanged collection and reference results should retain projection, DOM and focus');
        console.log('Encyclopedia file:// UI, catalog projection, change invalidation and reference checks passed.');
    } finally {await browser.close();}
})().catch(err=>{console.error(err);process.exitCode=1;});
