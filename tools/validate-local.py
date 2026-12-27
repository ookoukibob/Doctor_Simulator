#!/usr/bin/env python3
"""Run explicit Clinic in Session test groups on the local machine only.

No dependencies are installed, no remote CI is invoked; missing prerequisites
and unclassified new tests fail clearly. Logs are opt-in to a supplied folder.
"""
import argparse
import json
import os
import shlex
import subprocess
import sys
import time
from pathlib import Path, PurePosixPath

ROOT=Path(__file__).resolve().parents[1]
GROUPS=('syntax','data','rust','build','wasm','auxiliary','browser','legacy','observations','release-data')
ACTIVE=GROUPS[:7]
ALL=GROUPS[:8]
# The exact application package under test is supplied by the checkout.
# No rebuilding, native/legacy dependencies, or data generation in this group.
PACKAGE=('syntax','wasm','auxiliary','browser','observations')
# Only independent legacy tests and shared support are excluded at the top
# level. New executable tests in any other directory must be classified.
TEST_CACHE_DIRS={'node_modules','test-results','playwright-report','blob-report','__pycache__','.pytest_cache'}
TEST_TOP_LEVEL_EXCLUSIONS={'legacy','support'}

def discovered_tests():
    tests_root=ROOT/'tests'
    actual=set()
    for directory,subdirs,files in os.walk(tests_root):
        current=Path(directory)
        excluded=TEST_CACHE_DIRS | (TEST_TOP_LEVEL_EXCLUSIONS if current==tests_root else set())
        subdirs[:]=[name for name in subdirs if name not in excluded]
        actual.update((current/file).relative_to(tests_root).as_posix()
                      for file in files if Path(file).suffix in ('.py','.cjs'))
    return actual

def registered_tests():
    manifest=json.loads((ROOT/'tests/local-suites.json').read_text())
    allowed={'data','wasm','auxiliary','browser','observations'}
    if set(manifest)!=allowed:raise ValueError('Unexpected local suite manifest categories')
    seen=set()
    for group,tests in manifest.items():
        for row in tests:
            if not isinstance(row,list) or not row or not all(isinstance(x,str) for x in row):
                raise ValueError(f'Invalid test entry in {group}: {row}')
            name=row[0]
            path=PurePosixPath(name)
            parts=name.split('/')
            if (len(parts)<2 or parts[0]!=group or any(part in ('','.','..') for part in parts)
                    or '\\' in name or set(parts)&TEST_CACHE_DIRS
                    or path.suffix not in ('.py','.cjs')):
                raise ValueError(f'Invalid test path in {group}: {name}')
            if name in seen:raise ValueError(f'Duplicate test classification: {name}')
            seen.add(name)
    actual=discovered_tests()
    if actual!=seen:
        raise ValueError(f'Local test manifest out of sync. Unclassified: {sorted(actual-seen)}; missing: {sorted(seen-actual)}')
    return manifest

def js_sources():
    paths = [p for p in sorted((ROOT/'web').rglob('*.js'))
             if not set(p.relative_to(ROOT).parts) & {'node_modules','test-results','playwright-report'}]
    for path in sorted((ROOT/'tests').rglob('*.cjs')):
        if not set(path.relative_to(ROOT).parts)&{'node_modules','test-results','playwright-report'}:
            paths.append(path)
    return [str(p.relative_to(ROOT)) for p in paths]

def create_plan(groups,manifest):
    steps=[]
    def add(group,label,argv,cwd='.'):
        steps.append({'group':group,'label':label,'argv':argv,'cwd':cwd})
    for group in groups:
        if group=='syntax':
            # Node syntax checker accepts one path per invocation. Keep separate
            # invocations so the exact offending source is recorded.
            for name in js_sources():add(group,'syntax: '+name,['node','--check',name])
        elif group=='data':
            add(group,'active specialty data',[sys.executable,'tools/validate_specialties.py'])
            add(group,'generated lab reproducibility',[sys.executable,'tools/verify-generated-local.py','labs'])
            add(group,'published static asset closure',[sys.executable,'tools/published_assets.py'])
        elif group=='release-data':
            add(group,'frozen published data baseline',[sys.executable,'tools/validate_specialties.py','--release-baseline'])
        elif group=='rust':
            add(group,'native engine regressions',['cargo','test','--offline','--locked','--manifest-path','engine/Cargo.toml','--lib'])
        elif group=='build':
            add(group,'fresh local reproducibility and debug build',[sys.executable,'tools/verify-generated-local.py','wasm'])
        elif group=='legacy':
            for label,command in [('legacy unit',['npm','test']),('legacy syntax',['npm','run','check']),('legacy E2E',['npm','run','test:e2e'])]:
                add(group,label,command,'tests/legacy')
        for file,*args in manifest.get(group,[]):
            command=sys.executable if file.endswith('.py') else 'node'
            if file=='data/specialties-manifest.py':
                # The generator contract must actually use Cargo's current
                # executable; do not silently skip its bad-input cases.
                if args:raise ValueError('data/specialties-manifest.py takes no manifest arguments')
                add(group,file,[sys.executable,'tools/verify-generated-local.py','specialties'])
            else:
                add(group,file,[command,'tests/'+file,*args])
    return steps

def execute(steps,log_dir,keep_going):
    env={**os.environ,'CARGO_NET_OFFLINE':'true'}
    # An already-installed wabt bin directory can be supplied by the caller.
    if env.get('WABT_BIN'): env['PATH']=env['WABT_BIN']+os.pathsep+env.get('PATH','')
    if log_dir: log_dir.mkdir(parents=True,exist_ok=True)
    results=[]
    for index,step in enumerate(steps,1):
        print(f"\n[{index}/{len(steps)}] {step['group']}: {step['label']}\n+ {shlex.join(step['argv'])}",flush=True)
        start=time.monotonic()
        log_file=None
        try:
            if log_dir:
                log_file=log_dir/f"{index:03d}-{step['group']}.log"
                with log_file.open('w',encoding='utf-8') as output:
                    with subprocess.Popen(step['argv'],cwd=ROOT/step['cwd'],env=env,
                          stdout=subprocess.PIPE,stderr=subprocess.STDOUT,text=True,errors='replace') as p:
                        for line in p.stdout:
                            output.write(line); print(line,end='',flush=True)
                        code=p.wait()
            else:
                code=subprocess.run(step['argv'],cwd=ROOT/step['cwd'],env=env).returncode
        except OSError as error:
            print(f"Missing or unavailable test prerequisite: {error}",file=sys.stderr)
            code=127
        results.append({**step,'exit_code':code,'seconds':round(time.monotonic()-start,3),'log':str(log_file) if log_file else None})
        if code and not keep_going:break
    failed=[r for r in results if r['exit_code']]
    summary={'scope':'local-only','planned':len(steps),'executed':len(results),'passed':len(results)-len(failed),'failed':len(failed),'unrun':len(steps)-len(results),'steps':results}
    if log_dir:(log_dir/'summary.json').write_text(json.dumps(summary,indent=2)+'\n')
    print(f"Local commands: {summary['passed']} passed, {summary['failed']} failed, {summary['unrun']} unrun (not a count of individual assertions).")
    return int(bool(failed or summary['unrun']))

def main():
    parser=argparse.ArgumentParser(description=__doc__)
    parser.add_argument('group',nargs='?',default='all',choices=(*GROUPS,'active','all','package'))
    parser.add_argument('--dry-run',action='store_true')
    parser.add_argument('--list',action='store_true',help='show the exact group plan without running it')
    parser.add_argument('--json',action='store_true',help='output JSON plan with --dry-run/--list')
    parser.add_argument('--keep-going',action='store_true')
    parser.add_argument('--log-dir',type=Path)
    args=parser.parse_args()
    manifest=registered_tests()
    groups=ALL if args.group=='all' else ACTIVE if args.group=='active' else PACKAGE if args.group=='package' else (args.group,)
    steps=create_plan(groups,manifest)
    if args.dry_run or args.list:
        plan={'scope':'local-only','required_test_files':sorted(row[0] for k,v in manifest.items() if k!='observations' for row in v),
              'observation_files':sorted(row[0] for row in manifest['observations']),'steps':steps}
        if args.json:print(json.dumps(plan,indent=2))
        else:
            for step in steps:print(step['group']+': '+shlex.join(step['argv']))
        return 0
    if args.json:parser.error('--json requires --dry-run or --list')
    return execute(steps,args.log_dir.resolve() if args.log_dir else None,args.keep_going)

if __name__=='__main__':
    try:sys.exit(main())
    except ValueError as error:sys.exit(str(error))
