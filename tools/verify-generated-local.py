#!/usr/bin/env python3
"""Check deterministic generated artifacts without overwriting the user's tree."""
import argparse
import base64
import gzip
import hashlib
import json
import os
import re
import shutil
import subprocess
import sys
import tempfile
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
def sha(data):
    return hashlib.sha256(data).hexdigest()

def run(argv, cwd, env=None):
    print("+", " ".join(map(str,argv)), flush=True)
    subprocess.run(argv,cwd=cwd,env=env,check=True)

def verify_labs():
    with tempfile.TemporaryDirectory(prefix="clinic-local-labs-") as folder:
        root=Path(folder)
        shutil.copytree(ROOT/'database',root/'database')
        (root/'tools').mkdir()
        script=shutil.copy2(ROOT/'tools/build_simulated_labs.py',root/'tools')
        # The generator shares the D1 manifest loader. Copy that exact dependency.
        shutil.copy2(ROOT/'tools/validate_specialties.py',root/'tools')
        run([sys.executable,script],root)
        expected=(ROOT/'database/generated/simulated-labs.json').read_bytes()
        actual=(root/'database/generated/simulated-labs.json').read_bytes()
        if actual!=expected:
            raise SystemExit(f"Generated laboratory data differs: tracked {sha(expected)}, regenerated {sha(actual)}")
        print(f"Laboratory generation matches (SHA-256 {sha(actual)}).")

def verify_specialties():
    # Compile the actual current generator and obtain its executable from Cargo's
    # compiler-artifact message, not a glob that may select a stale build script.
    argv=['cargo','build','--lib','--locked','--offline','--manifest-path',
          'engine/Cargo.toml','--message-format=json']
    print("+"," ".join(argv),flush=True)
    env={**os.environ,'CARGO_NET_OFFLINE':'true'}
    result=subprocess.run(argv,cwd=ROOT,env=env,text=True,stdout=subprocess.PIPE)
    found=[]
    for line in result.stdout.splitlines():
        item=json.loads(line)
        if item.get('reason')=='compiler-message':
            print(item['message'].get('rendered') or item['message']['message'])
        elif item.get('reason')=='compiler-artifact':
            target=item.get('target',{})
            if ('custom-build' in target.get('kind',[]) and
                Path(target.get('src_path','')).resolve()==(ROOT/'engine/build.rs').resolve()):
                # Cargo reports custom-build binaries in filenames (and may
                # leave the executable field null even for a runnable script).
                candidates = [item['executable']] if item.get('executable') else item.get('filenames',[])
                found.extend(name for name in candidates if Path(name).is_file() and os.access(name,os.X_OK))
    result.check_returncode()
    if len(found)!=1 or not Path(found[0]).is_file():
        raise SystemExit("Cargo did not provide exactly one current specialty build script executable")
    run([sys.executable,'tests/data/specialties-manifest.py'],ROOT,{**env,'SPECIALTY_BUILD_SCRIPT':found[0]})

def payload(js):
    match=re.search(rb'const data\s*=\s*"([A-Za-z0-9+/=]+)"',js)
    if not match:raise SystemExit("web/generated/engine.js does not contain the expected compressed WASM payload")
    return gzip.decompress(base64.b64decode(match[1],validate=True))

def compare_reproducible_bundles(tracked, compiled, expect_committed_identical=False):
    # Called only *after* provenance and raw validation. Byte equality is a
    # separate question: two builds in the same controlled environment must
    # match, but a current package from a different environment can differ.
    if len(compiled)!=2 or compiled[0]!=compiled[1]:
        raise SystemExit('Local independent builds differ')
    if tracked!=compiled[0]:
        print(f'Local-versus-committed byte difference (diagnostic): committed JS {sha(tracked[0])}, raw WASM {sha(tracked[1])}; '
              f'fresh JS {sha(compiled[0][0])}, raw WASM {sha(compiled[0][1])}')
        if expect_committed_identical:
            raise SystemExit('Verified committed bundle differs from reproducible fresh build under explicit exact comparison')
    else:
        print('Committed and both fresh packages are byte-identical.')
    print('Two independent fresh release builds agree byte-for-byte.')


def verify_bundle(bundle, raw_wasm=None):
    command=[sys.executable,str(ROOT/'tools/verify-engine-bundle.py'),'--bundle',str(bundle)]
    if raw_wasm is not None:
        command.extend(['--raw-wasm',str(raw_wasm)])
    run(command,ROOT)


def verify_engine(expect_committed_identical=False):
    # Before rebuilding anything, validate the actual shipped bundle against
    # current sources, independently of its producer's compiler identity.
    shipped=ROOT/'web/generated/engine.js'
    verify_bundle(shipped)
    tracked=shipped.read_bytes()
    tracked_pair=(tracked,payload(tracked))
    # Two fully independent target directories, never overwrite the shipped web/generated/engine.js.
    # Independent targets can be large; keep them on the repository's disk
    # rather than exhausting a machine's /tmp tmpfs. This ignored directory
    # is only the parent; all new build artifacts are private temporary dirs.
    ignored=ROOT/'engine/target'
    ignored.mkdir(exist_ok=True)
    with tempfile.TemporaryDirectory(prefix="clinic-local-build-",dir=ignored) as folder:
        root=Path(folder)
        shutil.copytree(ROOT/'engine',root/'engine',ignore=shutil.ignore_patterns('target','__pycache__'))
        shutil.copytree(ROOT/'database',root/'database')
        # Provenance covers the actual generated laboratory input chain.
        # Keep the isolated snapshot complete without copying private Cargo
        # credentials or unrelated developer/test tools.
        (root/'tools').mkdir()
        for name in ('build_simulated_labs.py','validate_specialties.py'):
            shutil.copy2(ROOT/'tools'/name,root/'tools'/name)
        for name in ('config','config.toml'):
            source=ROOT/'.cargo'/name
            if source.is_file():
                (root/'.cargo').mkdir(exist_ok=True)
                shutil.copy2(source,root/'.cargo'/name)
        env={**os.environ,'CARGO_NET_OFFLINE':'true'}
        compiled=[]
        for index in (1,2):
            target=root/f'target-{index}'
            output=root/f'bundle-{index}'/'engine.js'
            build_env={**env,'CARGO_TARGET_DIR':str(target)}
            run([sys.executable,str(root/'engine/build.py'),'--output',str(output)],root,build_env)
            raw=target/'wasm32-unknown-unknown/release/clinic_web.wasm'
            # Verify the actual compiled raw bytes, independently checking
            # current source provenance rather than trusting generated metadata.
            verify_bundle(output,raw)
            js=output.read_bytes()
            wasm=raw.read_bytes()
            if payload(js)!=wasm:raise SystemExit('Embedded Wasm differs from its raw build')
            compiled.append((js,wasm))
            print(f'build {index}: JS {sha(js)}, raw WASM {sha(wasm)}')
        compare_reproducible_bundles(tracked_pair,compiled,expect_committed_identical)
        run(['cargo','build','--lib','--locked','--offline','--target','wasm32-unknown-unknown','--manifest-path',
             str(root/'engine/Cargo.toml'),'--target-dir',str(root/'target-debug')],root,env)
        print('Debug build succeeded.')

if __name__=='__main__':
    parser=argparse.ArgumentParser(description=__doc__)
    parser.add_argument('artifact',choices=['labs','wasm','specialties'])
    parser.add_argument('--expect-committed-identical',action='store_true',
                        help='extra exact byte gate, only for a controlled same-toolchain wasm build')
    args=parser.parse_args()
    if args.expect_committed_identical and args.artifact!='wasm':
        parser.error('--expect-committed-identical applies only to wasm')
    if args.artifact=='wasm':
        verify_engine(args.expect_committed_identical)
    else:
        {'labs':verify_labs,'specialties':verify_specialties}[args.artifact]()
