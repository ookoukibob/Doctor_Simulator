#!/usr/bin/env python3
"""Record actual candidate step outcomes; never claim a release/deployment."""
import argparse
import json
from pathlib import Path


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--output', type=Path, required=True)
    parser.add_argument('--git-sha', required=True)
    outcomes = ('success', 'failure', 'skipped', 'cancelled')
    for name in ('build', 'verify', 'regressions'):
        parser.add_argument('--' + name + '-outcome', choices=outcomes, required=True)
    args = parser.parse_args()
    status = {
        'candidateOnly': True,
        'gitSha': args.git_sha,
        'buildOutcome': args.build_outcome,
        'verifyOutcome': args.verify_outcome,
        'regressionsOutcome': args.regressions_outcome,
        'bundleGatePassed': args.build_outcome == args.verify_outcome == args.regressions_outcome == 'success',
    }
    args.output.parent.mkdir(parents=True, exist_ok=True)
    args.output.write_text(json.dumps(status, indent=2) + '\n', encoding='utf-8')


if __name__ == '__main__':
    main()
