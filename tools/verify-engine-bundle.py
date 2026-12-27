#!/usr/bin/env python3
"""Verify source freshness, exact wrapper, actual raw payload and live WASM ABI."""
import argparse
from pathlib import Path
import subprocess
import sys

sys.dont_write_bytecode=True
ROOT=Path(__file__).resolve().parents[1]
sys.path.insert(0,str(ROOT))
from engine.bundle import BUNDLE_PATH,verify_bundle

def main():
    parser=argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--bundle",type=Path,default=ROOT/BUNDLE_PATH)
    parser.add_argument("--raw-wasm",type=Path,help="also compare to the exact fresh compiler output")
    args=parser.parse_args()
    try:
        confirmed=args.raw_wasm.read_bytes() if args.raw_wasm is not None else None
        metadata,_=verify_bundle(ROOT,args.bundle.read_bytes(),confirmed)
        subprocess.run(["node",str(ROOT/"tools/verify-engine-abi.cjs"),str(args.bundle.resolve()),
                        metadata["sourceSha256"]],cwd=ROOT,check=True)
    except subprocess.CalledProcessError:
        sys.exit("engine bundle ABI verification failed")
    except (ValueError,OSError,KeyError) as error:
        sys.exit(f"engine bundle verification failed: {error}")
    print(f"Verified source {metadata['sourceSha256']}, raw WASM {metadata['rawWasmSha256']}, "
          f"Rust {metadata['compiler']['release']}")

if __name__=="__main__":
    main()
