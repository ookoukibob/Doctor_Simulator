// Read-only in-memory collection benchmark. Does not assert a latency win;
// use the same Chromium/device/sample counts for before-and-after comparisons.
'use strict';
const {parseArgs} = require('node:util');
const {writeFileSync} = require('node:fs');
const {launchClinicBrowser,openClinicPage} = require('../support/browser.cjs');
const {values:flags}=parseArgs({options:{json:{type:'string'}}});
(async()=>{
    const browser=await launchClinicBrowser();
    try {
        const {page,close}=await openClinicPage({
            browser,contextOptions:{viewport:{width:1366,height:850},offline:true,reducedMotion:'reduce'}
        });
        try {
            const measurements=await page.evaluate(()=>{
                const base=snapshot,all=base.cases.map((_,i)=>i);
                function measure(fn,n,k=1) {
                    const times=[];
                    for(let i=-3;i<n;i++) {
                        const start=performance.now();
                        for(let j=0;j<k;j++)fn();
                        if(i>=0)times.push((performance.now()-start)/k);
                    }
                    times.sort((a,b)=>a-b);
                    return {median:times[Math.floor(n/2)],p95:times[Math.ceil(n*.95)-1]};
                }
                return [0,220,1832,2032].map(n=>{
                    const state={...base,collection:all.slice(0,n)};
                    const sync=measure(()=>syncView(state),30,5);
                    const render=measure(()=>renderEncyclopediaScreen(),20);
                    return {n,sync,render,buttons:document.querySelectorAll('[data-encyclopedia-id]').length};
                });
            });
            const json=JSON.stringify({
                chromium:browser.version(),viewport:[1366,850],warmups:3,syncSamples:30,syncRunsPerSample:5,renderSamples:20,
                scope:'synchronous JS/DOM construction only; not compositor or network latency',measurements
            },null,2)+'\n';
            if(flags.json)writeFileSync(flags.json,json);
            else process.stdout.write(json);
        } finally {await close();}
    } finally {await browser.close();}
})().catch(e=>{console.error(e);process.exitCode=1;});
