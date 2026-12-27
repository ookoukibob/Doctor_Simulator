"""Contract for local-only command registration; no test/CI runs in --dry-run."""
import json
import re
import runpy
import io
from contextlib import redirect_stdout
import shutil
import tempfile
import subprocess
import sys
import unittest
from pathlib import Path

ROOT=Path(__file__).resolve().parents[2]
RUNNER=ROOT/'tools/validate-local.py'

class LocalRunnerTests(unittest.TestCase):
    def test_dry_run_classifies_all_current_tests(self):
        result=subprocess.run([sys.executable,str(RUNNER),'all','--dry-run','--json'],
                              cwd=ROOT,capture_output=True,text=True,check=True)
        plan=json.loads(result.stdout)
        self.assertEqual(plan['scope'],'local-only')
        self.assertTrue(plan['steps'])
        required=set(plan['required_test_files'])
        optional=set(plan['observation_files'])
        files={p.relative_to(ROOT/'tests').as_posix()
               for group in ('data','wasm','auxiliary','browser','observations')
               for p in (ROOT/'tests'/group).rglob('*')
               if p.is_file() and p.suffix in ('.cjs','.py')
               and not set(p.relative_to(ROOT/'tests').parts)&{
                   'node_modules','test-results','playwright-report','blob-report',
                   '__pycache__','.pytest_cache'}}
        self.assertEqual(required|optional,files)
        self.assertFalse(required&optional)
        self.assertIn('wasm/treatment-routes.cjs',required)
        self.assertEqual(sum(s['group']=='wasm' and 'tests/wasm/treatment-routes.cjs' in s['argv'] for s in plan['steps']),1)
        step=next(s for s in plan['steps'] if s['group']=='wasm' and 'tests/wasm/treatment-routes.cjs' in s['argv'])
        self.assertIn('--expect-fixed',step['argv'])
        self.assertTrue(any(s['group']=='legacy' for s in plan['steps']))
        self.assertTrue(any(s['group']=='build' for s in plan['steps']))
        for step in plan['steps']:
            self.assertNotIn(step['argv'][0],['gh','git','curl','wget'])
            self.assertNotIn('npx',step['argv'])

    def test_data_uses_real_generator_and_release_is_separate(self):
        def plan(group):
            return json.loads(subprocess.check_output(
                [sys.executable,str(RUNNER),group,'--dry-run','--json'],cwd=ROOT,text=True))['steps']
        data=plan('data')
        release=plan('release-data')
        self.assertTrue(any(s['argv'][-2:]==['tools/verify-generated-local.py','specialties'] for s in data))
        self.assertFalse(any('--release-baseline' in s['argv'] for s in data))
        self.assertTrue(any('--release-baseline' in s['argv'] for s in release))

    def test_focused_browser_uses_only_browser_steps(self):
        p=subprocess.run([sys.executable,str(RUNNER),'browser','--dry-run','--json'],
                         cwd=ROOT,capture_output=True,text=True,check=True)
        self.assertEqual({s['group'] for s in json.loads(p.stdout)['steps']},{'browser'})

    def plan(self, group):
        result=subprocess.run([sys.executable,str(RUNNER),group,'--dry-run','--json'],
                              cwd=ROOT,capture_output=True,text=True)
        self.assertEqual(result.returncode,0,result.stderr)
        return json.loads(result.stdout)['steps']

    def test_package_plan_equals_full_web_suite_groups(self):
        expected=sum((self.plan(group) for group in
                      ('syntax','wasm','auxiliary','browser','observations')),[])
        self.assertEqual(self.plan('package'),expected)

    def test_package_does_not_compile_install_or_run_legacy(self):
        plan=self.plan('package')
        self.assertEqual({step['group'] for step in plan},
                         {'syntax','wasm','auxiliary','browser','observations'})
        for step in plan:
            self.assertNotIn(step['argv'][0],{'cargo','npm','npx','git','gh'})
            self.assertNotIn('tools/verify-generated-local.py',step['argv'])
        manifest=json.loads((ROOT/'tests/local-suites.json').read_text())
        for group in ('wasm','auxiliary','browser','observations'):
            expected=[['tests/'+name,*args] for name,*args in manifest[group]]
            self.assertEqual([step['argv'][1:] for step in plan if step['group']==group],expected)

    def ci_jobs(self):
        # Deliberately check this project's stable two-space job boundaries;
        # full YAML parsing is separately performed at workflow review. No
        # new YAML parser dependency is needed by the package test runner.
        workflow=(ROOT/'.github/workflows/ci.yml').read_text()
        header,job_text=workflow.split('jobs:\n',1)
        starts=list(re.finditer(r'^  ([A-Za-z0-9_-]+):\n',job_text,re.M))
        jobs={m.group(1):job_text[m.end():starts[i+1].start() if i+1<len(starts) else len(job_text)]
              for i,m in enumerate(starts)}
        self.assertEqual(set(jobs),{'source','active-committed','active-rebuilt','legacy'})
        return header,jobs

    def test_ci_source_and_legacy_are_independent(self):
        header,jobs=self.ci_jobs()
        self.assertIn('contents: read',header)
        for event in ('push:', 'pull_request:', 'workflow_dispatch:'):
            self.assertIn(event,header)
        source,legacy=jobs['source'],jobs['legacy']
        self.assertIn('cargo fetch --locked',source)
        self.assertIn('validate-local.py data',source)
        self.assertIn('validate-local.py rust',source)
        self.assertIn('cargo build --offline --lib --locked --target wasm32-unknown-unknown',source)
        self.assertNotIn('engine/build.py',source)
        self.assertIn('working-directory: tests/legacy',legacy)
        self.assertIn('npm ci --no-audit --no-fund',legacy)
        self.assertIn('validate-local.py legacy',legacy)
        self.assertNotIn('engine/build.py',legacy)
        self.assertNotIn('validate-local.py package',legacy)
        for job in jobs.values():
            self.assertIn('persist-credentials: false',job)
            self.assertIn('contents: read',job)
            self.assertIn('node-version: 22',job)
        self.assertNotIn('NODE_PATH',''.join(jobs.values()))
        self.assertNotRegex(''.join(jobs.values()),r'git diff[^\n]*web/generated/engine\.js')

    def test_ci_verifies_committed_and_isolated_rebuilt_bundle(self):
        _,jobs=self.ci_jobs()
        committed,rebuilt=jobs['active-committed'],jobs['active-rebuilt']
        for package in (committed,rebuilt):
            self.assertIn('working-directory: tests\n',package)
            self.assertIn('npm ci --no-audit --no-fund',package)
            self.assertNotIn('tests/legacy',package)
            self.assertIn('verify-engine-bundle.py --bundle',package)
            self.assertIn('wasm-compat.py --bundle',package)
            self.assertLess(package.index('verify-engine-bundle.py --bundle'),
                            package.index('validate-local.py package'))
            self.assertLess(package.index('wasm-compat.py --bundle'),
                            package.index('validate-local.py package'))
        self.assertNotIn('engine/build.py',committed)
        self.assertNotRegex(committed,r'cp[^\n]*web/generated/engine\.js')
        self.assertIn('verify-engine-bundle.py --bundle web/generated/engine.js',committed)
        self.assertIn('needs: active-committed',rebuilt)
        self.assertIn('if: ${{ !cancelled() }}',rebuilt)
        self.assertIn('engine/build.py --output',rebuilt)
        self.assertIn('--raw-wasm',rebuilt)
        self.assertIn('CARGO_TARGET_DIR=',rebuilt)
        materialize=rebuilt.index('cp "$RUNNER_TEMP/clinic-ci/rebuilt/engine.js" web/generated/engine.js')
        self.assertLess(rebuilt.index('verify-engine-bundle.py --bundle'),materialize)
        self.assertLess(rebuilt.index('wasm-compat.py --bundle'),materialize)
        self.assertLess(materialize,rebuilt.index('validate-local.py package'))
        self.assertIn("steps.build_wasm.outcome == 'success'",rebuilt)
        self.assertIn('name: generated-engine-bundle',rebuilt)
        for field in ('steps.build_wasm.outcome','steps.verify_rebuilt.outcome','steps.bundle_regressions.outcome'):
            self.assertIn(field,rebuilt)
        self.assertIn('tools/write-ci-bundle-status.py',rebuilt)

    def test_two_dependency_locks_preserve_existing_playwright_versions(self):
        active,legacy=ROOT/'tests',ROOT/'tests/legacy'
        for directory,pkg in ((active,'playwright'),(legacy,'@playwright/test')):
            lockpath=directory/'package-lock.json'
            self.assertTrue(lockpath.is_file(),str(lockpath))
            package=json.loads((directory/'package.json').read_text())
            locked=json.loads(lockpath.read_text())['packages']
            self.assertEqual(package['devDependencies'][pkg],'1.66.0')
            self.assertEqual(locked['']['devDependencies'][pkg],'1.66.0')
            self.assertEqual(locked['node_modules/'+pkg]['version'],'1.66.0')
            self.assertEqual(locked['node_modules/playwright-core']['version'],'1.66.0')

    def test_candidate_status_reflects_failure_and_skipped_without_release_claim(self):
        script=ROOT/'tools/write-ci-bundle-status.py'
        self.assertTrue(script.is_file())
        for build,verify,regressions in (('success','success','success'),
                 ('success','failure','skipped'),('success','success','failure'),
                 ('success','skipped','skipped'),('failure','skipped','skipped')):
            with self.subTest(outcomes=(build,verify,regressions)), tempfile.TemporaryDirectory() as tmp:
                path=Path(tmp)/'status.json'
                result=subprocess.run([sys.executable,str(script),'--output',str(path),
                    '--git-sha','fixture','--build-outcome',build,'--verify-outcome',verify,
                    '--regressions-outcome',regressions],cwd=ROOT,capture_output=True,text=True)
                self.assertEqual(result.returncode,0,result.stderr)
                status=json.loads(path.read_text())
                self.assertTrue(status['candidateOnly'])
                self.assertEqual(status['gitSha'],'fixture')
                self.assertEqual((status['buildOutcome'],status['verifyOutcome'],status['regressionsOutcome']),
                                 (build,verify,regressions))
                self.assertEqual(status['bundleGatePassed'],build==verify==regressions=='success')
                self.assertNotIn('approved',status)

    def reproducibility_comparator(self):
        namespace=runpy.run_path(str(ROOT/'tools/verify-generated-local.py'))
        self.assertIn('compare_reproducible_bundles',namespace)
        return namespace['compare_reproducible_bundles']

    def test_local_reproducibility_keeps_two_fresh_builds_strict(self):
        compare=self.reproducibility_comparator()
        # Synthetic byte pairs test comparison policy only. Real provenance,
        # raw validation, and ABI tests belong to the executable verifier.
        first=(b'wrapper A',b'raw A')
        second=(b'wrapper B',b'raw B')
        with self.assertRaisesRegex(SystemExit,'Local independent builds differ'):
            compare(first,[first,second])

    def test_verified_committed_difference_is_diagnostic_unless_exact_requested(self):
        compare=self.reproducibility_comparator()
        tracked=(b'wrapper from verified compiler A',b'raw A')
        fresh=(b'wrapper from verified compiler B',b'raw B')
        log=io.StringIO()
        with redirect_stdout(log):
            compare(tracked,[fresh,fresh])
        self.assertIn('diagnostic',log.getvalue().lower())
        with self.assertRaisesRegex(SystemExit,'explicit exact'):
            compare(tracked,[fresh,fresh],expect_committed_identical=True)
        compare(fresh,[fresh,fresh],expect_committed_identical=True)

    def fixture_plan(self, manifest, files):
        # Exercise the actual runner in an isolated project, never modifying
        # the current checkout or installing any dependency.
        with tempfile.TemporaryDirectory() as directory:
            project=Path(directory)
            (project/'tools').mkdir()
            (project/'tests').mkdir()
            runner=project/'tools/validate-local.py'
            shutil.copy2(RUNNER,runner)
            (project/'tests/local-suites.json').write_text(json.dumps(manifest))
            for name in files:
                path=project/'tests'/name
                path.parent.mkdir(parents=True,exist_ok=True)
                path.touch()
            return subprocess.run(
                [sys.executable,str(runner),'all','--dry-run','--json'],
                cwd=project,capture_output=True,text=True)

    def nested_manifest(self):
        return {
            'data':[], 'wasm':[['wasm/smoke.cjs','--exact']],
            'auxiliary':[], 'browser':[],
            'observations':[['observations/nested/bench.cjs']],
        }

    def test_nested_tests_and_excluded_dependencies_are_planned(self):
        manifest=self.nested_manifest()
        result=self.fixture_plan(manifest,[
            'wasm/smoke.cjs','observations/nested/bench.cjs',
            'support/helper.cjs','legacy/tests/legacy.cjs',
            'node_modules/dep/index.cjs','browser/test-results/result.cjs',
            'data/__pycache__/cache.py',
        ])
        self.assertEqual(result.returncode,0,result.stderr)
        plan=json.loads(result.stdout)
        self.assertEqual(plan['required_test_files'],['wasm/smoke.cjs'])
        self.assertEqual(plan['observation_files'],['observations/nested/bench.cjs'])
        self.assertEqual([s['argv'] for s in plan['steps'] if s['group']=='wasm'],
                         [['node','tests/wasm/smoke.cjs','--exact']])

    def test_nested_unregistered_tests_fail_explicitly(self):
        for unregistered in ('browser/deep/regression.py','new-group/check.cjs','forgotten.cjs'):
            with self.subTest(path=unregistered):
                result=self.fixture_plan(self.nested_manifest(),[
                    'wasm/smoke.cjs','observations/nested/bench.cjs',unregistered])
                self.assertNotEqual(result.returncode,0)
                self.assertIn('Unclassified:',result.stderr)
                self.assertIn(unregistered,result.stderr)

    def test_missing_nested_test_is_not_silently_omitted(self):
        result=self.fixture_plan(self.nested_manifest(),['observations/nested/bench.cjs'])
        self.assertNotEqual(result.returncode,0)
        self.assertIn('missing:',result.stderr)
        self.assertIn('wasm/smoke.cjs',result.stderr)

    def test_manifest_refuses_wrong_groups_and_unsafe_paths(self):
        for name in ('browser/smoke.cjs','../smoke.cjs','wasm/../smoke.cjs',
                     '/wasm/smoke.cjs','wasm//smoke.cjs','smoke.cjs',
                     'wasm/node_modules/dep.cjs','wasm\\smoke.cjs'):
            with self.subTest(name=name):
                manifest=self.nested_manifest()
                manifest['wasm']=[[name]]
                result=self.fixture_plan(manifest,['observations/nested/bench.cjs'])
                self.assertNotEqual(result.returncode,0)
                self.assertIn('Invalid test path in wasm:',result.stderr)

    def test_duplicate_nested_test_rejected(self):
        manifest=self.nested_manifest()
        manifest['wasm'].append(['wasm/smoke.cjs'])
        result=self.fixture_plan(manifest,['wasm/smoke.cjs','observations/nested/bench.cjs'])
        self.assertNotEqual(result.returncode,0)
        self.assertIn('Duplicate test classification:',result.stderr)

if __name__=='__main__': unittest.main()
