"""Attach actual ordered host observations to a copy of a build report."""
import argparse
from hashlib import sha256
import json
from pathlib import Path
import subprocess
import sys

sys.path.insert(0, str(Path(__file__).resolve().parents[1] / 'shared/vermod'))
from compare import cases, compare


def observe(fixture, program, reports):
    lines = fixture.read_text(encoding='utf-8').splitlines()
    calls, expected = cases(lines)
    rows = [json.loads(line) for line in lines]
    inputs = [json.loads(path.read_bytes()) for path in reports]
    exports = {name for r in inputs for name in r['request']['exports']}
    if exports != {row[0] for row in rows}:
        raise ValueError('fixture entries differ from requested exports')
    results = subprocess.run([program], input=calls, encoding='utf-8',
                             stdout=subprocess.PIPE, check=True).stdout.splitlines()
    compare(expected, results)
    return {
        'modules': inputs,
        'fixtureSha256': sha256(fixture.read_bytes()).hexdigest(),
        'adapterSha256': sha256(program.read_bytes()).hexdigest(),
        'cases': [{'entry': row[0], 'arguments': row[1], 'observed': json.loads(result)}
                  for row, result in zip(rows, results, strict=True)],
    }


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('fixture', type=Path)
    parser.add_argument('adapter', type=Path)
    parser.add_argument('reports', type=Path, nargs='+')
    parser.add_argument('--out', required=True, type=Path)
    args = parser.parse_args()
    report = observe(args.fixture, args.adapter.resolve(), args.reports)
    args.out.write_text(json.dumps(report, indent=2, sort_keys=True) + '\n')
    print(f'{len(report["cases"])} cases matched on {args.adapter.name}')
