"""Validate the shipped Wasm without reference-types, with known-good/bad controls.

Requires WebAssembly Binary Toolkit's wasm-validate on PATH (CI pins its
version). This gate is intentionally not a claim of full MVP compatibility:
it checks clients which otherwise support the validator's default features.
"""
import argparse
import base64
import gzip
import re
import subprocess
import sys
import tempfile
from pathlib import Path


def packed_wasm(bundle: Path) -> bytes:
    source = bundle.read_text(encoding='ascii')
    data = re.search(r'const data = "([A-Za-z0-9+/=]+)";', source)
    if data is None:
        raise ValueError(f'Could not find embedded WebAssembly in {bundle}')
    return gzip.decompress(base64.b64decode(data.group(1), validate=True))


def control(table_index: bytes) -> bytes:
    # (module (type (func)) (table 1 funcref)
    #   (func i32.const 0 call_indirect (type 0)))
    prefix = bytes.fromhex('00 61 73 6d 01 00 00 00 01 04 01 60 00 00 '
                           '03 02 01 00 04 04 01 70 00 01')
    body = bytes.fromhex('00 41 00 11 00') + table_index + bytes([0x0b])
    return prefix + bytes([10, len(body) + 2, 1, len(body)]) + body


def validate(path: Path, enabled: bool = False) -> subprocess.CompletedProcess:
    args = ['wasm-validate']
    if not enabled:
        args.append('--disable-reference-types')
    return subprocess.run([*args, str(path)], capture_output=True, text=True)


def objdump(path: Path, section: str) -> str:
    return subprocess.run(["wasm-objdump","-x","-j",section,str(path)],capture_output=True,
                          text=True,check=True).stdout

def verify_abi_signatures(path: Path) -> None:
    """Check function types using the actual pinned WABT module decoder."""
    types={int(i):(tuple(params.split(", ")) if params else (),ret)
           for i,params,ret in re.findall(r"^ - type\[(\d+)\] \(([^)]*)\) -> (\S+)$",
                                           objdump(path,"Type"),re.MULTILINE)}
    imported=objdump(path,"Import")
    exports=objdump(path,"Export")
    expected_imports={
        "browser.random_bytes":(("i32","i32"),"nil"),
        "browser.reply":(("i32","i32"),"nil"),
        "browser.persist":(("i32","i32"),"i32"),
    }
    imported_functions=re.findall(r"^ - func\[(\d+)\] sig=(\d+).* <- (\S+)$",
                                  imported,re.MULTILINE)
    count=re.search(r"^Import\[(\d+)\]:",imported,re.MULTILINE)
    if count is None or int(count[1])!=len(expected_imports) or len(imported_functions)!=len(expected_imports):
        raise ValueError("WASM ABI import count/type mismatch")
    actual_imports={name:types.get(int(signature)) for _,signature,name in imported_functions}
    if actual_imports!=expected_imports:
        raise ValueError(f"WASM ABI import signatures differ: {actual_imports}")
    functions={int(index):types.get(int(signature))
               for index,signature in re.findall(r"^ - func\[(\d+)\] sig=(\d+)(?: .*)?$",
                                                  objdump(path,"Function"),re.MULTILINE)}
    count=re.search(r"^Export\[(\d+)\]:",exports,re.MULTILINE)
    expected_exports={"__getrandom_custom":(("i32","i32"),"i32"),
                      "action":((),"nil"),"input":(("i32",),"i32"),
                      "restore":((),"i32")}
    actual_exports={name:functions.get(int(index)) for index,name in
                    re.findall(r'^ - func\[(\d+)\](?: [^\n]*)? -> "([^"]+)"$',exports,re.MULTILINE)}
    if (count is None or int(count[1])!=5 or actual_exports!=expected_exports
            or not re.search(r'^ - memory\[\d+\] -> "memory"$',exports,re.MULTILINE)):
        raise ValueError(f"WASM ABI export signatures differ: {actual_exports}")

def leb(n: int) -> bytes:
    encoded=bytearray()
    while n>=128:
        encoded.append((n&127)|128)
        n>>=7
    encoded.append(n)
    return bytes(encoded)

def name(value: str) -> bytes:
    data=value.encode("ascii")
    return leb(len(data))+data

def section(index: int, body: bytes) -> bytes:
    return bytes([index])+leb(len(body))+body

def abi_control(*, wrong_input: bool=False) -> bytes:
    # Both controls are valid Wasm modules with identical import/export names
    # and kinds. Only the second has an incorrect input(i64) -> i32 type.
    signatures=[b"\x60\x02\x7f\x7f\x00",b"\x60\x02\x7f\x7f\x01\x7f",
                b"\x60\x00\x00",b"\x60\x01\x7f\x01\x7f",
                b"\x60\x00\x01\x7f",b"\x60\x01\x7e\x01\x7f"]
    imports=b"".join(name("browser")+name(n)+bytes([0,t])
                     for n,t in (("random_bytes",0),("persist",1),("reply",0)))
    exports=name("memory")+b"\x02\x00"
    for i,n in enumerate(("__getrandom_custom","action","input","restore"),3):
        exports+=name(n)+bytes([0,i])
    bodies=[b"\x00\x41\x00\x0b",b"\x00\x0b",
            b"\x00\x41\x00\x0b",b"\x00\x41\x00\x0b"]
    return (b"\x00asm\x01\x00\x00\x00"+section(1,bytes([6])+b"".join(signatures))
            +section(2,b"\x03"+imports)+section(3,bytes([4,1,2,5 if wrong_input else 3,4]))
            +section(5,b"\x01\x00\x01")+section(7,b"\x05"+exports)
            +section(10,b"\x04"+b"".join(leb(len(body))+body for body in bodies)))

def main() -> None:
    parser=argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--bundle",type=Path,default=Path(__file__).resolve().parents[2]/"web/generated/engine.js")
    bundle=parser.parse_args().bundle
    with tempfile.TemporaryDirectory(prefix='clinic-wasm-compat-') as temp:
        root = Path(temp)
        canonical = root / 'canonical.wasm'
        padded = root / 'padded.wasm'
        shipped = root / 'engine.wasm'
        canonical.write_bytes(control(b'\x00'))
        padded.write_bytes(control(bytes.fromhex('80 80 80 80 00')))
        shipped.write_bytes(packed_wasm(bundle))

        # Both controls are legal with reference-types; only the canonical
        # reserved zero is accepted by the older reference-types-off rule.
        for path, enabled in [(canonical, False), (canonical, True), (padded, True)]:
            result = validate(path, enabled)
            if result.returncode:
                sys.exit(f'Valid control unexpectedly rejected: {result.stderr}')
        rejected = validate(padded)
        if rejected.returncode == 0 or 'call_indirect reserved value must be 0' not in rejected.stderr:
            sys.exit(f'Padded legacy table index was not rejected as expected: {rejected.stderr}')
        print('Reference-types-off validation controls: PASS')

        result = validate(shipped)
        if result.returncode:
            sys.exit(f'Shipped WebAssembly is incompatible with reference-types-off validation:\n{result.stderr}')
        print('Shipped WebAssembly reference-types-off validation: PASS')

        good_abi=root/"valid-abi.wasm"
        bad_abi=root/"wrong-signature.wasm"
        good_abi.write_bytes(abi_control())
        bad_abi.write_bytes(abi_control(wrong_input=True))
        for path in (good_abi,bad_abi):
            result=validate(path)
            if result.returncode:
                sys.exit(f"ABI control unexpectedly failed basic Wasm validation: {result.stderr}")
        verify_abi_signatures(good_abi)
        try:
            verify_abi_signatures(bad_abi)
        except ValueError as error:
            if "export signatures differ" not in str(error):
                raise
        else:
            sys.exit("Valid wrong-signature Wasm was incorrectly accepted")
        verify_abi_signatures(shipped)
        print("WASM ABI signatures: correct/wrong-type controls and selected module PASS")


if __name__ == '__main__':
    main()
