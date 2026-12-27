#!/usr/bin/env python3
"""Keep authored specialty referral choices case-specific, without limiting catalog growth."""
import argparse
import json
from pathlib import Path
import unicodedata

ROOT = Path(__file__).resolve().parents[2] / 'database'
TARGET_IDS = ('specialty_targeted', 'specialty_delay', 'specialty_unguided')
ORIGINAL_MINIMUM = 481  # Existing authored group at the rewrite; future cases may append.
GENERIC = (
    '不核对本次已发现的异常，也不安排复评或风险交接。',
    '仅凭症状开一组药，不根据检查及风险分层调整。',
)


def normalized(label):
    return ''.join(char for char in unicodedata.normalize('NFKC', label).casefold()
                   if char.isalnum())


def inspect(root):
    manifest = json.loads((root / 'manifests/specialties.json').read_text(encoding='utf-8'))
    cases_seen, labels_seen, errors = set(), {}, []
    generic = set(map(normalized, GENERIC))
    for dept in manifest['departments']:
        cases = json.loads((root / dept['directory'] / 'cases.json').read_text(encoding='utf-8'))
        for case in cases:
            choices = case.get('carePlan', [])
            choice_ids = tuple(choice['id'] for choice in choices)
            for choice in choices:
                if normalized(choice['label']) in generic:
                    errors.append(f"{case['id']}/{choice['id']}: retired generic label")
            if not set(choice_ids).intersection(TARGET_IDS):
                continue
            cid = case['id']
            if cid in cases_seen:
                errors.append(f'{cid}: duplicate case')
            cases_seen.add(cid)
            if choice_ids != TARGET_IDS or tuple(choice['correct'] for choice in choices) != (True, False, False):
                errors.append(f'{cid}: expected existing correct ID and two false choice IDs in original order')
                continue
            correct = normalized(choices[0]['label'])
            for choice in choices[1:]:
                key = f"{cid}/{choice['id']}"
                norm = normalized(choice['label'])
                if not norm or norm == correct:
                    errors.append(f'{key}: empty or identical to correct option')
                if norm in labels_seen:
                    errors.append(f'{key}: duplicates {labels_seen[norm]}')
                labels_seen[norm] = key
    count = len(cases_seen)
    if count < ORIGINAL_MINIMUM:
        errors.append(f'expected at least {ORIGINAL_MINIMUM} authored referral cases; found {count}')
    if len(labels_seen) != 2 * count:
        errors.append(f'expected two distinct wrong choices per case; found {len(labels_seen)}/{2 * count}')
    print(f'Specialty referral cases: {count}; distinct wrong labels: {len(labels_seen)}')
    if errors:
        for error in errors[:12]:
            print('FAIL:', error)
        raise SystemExit(f'{len(errors)} referral-distractor contract violations')
    print('PASS: referral choice IDs/order/flags, non-generic globally distinct labels; future appended cases supported')


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--database-root', type=Path, default=ROOT)
    inspect(parser.parse_args().database_root)
