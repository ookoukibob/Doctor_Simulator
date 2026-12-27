// Load only a published classic-script dependency group into an isolated VM.
// The index is the ordering authority; browser tests still open the real page.
const fs = require('node:fs');
const path = require('node:path');
const vm = require('node:vm');
const root = path.resolve(__dirname, '../..');
function classicGroup(group, projectRoot=root) {
    const files = [...fs.readFileSync(path.join(projectRoot,'index.html'),'utf8')
        .matchAll(/<script\s+src="([^"]+)"\s*><\/script>/g)].map(m=>m[1]);
    const entry = `web/${group}/bootstrap.js`;
    if (!['runtime','state'].includes(group)) throw Error('Unknown script group '+group);
    const scripts = files.filter(name=>name.startsWith(`web/${group}/`));
    if (scripts.at(-1)!==entry || scripts.some(name=>! /^web\/(?:runtime|state)\/[\w.-]+\.js$/.test(name)))
        throw Error('Invalid classic script dependency order: '+scripts.join(', '));
    return scripts;
}
function runClassicGroup(context, group, {projectRoot=root, afterEntry=''} = {}) {
    const scripts=classicGroup(group,projectRoot);
    for (const [index,file] of scripts.entries()) {
        const source=fs.readFileSync(path.join(projectRoot,file),'utf8');
        vm.runInContext(source+(index===scripts.length-1?afterEntry:''),context,{filename:file});
    }
}
module.exports={classicGroup,runClassicGroup};
