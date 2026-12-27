"""Rebuild the self-contained engine script for file:// and static hosting."""
import argparse
import os
from pathlib import Path
import stat
import subprocess
import sys
import tempfile

sys.dont_write_bytecode = True
from bundle import (BUNDLE_PATH, SOURCE_ENV, TARGET, input_digest, pack_bundle,
                    validate_output_path,validate_release_environment,verify_local_depinfo)

ROOT=Path(__file__).resolve().parent.parent

def compiler_metadata(env: dict) -> dict:
    details=subprocess.check_output(["rustc","-Vv"],cwd=ROOT/"engine",env=env,text=True)
    fields=dict(line.split(": ",1) for line in details.splitlines() if ": " in line)
    return {"release":fields["release"],"commit":fields["commit-hash"],
            "host":fields["host"],"llvm":fields["LLVM version"],
            "cargo":subprocess.check_output(["cargo","-V"],cwd=ROOT/"engine",env=env,text=True).strip()}

def write_atomic(path: Path, contents: bytes) -> None:
    path=path.absolute()
    if path.is_symlink() or (path.exists() and not path.is_file()):
        raise ValueError(f"output is not a regular file: {path}")
    path.parent.mkdir(parents=True,exist_ok=True)
    mode=stat.S_IMODE(path.stat().st_mode) if path.exists() else 0o644
    temporary=None
    try:
        with tempfile.NamedTemporaryFile(mode="wb",dir=path.parent,prefix=".engine-bundle-",
                                         delete=False) as output:
            temporary=Path(output.name)
            os.fchmod(output.fileno(),mode)
            output.write(contents)
            output.flush()
            os.fsync(output.fileno())
        os.replace(temporary,path)
    finally:
        if temporary is not None and temporary.exists():
            temporary.unlink()

def build(output: Path) -> None:
    env=dict(os.environ)
    validate_release_environment(ROOT,env)
    validate_output_path(ROOT,output)
    source=input_digest(ROOT)
    env[SOURCE_ENV]=source
    env["CARGO_INCREMENTAL"]="0"
    compiler=compiler_metadata(env)
    out=Path(env.get("CARGO_TARGET_DIR",ROOT/"engine/target")).resolve()
    # Compress relocation encodings only for the stripped release bundle;
    # debug Wasm must retain its original code offsets for DWARF.
    subprocess.run(["cargo","rustc","--lib","--locked","--release","--target",TARGET,
                    "--target-dir",str(out),"--","-C","link-arg=--compress-relocations"],
                   cwd=ROOT/"engine",env=env,check=True)
    release=out/TARGET/"release"
    verify_local_depinfo(ROOT,out,release/"clinic_web.d",env)
    raw=(release/"clinic_web.wasm").read_bytes()
    if input_digest(ROOT)!=source:
        raise ValueError("build inputs changed during compilation; refusing to publish a stale bundle")
    # pack_bundle independently checks the compiled section before stamping
    # the wrapper. It cannot bless an older module by just rewriting metadata.
    script=pack_bundle(raw,source,compiler)
    write_atomic(output,script)
    print(f"Generated {output} (source SHA-256 {source}; Rust {compiler['release']})")

if __name__=="__main__":
    parser=argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--output",type=Path,default=ROOT/BUNDLE_PATH,
                        help="write the verified single-file bundle here instead of its normal path")
    try:
        build(parser.parse_args().output)
    except (ValueError,OSError,KeyError,subprocess.CalledProcessError) as error:
        sys.exit(f"engine build failed: {error}")
