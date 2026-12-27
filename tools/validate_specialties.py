#!/usr/bin/env python3
"""Validate editable specialty data independently of the frozen release size.

Use --release-baseline to additionally check the exact data in the published
baseline. The ordinary validator accepts new cases appended to case-index.json.
"""
import argparse
import hashlib
import json
import os
import re
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1] / "database"
TEXT_FIELDS = (
    "id", "department", "baseCaseId", "title", "sex", "initialLabel", "initialFace",
    "chiefComplaint", "medicalRecord", "patientStatement", "physicalExam", "handoffTip",
    "sourceNote", "chartType", "correctDiagnosisId",
)
BOOL_FIELDS = ("critical", "canBecomeCritical", "needsAdmission")
NUMBER_FIELDS = ("initialComplexity", "deteriorationStep", "deteriorationInterval")
DRUG_FIELDS = ("correctDrugIds", "effectiveDrugIds", "secondaryDrugIds", "decoyDrugIds")
SEQUENCE_FIELDS = ("faceProgression", "complexityProgression", "labelProgression")


def unique_fields(pairs):
    result = {}
    for key, value in pairs:
        if key in result:
            raise ValueError(f"duplicate JSON key: {key}")
        result[key] = value
    return result


def read(file, root=ROOT):
    path = root / file
    try:
        return json.loads(path.read_text(encoding="utf-8"), object_pairs_hook=unique_fields)
    except (OSError, ValueError) as error:
        raise ValueError(f"{path}: {error}") from error


def check(ok, message):
    if not ok:
        raise ValueError(message)


def text(value):
    return isinstance(value, str) and bool(value.strip())


def integer(value):
    return type(value) is int


def index(rows, label):
    check(isinstance(rows, list), f"{label}: expected a list")
    result = {}
    for row in rows:
        check(isinstance(row, dict) and text(row.get("id")), f"{label}: entry missing ID")
        key = row["id"]
        check(key not in result, f"{label}: duplicate ID {key}")
        result[key] = row
    return result


def refs(ids, known, label):
    check(isinstance(ids, list) and all(text(i) for i in ids), f"{label}: expected ID list")
    check(len(set(ids)) == len(ids), f"{label}: duplicated IDs")
    missing = set(ids) - set(known)
    check(not missing, f"{label}: unknown ID(s) {sorted(missing)}")


def check_registered_catalog_directories(root, registered):
    # A complete three-file departmental catalog is data, not an ignored
    # scratch folder. Other files/directories may contain ordinary metadata.
    root = root.resolve()

    def walk_error(error):
        raise ValueError(f"cannot inspect database structure: {error}")

    for current, _, files in os.walk(root, followlinks=False, onerror=walk_error):
        directory = Path(current)
        if directory == root:
            continue
        if {"cases.json", "drugs.json", "exams.json"} <= set(files) and all(
            (directory / name).is_file() for name in ("cases.json", "drugs.json", "exams.json")
        ):
            check(directory.resolve() in registered,
                  f"unregistered specialty directory {directory.relative_to(root)}; register it or keep drafts outside database/")


def load_manifest(root=ROOT):
    manifest = read("manifests/specialties.json", root)
    check(manifest.get("schemaVersion") == 1, "specialties.json: unsupported schemaVersion")
    entries = manifest.get("departments")
    by_dept = index(entries, "specialties.json departments")
    check(bool(entries) and entries[0]["id"] == "psychiatry" and entries[0].get("profile") == "primary",
          "specialties.json: first entry must be primary psychiatry")
    directories = set()
    for entry in entries:
        cid = entry["id"]
        profile = entry.get("profile")
        check(profile == ("primary" if cid == "psychiatry" else "specialty"),
              f"{cid}: invalid manifest profile")
        check(text(entry.get("directory")), f"{cid}: missing manifest directory")
        directory = Path(entry["directory"])
        check(not directory.is_absolute() and ".." not in directory.parts and
              root.resolve() in (root / directory).resolve().parents,
              f"{cid}: directory must stay inside database/")
        resolved = (root / directory).resolve()
        check(resolved not in directories, f"{cid}: duplicate specialty directory")
        directories.add(resolved)
        for name in ("cases.json", "drugs.json", "exams.json"):
            path = root / directory / name
            check(path.is_file() and root.resolve() in path.resolve().parents,
                  f"{cid}: missing/invalid database source {path}")
    check_registered_catalog_directories(root, directories)
    catalogs = read("shared/catalogs.json", root)
    check(set(index(catalogs["departments"], "catalogs departments")) == set(by_dept),
          "specialties.json and catalogs.json departments disagree")
    return entries


def validate_device_alternatives(c, by_device):
    if "deviceAlternatives" not in c:
        return
    label = f"{c['id']}: deviceAlternatives"
    alternatives = c["deviceAlternatives"]
    check(isinstance(alternatives, dict) and bool(alternatives), f"{label}: expected a nonempty object")
    required = set(c["correctDeviceIds"])
    decoys = set(c.get("decoyDeviceIds", []))
    already = set()
    for slot, choices in alternatives.items():
        check(slot in required, f"{label}: unknown required slot {slot}")
        refs(choices, by_device, label)
        check(bool(choices), f"{label}: empty alternative list")
        check(not (set(choices) & (required | decoys)), f"{label}: alias conflicts with required/decoy device")
        check(not (set(choices) & already), f"{label}: alias reused across slots")
        already.update(choices)


def validate_route(c, known, by_exam, by_drug, surgeries):
    cid = c["id"]
    for key in ("requiresMedicationReview",):
        if key in c:
            check(type(c[key]) is bool, f"{cid}: {key} must be bool")
    if "medicationSelectionMode" in c:
        check(c["medicationSelectionMode"] in ("single", "multiple"), f"{cid}: invalid medicationSelectionMode")
    for key in ("medicationNote", "medicationReview"):
        if key in c:
            check(isinstance(c[key], str), f"{cid}: {key} must be string")
    if "wardConsultDeptIds" in c:
        refs(c["wardConsultDeptIds"], known, f"{cid}: wardConsultDeptIds")
    positive = set()
    for key in DRUG_FIELDS:
        refs(c.get(key), by_drug, f"{cid}: {key}")
        if key != "decoyDrugIds":
            positive.update(c[key])
    alternatives = c.get("effectiveRegimens", [])
    check(isinstance(alternatives, list), f"{cid}: effectiveRegimens must be a list")
    for regimen in alternatives:
        refs(regimen, by_drug, f"{cid}: effectiveRegimens")
        check(regimen, f"{cid}: empty effectiveRegimen")
        positive.update(regimen)
    check(not positive.intersection(c["decoyDrugIds"]), f"{cid}: positive/decoy overlap")
    if "carePlan" in c:
        options = index(c["carePlan"], f"{cid}: carePlan")
        check(all(text(o.get("label")) and type(o.get("correct")) is bool for o in options.values()),
              f"{cid}: carePlan option requires label and correct bool")
        # Multiple equally valid referral answers are intentional.
        check(any(o["correct"] for o in options.values()) and any(not o["correct"] for o in options.values()),
              f"{cid}: carePlan requires correct and alternative choices")
    check(not ("wardPlan" in c and "reassessment" in c),
          f"{cid}: staged wardPlan and reassessment are distinct observation routes")
    for name in ("wardPlan", "reassessment"):
        if name not in c:
            continue
        plan = c[name]
        check(isinstance(plan, dict) and text(plan.get("situation")), f"{cid}: {name} requires situation")
        refs(plan.get("requiredExamIds"), by_exam, f"{cid}: {name}.requiredExamIds")
        rows = index(plan.get("options"), f"{cid}: {name}.options")
        check(rows and any(integer(o.get("points")) and o["points"] > 0 for o in rows.values()),
              f"{cid}: {name} has no creditable option")
        for o in rows.values():
            check(text(o.get("label")) and integer(o.get("points")) and o["points"] >= 0,
                  f"{cid}: {name} option {o['id']} invalid label/points")
            if name == "wardPlan":
                check(o.get("group") in ("drug", "care") and integer(o.get("durationMin")) and o["durationMin"] > 0,
                      f"{cid}: wardPlan option {o['id']} requires valid group/durationMin")
                # Ward-stage choices live in their own authored option
                # namespace: e.g. lorazepam_iv has no ordinary prescription
                # catalog entry. The engine resolves these IDs in this plan.
        if name == "wardPlan" and plan.get("combination") is True:
            pairs = plan.get("incompatiblePairs")
            check(isinstance(pairs, list) and all(isinstance(pair,list) and len(pair)==2 and pair[0]!=pair[1] and all(item in rows for item in pair) for pair in pairs),
                  f"{cid}: invalid incompatiblePairs")
            for option in rows.values():
                if option["group"] == "drug":
                    check(option.get("role") in ("sedation","bp_control","adjunct","avoid"), f"{cid}: invalid ward drug role")
                    if option["role"] == "adjunct":
                        refs(option.get("requiresExamIds"), by_exam, f"{cid}: adjunct review exams")
            check(any(o.get("role")=="sedation" and o["points"]==10 for o in rows.values())
                  and any(o.get("role")=="bp_control" for o in rows.values())
                  and sum(o["points"] for o in rows.values() if o["group"]=="care")==10,
                  f"{cid}: incomplete or over-scored combination rubric")
        if name == "reassessment":
            check(text(plan.get("examPrompt")), f"{cid}: reassessment requires examPrompt")
    if "surgeryPlan" in c:
        plan = c["surgeryPlan"]
        check(isinstance(plan, dict), f"{cid}: invalid surgeryPlan")
        if "supplemental" in plan:
            check(plan["supplemental"] is True, f"{cid}: surgeryPlan.supplemental must be true")
        refs(plan.get("decoyIds"), surgeries, f"{cid}: surgeryPlan.decoyIds")
        check(len(plan["decoyIds"]) == 2 and plan.get("correctId") in surgeries
              and plan["correctId"] not in plan["decoyIds"], f"{cid}: surgeryPlan correct/decoy IDs conflict")
    check(bool(c["correctDrugIds"] or c["correctDeviceIds"] or
               any(c.get(k) for k in ("carePlan", "wardPlan", "reassessment", "surgeryPlan"))),
          f"{cid}: missing treatment route")


def validate_department(entry, root, known, references, general):
    department, directory = entry["id"], Path(entry["directory"])
    primary = entry["profile"] == "primary"
    cases = read(directory / "cases.json", root)
    exams = read(directory / "exams.json", root)
    drugs = read(directory / "drugs.json", root)
    by_case = index(cases, f"{department} case")
    check(bool(by_case), f"{department}: empty case catalog")
    by_exam = index(exams["checks"], f"{department}: specialty exam")
    by_drug = index(drugs["items"], f"{department}: specialty drug")
    by_option = index([x for group in exams["groups"] for x in group["options"]], f"{department}: grouped exam")
    by_device = index(references["devices"], "device")
    surgeries = index(general["surgeries"], "surgery")
    # Psychiatry keeps distinct groups and may append an ungrouped, authored
    # exam. Other specialties have full grouped catalogs and per-case coverage.
    check(set(by_option) <= set(by_exam) and (primary or set(by_exam) == set(by_option)),
          f"{department}: exam groups and checks disagree")
    check(set(exams["resultsByCase"]) == set(by_case), f"{department}: exam result case IDs disagree")
    check(primary or {e["id"] for e in general["checks"]} <= set(by_exam), f"{department}: general checks missing")
    for key, item in by_exam.items():
        check(set(item) == {"id", "displayName", "timeCost"} and text(item["displayName"]) and
              integer(item["timeCost"]) and item["timeCost"] > 0, f"{department}/{key}: check fields")
        if key in by_option:
            check(set(by_option[key]) == set(item) | {"pinyinInitials"} and
                  all(by_option[key][k] == item[k] for k in item), f"{department}/{key}: option/check mismatch")
    for key, item in by_drug.items():
        check(set(item) == {"id", "displayName", "indication", "category", "pinyin", "pinyinInitials", "tags", "harmful"}
              and all(text(item[k]) for k in ("displayName", "indication", "category", "pinyin", "pinyinInitials"))
              and isinstance(item["tags"], list) and all(text(t) for t in item["tags"]) and type(item["harmful"]) is bool,
              f"{department}/{key}: invalid drug entry")
        # Existing primary catalog intentionally uses some unmarked indications
        # and numeric pinyin (e.g. vitamin B1); do not rewrite naming/medical data.
        if not primary:
            check(item["indication"].endswith("【审】") and
                  all(re.fullmatch("[a-z]+", item[k]) for k in ("pinyin", "pinyinInitials")),
                  f"{department}/{key}: invalid specialty drug annotation")
    rules = index(drugs["rules"], f"{department}: regimen rule")
    for cid, c in by_case.items():
        for key in TEXT_FIELDS:
            check(text(c.get(key)), f"{cid}: missing/invalid required field {key}")
        check(c["department"] == department, f"{cid}: case department must be {department}")
        check(c["sex"] in {"female", "male"} and isinstance(c.get("ageRange"), list)
              and len(c["ageRange"]) == 2 and all(integer(n) for n in c["ageRange"])
              and 0 <= c["ageRange"][0] <= c["ageRange"][1] <= 120, f"{cid}: demographics")
        for key in BOOL_FIELDS:
            check(type(c.get(key)) is bool, f"{cid}: {key} must be bool")
        for key in NUMBER_FIELDS:
            check(integer(c.get(key)) and (key != "deteriorationInterval" or c[key] > 0), f"{cid}: invalid {key}")
        check(c["chartType"] == ("admission" if c["needsAdmission"] else "outpatient"), f"{cid}: chart/admission mismatch")
        for key in SEQUENCE_FIELDS:
            check(isinstance(c.get(key), list) and len(c[key]) == 3, f"{cid}: invalid {key}")
        urls = c.get("referenceUrls")
        check(isinstance(urls, list) and 1 <= len(urls) <= 3 and all(text(x) and x.startswith("https://") for x in urls), f"{cid}: sources")
        check(isinstance(c.get("interview"), dict) and all(text(c["interview"].get(k)) for k in ("speaker", "text")), f"{cid}: interview")
        fc = c.get("formalChart")
        check(isinstance(fc, dict) and text(fc.get("presentIllness")), f"{cid}: formalChart")
        flags = {k for k, v in fc.items() if isinstance(v, str) and v.startswith("【虚构补充】")}
        check(flags == set(fc.get("fictionalFields", [])), f"{cid}: fictionalFields disagrees with markers")
        dx = index(c.get("diagnosisOptions"), f"{cid} diagnosis")
        check(len(dx) in (4, 5) and all(text(v.get("label")) and type(v.get("correct")) is bool and text(v.get("primaryDept")) for v in dx.values()),
              f"{cid}: invalid diagnosis choices")
        check([k for k, v in dx.items() if v["correct"]] == [c["correctDiagnosisId"]], f"{cid}: exactly one matching diagnosis")
        check({v["primaryDept"] for v in dx.values()} <= known, f"{cid}: diagnosis unknown department")
        refs(c.get("correctDeviceIds"), by_device, f"{cid}: correctDeviceIds")
        validate_device_alternatives(c, by_device)
        validate_route(c, known, by_exam, by_drug, surgeries)
        recommended = index(c.get("exams"), f"{cid} exams")
        optional = exams["resultsByCase"][cid]
        check(isinstance(optional, dict), f"{cid}: optional exam results expected an object")
        all_reports = set(recommended) | set(optional)
        check(recommended and not set(recommended) & set(optional) and all_reports <= set(by_exam)
              and (primary or all_reports == set(by_exam)), f"{cid}: incomplete, unknown or conflicting result coverage")
        for exam_id, item in recommended.items():
            check(set(item) == set(by_exam[exam_id]) | {"result"} and all(
                by_exam[exam_id][k] == item[k] for k in by_exam[exam_id]), f"{cid}: {exam_id} exam metadata")
        for result in [*optional.values(), *(x["result"] for x in recommended.values())]:
            check(text(result) and (primary or result.startswith("【游戏模拟") and len(result.strip()) > 10),
                  f"{cid}: missing or unmarked report")
    for rid, rule in rules.items():
        cid = rule.get("caseId")
        check(cid in by_case, f"{department}/{rid}: unknown rule case {cid}")
        check(rule.get("diagnosisId") in index(by_case[cid]["diagnosisOptions"], f"{cid}: rule diagnosis"),
              f"{department}/{rid}: unknown rule diagnosis")
        refs(rule.get("drugIds"), by_drug, f"{department}/{rid}: rule drugIds")
        check(rule["drugIds"], f"{department}/{rid}: empty rule drugIds")
        for trial in rule.get("trials", []):
            check(trial.get("drugId") in by_drug, f"{department}/{rid}: unknown trial drug")
    combinations = len(by_case) * len(by_exam)
    print(f"OK [{department}]: {len(by_case)} cases, {len(by_drug)} drugs, {len(by_exam)} exams, {combinations} case/exam combinations")
    return by_case, combinations


def validate_database(root=ROOT, filters=(), release=False):
    manifest = load_manifest(root)
    known = {entry["id"] for entry in manifest}
    check(set(filters) <= known, f"unknown department: {sorted(set(filters) - known)}")
    references = read("shared/catalogs.json", root)
    general = read("shared/general.json", root)
    baseline = read("manifests/release-baseline.json", root)
    check(baseline.get("schemaVersion") == 1, "unsupported release baseline version")
    check([e["id"] for e in manifest][:len(baseline["departmentOrder"])] == baseline["departmentOrder"],
          "published department order must not change")
    by_case = {}
    totals = {}
    n_returns = n_primary_returns = 0
    # Even when a filter is given, retain global ID/reference validation.
    for entry in manifest:
        cases, combinations = validate_department(entry, root, known, references, general)
        check(not set(by_case) & set(cases), f"{entry['id']}: global ID collision {sorted(set(by_case) & set(cases))}")
        totals[entry["id"]] = len(cases)
        by_case.update(cases)
        if entry["profile"] == "primary":
            n_primary_returns += combinations
        else:
            n_returns += combinations
    for cid, c in by_case.items():
        check(c["baseCaseId"] in by_case, f"{cid}: unknown baseCaseId")
    # The pre-versioning records remain only for legacy index validation.
    for cid, old in index(general["cases"], "general legacy case").items():
        check(cid in by_case and by_case[cid]["baseCaseId"] == old["baseCaseId"],
              f"{cid}: published legacy case/baseCaseId changed")
    slots = read("manifests/case-index.json", root)
    check(isinstance(slots, list), "case-index.json is not an array")
    seen, legacy = set(), set()
    for row in slots:
        check(isinstance(row, list) and len(row) == 2 and text(row[0]), "case-index.json invalid slot")
        cid, previous = row
        check(cid in by_case and cid not in seen, f"case-index.json missing or repeated case {cid}")
        seen.add(cid)
        if previous is not None:
            check(integer(previous) and 0 <= previous < baseline["legacySlotCount"] and previous not in legacy,
                  f"case-index.json invalid or duplicate legacy slot {previous}")
            legacy.add(previous)
    check(seen == set(by_case), f"case-index.json append missing IDs {sorted(set(by_case)-seen)}")
    check(len(legacy) == baseline["legacySlotCount"], "case-index.json incomplete legacy slots")
    # The immutable list is shared with the Rust build generator. Its
    # historical digest also proves that the new explicit list is unchanged.
    published = baseline.get("caseIndexPrefix")
    check(isinstance(published, list) and len(published) == baseline["caseCount"],
          "release baseline caseIndexPrefix length mismatch")
    prefix = json.dumps(published, ensure_ascii=False, separators=(",", ":")).encode()
    check(hashlib.sha256(prefix).hexdigest() == baseline["caseIndexPrefixSha256"],
          "release baseline caseIndexPrefix digest changed")
    check(slots[:len(published)] == published,
          "case-index.json published prefix changed; append new IDs with null old slot")
    # The exact frozen release is a separate audit, not a growth restriction.
    if release:
        check(totals == baseline["departmentCounts"] and len(by_case) == baseline["caseCount"],
              "release baseline counts differ (ordinary schema validation allows added cases)")
        for name, expected in baseline["fileSha256"].items():
            actual = hashlib.sha256((root / name).read_bytes()).hexdigest()
            check(actual == expected, f"release baseline content changed: {name}")
        print("OK: exact published data baseline")
    print(f"OK: {len(by_case)} case IDs including psychiatry, {n_returns} specialty combinations; {n_primary_returns} primary case/exam combinations")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("departments", nargs="*", help="optional known department IDs (global relationships still checked)")
    parser.add_argument("--database", type=Path, default=ROOT)
    parser.add_argument("--release-baseline", action="store_true")
    args = parser.parse_args()
    try:
        validate_database(args.database, args.departments, args.release_baseline)
    except (ValueError, KeyError, TypeError, OSError) as error:
        sys.exit(f"Data validation failed: {error}")


if __name__ == "__main__":
    main()
