"""Build both libraries from the same v1 requests, then exercise the clients."""
from hashlib import sha256
import json
import os
from pathlib import Path
import shutil
import subprocess
import sys
import tempfile

ROOT = Path(__file__).resolve().parents[1]
SHARED = ROOT / 'shared'
LEANOX = Path(os.environ['LEANOX_ROOT'])
REQUESTS = SHARED / 'vermod/requests'
TARGET = Path(os.environ.get('CARGO_TARGET_DIR', ROOT / 'target')).resolve() / 'debug'
CLI = TARGET / 'vermod'
BUILD = ROOT / '_build'
PRELUDE = BUILD / 'scheduler.ndjson'
FIXTURE = SHARED / 'examples/verified_access/parity.jsonl'
PYTHON = sys.executable
sys.path.insert(0, str(SHARED / 'vermod'))
from request import fingerprint


def run(*args, cwd=ROOT, error=None, data=None):
    result = subprocess.run(args, cwd=cwd, input=data, capture_output=True)
    if error is None:
        if result.returncode:
            raise RuntimeError(f'{args}\n{result.stderr.decode()}\n{result.stdout.decode()}')
    elif result.returncode == 0 or error not in result.stderr.decode(errors='replace'):
        raise RuntimeError(f'{args} should have failed with {error!r}, got {result}')
    return result.stdout


def build(manifest, root, output, backend, jobs=8, *, prelude=False, error=None):
    run(CLI, 'build', manifest, '--root', root, '--backend', backend,
        '--out', output, '-j', str(jobs), *(['--prelude', PRELUDE] if prelude else []),
        error=error)


def positive(work):
    for name in ('Quota', 'Access', 'Scheduler', 'generic', 'steps', 'extra'):
        root, manifest = SHARED, REQUESTS / f'{name}.json'
        if name in ('generic', 'steps'):
            root, manifest = LEANOX, ROOT / 'conformance/requests' / f'{name}.json'
        if name == 'extra':
            root = ROOT / 'conformance'
            manifest = root / 'extra.json'
        direct = fingerprint(manifest, root)
        for j in (1, 8):
            dest = work / f'{name}{j}'
            build(manifest, root, dest, 'both', j, prelude=name == 'Scheduler')
            report = json.loads((dest / 'report.json').read_bytes())
            assert report['requestSha256'] == direct['request']
            assert report['inputs'][report['request']['source']] == direct['source']
            assert report['inputs']['lean-toolchain'] == direct['toolchain']
            assert report['assumptions'] == (['Quot.sound', 'propext'] if name == 'Scheduler' else [])
            assert report['boundPositions'] == ({'grant': 1} if name == 'Quota' else {})
            if name == 'extra':
                assert 'Support.lean' in report['inputs']
            for path, digest in report['artifacts'].items():
                assert digest == sha256((dest / path).read_bytes()).hexdigest()
                assert (dest / path).read_bytes() == (work / f'{name}1' / path).read_bytes()
        run(CLI, 'compare', work / f'{name}1/report.json', work / f'{name}8/report.json')
        print(f'{name}: matching Rust and OCaml sources with 1 and 8 workers', flush=True)


def adapters(work):
    # Link the original LeanOx client against this build's generated files.
    for name in ('Quota', 'Access'):
        for ext in ('ml', 'mli'):
            shutil.copy(work / f'{name}1/verified.{ext}', work / f'{name.lower()}.{ext}')
    (work / 'policies.ml').write_text('module Access = Access\nmodule Quota = Quota\n')
    shutil.copy(LEANOX / 'examples/verified_access/parity.ml', work / 'parity.ml')
    run('ocamlfind', 'ocamlopt', '-package', 'zarith,yojson', '-linkpkg',
        'quota.mli', 'quota.ml', 'access.mli', 'access.ml', 'policies.ml',
        'parity.ml', '-o', 'parity', cwd=work)
    cargo_out = Path(run(TARGET / 'examples/artifacts').decode().strip())
    for name in ('Quota', 'Access', 'Scheduler', 'generic', 'steps', 'extra'):
        actual = cargo_out / name.lower()
        run(CLI, 'compare', actual / 'report.json', work / f'{name}1/report.json')
        assert (actual / 'verified.rs').read_bytes() == (work / f'{name}1/verified.rs').read_bytes()
    for backend, program in [('rust', TARGET / 'examples/parity'), ('oxcaml', work / 'parity')]:
        run(PYTHON, '-B', SHARED / 'vermod/compare.py', FIXTURE, program)
        report = BUILD / f'{backend}-observations.json'
        modules = ([cargo_out / name / 'report.json' for name in ('quota', 'access')]
                   if backend == 'rust' else [work / 'Quota1/report.json', work / 'Access1/report.json'])
        run(PYTHON, '-B', ROOT / 'tools/observe.py', FIXTURE, program, *modules, '--out', report)
        for bad in [b'["unknown",[]]', b'["grant",["2"]]', b'["grant",["-1","4"]]',
                    b'["grant",["00","1"]]', b'["grant",["4611686018427387904","1"]]',
                    b'["Access.canEdit",[["editor",1]]]', b'["Access.permits",[["both"]]]',
                    b'["Access.review",[["reader",false],0]]', b'\xff']:
            run(program, data=bad + b'\n', error='')
        print(f'{backend}: {report}', flush=True)
    a,b = [json.loads((BUILD / f'{name}-observations.json').read_bytes()) for name in ('rust','oxcaml')]
    assert a['cases'] == b['cases']
    print(f'{len(a["cases"])} matching observations',flush=True)


def rejections(work, backend):
    dest = work / f'last-{backend}'
    manifest = work / 'reject.json'
    source = work / 'Rules.lean'
    shutil.copy(SHARED / 'lean-toolchain', work / 'lean-toolchain')
    original = (SHARED / 'vermod/rejections/Rules.lean').read_text()
    source.write_text(original)
    base = json.loads((REQUESTS / 'Quota.json').read_bytes())
    # Rules contains an unused axiom. The v1 policy requires a nonempty
    # allow list in closure mode. This unrelated allowance must stay unused.
    base.update(source='Rules.lean', exports=['first'], proofs=['viaPredicate'],
                intBounds=[], machineNatMax=None, policy=dict(noAxioms=False, allow=['propext']))

    def attempt(error=None, **changes):
        manifest.write_text(json.dumps(base | changes))
        if error is not None:
            last = dest.resolve(strict=True)
            files = {p.name:p.read_bytes() for p in dest.iterdir()}
        build(manifest, work, dest, backend, error=error)
        if error is not None:
            assert dest.resolve(strict=True) == last
            assert files == {p.name:p.read_bytes() for p in dest.iterdir()}
        return json.loads((dest / 'report.json').read_bytes())

    def bound(proof, error=None):
        return attempt(error, proofs=[], intBounds=[proof], machineNatMax='4611686018427387903')

    assert attempt()['assumptions'] == []
    assert bound('bound')['boundPositions'] == {'first':0}
    for name, error in [('missing','unknown compiled declaration missing'),
                        ('first','duplicate declaration first'),
                        ('choosesFirst','expected a theorem: choosesFirst'),
                        ('unrelated','no required theorem mentions first'),
                        ('proofOnly','no required theorem mentions first'),
                        ('untrusted','depends on axiom assumptionOnly')]:
        attempt(error, proofs=[name])
    attempt('disallowed axiom assumptionOnly', policy=dict(noAxioms=True,allow=[]))
    for name in ('partialBound','swappedBound','assumedBound'):
        bound(name, 'expected a universal Nat.le bound on an entry: ' + name)
    source.write_text(original.replace(':= x\n',':= y\n',1))
    bound('bound','bound: type mismatch')
    for fixture, entry in [('Indexed','keepTree'),('Sized','keepSized'),
                           ('Proof','withProof'),('Dependent','invoke')]:
        shutil.copy(SHARED / f'vermod/rejections/{fixture}.lean', source)
        error = 'expected type parameters for Sized' if fixture=='Sized' else 'unsupported argument of '+entry
        attempt(error,exports=[entry],proofs=[entry+'_eq'])
    source.write_text('axiom dataValue : Nat\ndef runData : Nat := dataValue\n'
                      'theorem runData_eq : runData = dataValue := by rfl\n')
    attempt('executable dependency on axiom dataValue', exports=['runData'], proofs=['runData_eq'],
            policy=dict(noAxioms=False,allow=['dataValue']))
    print(f'{backend}: rejected mutations and preserved last successful publication',flush=True)


if __name__ == '__main__':
    with tempfile.TemporaryDirectory(dir=BUILD) as directory:
        work = Path(directory)
        positive(work)
        adapters(work)
        for backend in ('rust', 'oxcaml'):
            rejections(work, backend)
