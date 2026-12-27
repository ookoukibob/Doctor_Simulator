"""Source/compiled-provenance gates and real bundle checks (no browser/CI)."""
import base64
import gzip
import hashlib
import importlib
import json
import os
from pathlib import Path
import shutil
import subprocess
import sys
import tempfile
import unittest

ROOT = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(ROOT))
sys.dont_write_bytecode=True
BUNDLE = ROOT / "web/generated/engine.js"
SECTION = b".custom_section.clinic_build_input"
HEADER = b"\x00asm\x01\x00\x00\x00"
COMPILER = {"release":"fixture", "commit":"fixture", "host":"fixture",
            "llvm":"fixture", "cargo":"fixture"}

def leb(n):
    out = bytearray()
    while n >= 128:
        out.append((n & 127) | 128)
        n >>= 7
    return bytes(out + bytes([n]))

def custom(name, data):
    body = leb(len(name)) + name + data
    return b"\0" + leb(len(body)) + body

def tagged(digest):
    return HEADER + custom(SECTION, digest.encode("ascii"))

def fixture(root):
    files = {
        "engine/src/lib.rs": b"// example source\n",
        "engine/Cargo.toml": b'[package]\nname="clinic-web"\nversion="0.1.2"\n',
        "engine/Cargo.lock": b'version=4\n[[package]]\nname="clinic-web"\nversion="0.1.2"\n',
        "engine/build.rs": b"fn main() {}\n",
        "engine/build.py": b"# recipe\n",
        "engine/bundle.py": b"# fingerprint code\n",
        "tools/build_simulated_labs.py": b"# generator\n",
        "tools/validate_specialties.py": b"# validator\n",
        "database/manifests/specialties.json": b'{"departments":[{"id":"psychiatry","directory":"departments/psychiatry"}]}',
        "database/manifests/release-baseline.json": b"{}",
        "database/manifests/case-index.json": b"[]",
        "database/shared/catalogs.json": b"{}",
        "database/shared/general.json": b"{}",
        "database/shared/simulated-lab-refinements.json": b"{}",
        "database/generated/simulated-labs.json": b"{}",
        "database/departments/psychiatry/cases.json": b"[]",
        "database/departments/psychiatry/drugs.json": b"[]",
        "database/departments/psychiatry/exams.json": b"{}",
    }
    for name, data in files.items():
        path = root / name
        path.parent.mkdir(parents=True, exist_ok=True)
        path.write_bytes(data)
    return files

def digest_blob(raw):
    return hashlib.sha256(raw).hexdigest()

def encode(raw):
    return base64.b64encode(gzip.compress(raw, mtime=0)).decode("ascii")

class BundleContractTests(unittest.TestCase):
    def setUp(self):
        self.bundle = importlib.import_module("engine.bundle")
        self.temp = tempfile.TemporaryDirectory()
        self.addCleanup(self.temp.cleanup)
        self.project = Path(self.temp.name) / "project"
        self.project.mkdir()
        self.files = fixture(self.project)

    def test_digest_covers_all_source_inputs_and_detects_relative_rename(self):
        first = self.bundle.input_digest(self.project)
        for name, original in self.files.items():
            # Manifest directory is structural, so mutate valid JSON formatting.
            path = self.project / name
            with self.subTest(name=name):
                path.write_bytes(original + b"\n")
                self.assertNotEqual(first, self.bundle.input_digest(self.project))
                path.write_bytes(original)
        target = self.project / "engine/src/new.rs"
        target.write_text("// added source")
        second = self.bundle.input_digest(self.project)
        self.assertNotEqual(first, second)
        target.rename(target.with_name("renamed.rs"))
        self.assertNotEqual(second, self.bundle.input_digest(self.project))

    def test_path_independent_digest_excludes_outputs_caches_and_readmes(self):
        baseline = self.bundle.input_digest(self.project)
        for name in ("web/generated/engine.js", "engine/target/generated.rs",
                     "database/README.md", "README.md", "tests/fake.cjs"):
            path = self.project / name
            path.parent.mkdir(parents=True, exist_ok=True)
            path.write_bytes(b"different unrelated bytes")
        os.utime(self.project / "engine/src/lib.rs", (1, 1))
        clone = Path(self.temp.name) / "elsewhere"
        shutil.copytree(self.project, clone)
        self.assertEqual(self.bundle.input_digest(self.project), baseline)
        self.assertEqual(self.bundle.input_digest(clone), baseline)

    def test_disallows_missing_registered_file_and_symlinked_source(self):
        path = self.project / "database/departments/psychiatry/cases.json"
        path.unlink()
        with self.assertRaisesRegex(ValueError, "missing"):
            self.bundle.input_digest(self.project)
        path.write_bytes(b"[]")
        source = self.project / "engine/src/lib.rs"
        source.unlink()
        source.symlink_to(path)
        with self.assertRaisesRegex(ValueError, "symlink"):
            self.bundle.input_digest(self.project)

    def test_local_release_flags_guard_and_registry_lock(self):
        self.bundle.validate_release_environment(self.project, {})
        for key in ("RUSTFLAGS","CARGO_ENCODED_RUSTFLAGS","CARGO_PROFILE_RELEASE_OPT_LEVEL",
                    "CARGO_TARGET_WASM32_UNKNOWN_UNKNOWN_LINKER",
                    "CARGO_TARGET_X86_64_UNKNOWN_LINUX_GNU_LINKER","RUSTC_WRAPPER"):
            with self.subTest(key=key), self.assertRaisesRegex(ValueError, key):
                self.bundle.validate_release_environment(self.project, {key:"override"})
        config = self.project / "engine/.cargo/config.toml"
        config.parent.mkdir()
        config.write_text('[target.wasm32-unknown-unknown]\nrustflags=["--cfg","altered"]\n')
        with self.assertRaisesRegex(ValueError, "config"):
            self.bundle.validate_release_environment(self.project, {})
        config.unlink()
        lock = self.project / "engine/Cargo.lock"
        lock.write_text(lock.read_text()+'\n[[package]]\nname="local-untracked"\nversion="0.1.0"\n')
        with self.assertRaisesRegex(ValueError, "dependency"):
            self.bundle.input_digest(self.project)

    def test_release_dependency_file_rejects_uninventoried_inputs(self):
        target=Path(self.temp.name)/"target with space"
        generated=target/"wasm32-unknown-unknown/release/build/clinic-web-3050ae2190428e45/out/specialty_index.rs"
        generated.parent.mkdir(parents=True)
        generated.write_text("// from actual build script")
        source=self.project/"engine/src/lib.rs"
        other=self.project/"not-an-input.txt"
        other.write_text("dependency outside inventory")
        depfile=target/"clinic_web.d"
        def make_path(path):
            return str(path).replace(" ","\\ ")
        depfile.write_text(f"{make_path(target/'clinic_web.wasm')}: {make_path(source)} {make_path(generated)} {make_path(self.project/'database')}\n")
        self.bundle.verify_local_depinfo(self.project,target,depfile,{})
        depfile.write_text(depfile.read_text().rstrip()+" "+make_path(other)+"\n")
        with self.assertRaisesRegex(ValueError,"uninventoried"):
            self.bundle.verify_local_depinfo(self.project,target,depfile,{})

    def test_release_dependency_file_accepts_cargo_1_100_generated_index_layout(self):
        target=Path(self.temp.name)/"target with space"
        source=self.project/"engine/src/lib.rs"
        depfile=target/"clinic_web.d"
        def make_path(path):
            return str(path).replace(" ", "\\ ")
        # Captured layouts from real Cargo 1.99 and Cargo 1.102
        # cross-target builds. Cargo 1.100 stabilized the second one.
        layouts=(
            "wasm32-unknown-unknown/release/build/clinic-web-3050ae2190428e45/out/specialty_index.rs",
            "wasm32-unknown-unknown/release/build/clinic-web/b438f32964855980/out/specialty_index.rs",
        )
        for relative in layouts:
            with self.subTest(relative=relative):
                generated=target/relative
                generated.parent.mkdir(parents=True)
                generated.write_text("// from actual build script")
                depfile.write_text(f"{make_path(target/'clinic_web.wasm')}: {make_path(source)} {make_path(generated)}\n")
                self.bundle.verify_local_depinfo(self.project,target,depfile,{})

    def test_generated_index_allowlist_rejects_wrong_location_identity_and_filename(self):
        target=Path(self.temp.name)/"target"
        source=self.project/"engine/src/lib.rs"
        depfile=target/"clinic_web.d"
        prefix="wasm32-unknown-unknown/release/build"
        wrong=(
            target/f"{prefix}/some-other-crate/b438f32964855980/out/specialty_index.rs",
            target/f"{prefix}/clinic-web/invalid-hash/out/specialty_index.rs",
            target/f"{prefix}/clinic-web-incorrect/out/specialty_index.rs",
            target/f"{prefix}/clinic-web/b438f32964855980/extra/specialty_index.rs",
            target/f"{prefix}/clinic-web/b438f32964855980/out/uninventoried.rs",
            target/"wasm32-unknown-unknown/debug/build/clinic-web/b438f32964855980/out/specialty_index.rs",
            Path(self.temp.name)/"other-target"/prefix/"clinic-web/b438f32964855980/out/specialty_index.rs",
        )
        for generated in wrong:
            with self.subTest(path=generated.relative_to(self.temp.name)):
                generated.parent.mkdir(parents=True,exist_ok=True)
                generated.write_text("// not an approved build output")
                depfile.write_text(f"{target/'clinic_web.wasm'}: {source} {generated}\n")
                with self.assertRaisesRegex(ValueError,"uninventoried"):
                    self.bundle.verify_local_depinfo(self.project,target,depfile,{})

    def test_generated_index_does_not_replace_fingerprinted_sources(self):
        target=Path(self.temp.name)/"target"
        generated=target/"wasm32-unknown-unknown/release/build/clinic-web/b438f32964855980/out/specialty_index.rs"
        generated.parent.mkdir(parents=True)
        generated.write_text("// output alone is insufficient")
        depfile=target/"clinic_web.d"
        depfile.write_text(f"{target/'clinic_web.wasm'}: {generated}\n")
        with self.assertRaisesRegex(ValueError,"contains no fingerprinted sources"):
            self.bundle.verify_local_depinfo(self.project,target,depfile,{})
        generated.unlink()
        depfile.write_text(f"{target/'clinic_web.wasm'}: src/lib.rs {generated}\n")
        with self.assertRaisesRegex(ValueError,"missing file"):
            self.bundle.verify_local_depinfo(self.project,target,depfile,{})

    def test_output_must_not_overwrite_an_engine_input(self):
        self.bundle.validate_output_path(self.project,self.project/"web/generated/engine.js")
        self.bundle.validate_output_path(self.project,Path(self.temp.name)/"engine.js")
        for name in ("engine/build.py","engine/src/future.rs","database/generated/simulated-labs.json",
                     "tools/build_simulated_labs.py"):
            with self.subTest(name=name), self.assertRaisesRegex(ValueError,"output"):
                self.bundle.validate_output_path(self.project,self.project/name)

    def test_section_is_required_unique_nonzero_lower_hex(self):
        valid = tagged("a"*64)
        self.assertEqual(self.bundle.compiled_source_sha256(valid), "a"*64)
        for name, raw in (
            ("missing", HEADER),
            ("duplicate", valid + custom(SECTION, b"a"*64)),
            ("zero", tagged("0"*64)), ("uppercase", tagged("A"*64)),
            ("nonhex", tagged("x"*64)), ("short", tagged("a"*63)),
            ("truncated", valid[:-1]), ("wrong-name", HEADER+custom(b"elsewhere", b"a"*64)),
        ):
            with self.subTest(name=name), self.assertRaisesRegex(ValueError, "provenance"):
                self.bundle.compiled_source_sha256(raw)

    def test_distinct_valid_wasm_payloads_same_source_are_not_byte_gate(self):
        sha = self.bundle.input_digest(self.project)
        a = tagged(sha)
        b = a + custom(b"fixture.compiler", b"other-compiler")
        self.assertNotEqual(a,b)
        for raw, compiler in ((a,COMPILER),(b,{**COMPILER, "release":"other-fixture"})):
            script = self.bundle.pack_bundle(raw, sha, compiler)
            metadata, unpacked = self.bundle.verify_bundle(self.project, script, raw)
            self.assertEqual(unpacked,raw)
            self.assertEqual(metadata["sourceSha256"],sha)
            self.assertEqual(metadata["rawWasmSha256"],digest_blob(raw))

    def test_source_edit_rejects_valid_previous_package_and_refreshed_tag_passes(self):
        sha = self.bundle.input_digest(self.project)
        original = self.bundle.pack_bundle(tagged(sha), sha, COMPILER)
        (self.project / "tools/build_simulated_labs.py").write_text("# changed generator")
        with self.assertRaisesRegex(ValueError,"stale"):
            self.bundle.verify_bundle(self.project, original)
        updated = self.bundle.input_digest(self.project)
        refreshed = self.bundle.pack_bundle(tagged(updated), updated, COMPILER)
        self.bundle.verify_bundle(self.project, refreshed)

    def test_wrapper_marker_refresh_cannot_bless_old_compiled_payload(self):
        sha = self.bundle.input_digest(self.project)
        old_raw = tagged("a"*64)
        # The wrapper correctly describes the old raw bytes; merely assigning
        # current source SHA must still fail the independent compiled section.
        metadata = self.bundle.make_metadata(old_raw, sha, COMPILER)
        forged = self.bundle.render_bundle(metadata, encode(old_raw))
        with self.assertRaisesRegex(ValueError, "provenance"):
            self.bundle.verify_bundle(self.project, forged)

    def test_payload_and_canonical_wrapper_negative_controls(self):
        sha = self.bundle.input_digest(self.project)
        raw = tagged(sha)
        metadata = self.bundle.make_metadata(raw, sha, COMPILER)
        valid = self.bundle.pack_bundle(raw, sha, COMPILER)
        render = self.bundle.render_bundle
        for name, invalid in (
            ("extra-js", valid + b"\nthrow Error('not generated');\n"),
            ("bad-base64", render(metadata,"A!")),
            ("bad-gzip", render(metadata,base64.b64encode(b"not gzip").decode())),
            ("wrong-hash", render({**metadata,"rawWasmSha256":"f"*64},encode(raw))),
            ("wrong-size", render({**metadata,"rawWasmBytes":len(raw)+1},encode(raw))),
            ("extra-gzip-member",render(metadata,base64.b64encode(
                gzip.compress(raw,mtime=0)+gzip.compress(b"",mtime=0)).decode())),
            ("duplicate-metadata",valid.replace(b'"schemaVersion":1',b'"schemaVersion":1,"schemaVersion":1')),
        ):
            with self.subTest(name=name), self.assertRaises(ValueError):
                self.bundle.verify_bundle(self.project, invalid)
        with self.assertRaisesRegex(ValueError,"raw"):
            self.bundle.verify_bundle(self.project, valid, raw+b"\0")

class CompiledBundleTests(unittest.TestCase):
    def test_real_shipped_package_contains_compiled_input_tag(self):
        # Independent Node parser detects baseline failure without importing
        # the new implementation: current real old package lacked the section.
        script = """const { loadWasmBundle }=require('./tests/support/wasm.cjs');
const a=loadWasmBundle(); const s=WebAssembly.Module.customSections(a.module,'.custom_section.clinic_build_input');
console.log(JSON.stringify(s.map(x=>Buffer.from(x).toString('ascii'))));"""
        actual = subprocess.check_output(["node","-e",script],cwd=ROOT,text=True)
        tags = json.loads(actual)
        self.assertEqual(len(tags), 1, "actual compiled module must carry exactly one source tag")
        self.assertRegex(tags[0],r"^[0-9a-f]{64}$")
        self.assertNotEqual(tags[0],"0"*64)

    def test_real_verifier_accepts_both_payload_variants_and_rejects_wrong_abi(self):
        bundle = importlib.import_module("engine.bundle")
        sha = bundle.input_digest(ROOT)
        metadata, raw = bundle.verify_bundle(ROOT,BUNDLE.read_bytes())
        # A real existing gameplay module with an extra harmless custom
        # section has different raw bytes but the same compiled source tag.
        # This is a controlled variation, not a second real compiler.
        alternative = raw + custom(b"fixture.compiler",b"other")
        with tempfile.TemporaryDirectory() as directory:
            path = Path(directory) / "engine.js"
            path.write_bytes(bundle.pack_bundle(alternative,sha,{**metadata["compiler"],"release":"fixture-other"}))
            argv = [sys.executable,str(ROOT/"tools/verify-engine-bundle.py"),"--bundle",str(path)]
            good = subprocess.run(argv,cwd=ROOT,capture_output=True,text=True)
            self.assertEqual(good.returncode,0,good.stdout+good.stderr)
            path.write_bytes(bundle.pack_bundle(tagged(sha),sha,metadata["compiler"]))
            bad = subprocess.run(argv,cwd=ROOT,capture_output=True,text=True)
            self.assertNotEqual(bad.returncode,0)
            self.assertIn("ABI",bad.stdout+bad.stderr)

if __name__ == "__main__":
    unittest.main(verbosity=2)
