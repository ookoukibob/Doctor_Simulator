use serde_json::Value;
use std::{
    collections::HashSet,
    env, fs,
    path::{Component, Path, PathBuf},
};

fn read_json(path: &Path) -> Value {
    let source = fs::read_to_string(path)
        .unwrap_or_else(|error| panic!("cannot read database source {}: {error}", path.display()));
    serde_json::from_str(&source)
        .unwrap_or_else(|error| panic!("invalid database JSON {}: {error}", path.display()))
}

fn text<'a>(value: &'a Value, key: &str, context: &str) -> &'a str {
    value[key]
        .as_str()
        .filter(|value| !value.is_empty())
        .unwrap_or_else(|| panic!("{context}: missing/invalid {key}"))
}

fn rows<'a>(value: &'a Value, context: &str) -> &'a Vec<Value> {
    value
        .as_array()
        .unwrap_or_else(|| panic!("{context}: expected an array"))
}

fn source_file(root: &Path, dir: &Path, name: &str, department: &str) -> PathBuf {
    let path = dir.join(name);
    let canonical = path.canonicalize().unwrap_or_else(|error| {
        panic!(
            "specialty {department}: missing database source {}: {error}",
            path.display()
        )
    });
    assert!(
        canonical.is_file() && canonical.starts_with(root),
        "{department}: invalid database source {}",
        path.display()
    );
    canonical
}

// Match the editable-schema validator's source discovery rule. A full
// departmental three-file directory must be explicitly registered; unrelated
// files and partially populated non-catalog folders are not departments.
fn check_registered_catalog_directories(
    root: &Path,
    directory: &Path,
    registered: &HashSet<PathBuf>,
) {
    if directory != root
        && ["cases.json", "drugs.json", "exams.json"]
            .iter()
            .all(|name| directory.join(name).is_file())
    {
        assert!(
            registered.contains(directory),
            "unregistered specialty directory {}; register it or keep drafts outside database/",
            directory.strip_prefix(root).unwrap_or(directory).display()
        );
    }
    for entry in fs::read_dir(directory).unwrap_or_else(|error| {
        panic!(
            "cannot inspect database structure {}: {error}",
            directory.display()
        )
    }) {
        let entry = entry.expect("cannot inspect database directory entry");
        // file_type does not follow symlinks; manifest source paths are
        // independently canonicalized and confined to the database root.
        if entry
            .file_type()
            .expect("cannot read database entry type")
            .is_dir()
        {
            check_registered_catalog_directories(root, &entry.path(), registered);
        }
    }
}

fn main() {
    let db_path = PathBuf::from(env::var_os("CARGO_MANIFEST_DIR").unwrap()).join("../database");
    let db = db_path.canonicalize().unwrap_or_else(|error| {
        panic!("missing database directory {}: {error}", db_path.display())
    });
    println!("cargo:rerun-if-changed={}", db.display());
    println!("cargo:rerun-if-env-changed=CLINIC_BUILD_INPUT_SHA256");
    let manifest = read_json(&db.join("manifests/specialties.json"));
    assert_eq!(
        manifest["schemaVersion"], 1,
        "unsupported specialties manifest version"
    );
    let baseline = read_json(&db.join("manifests/release-baseline.json"));
    assert_eq!(
        baseline["schemaVersion"], 1,
        "unsupported release baseline version"
    );
    let legacy_count = baseline["legacySlotCount"]
        .as_u64()
        .expect("invalid legacySlotCount") as usize;
    let mut code = format!("const LEGACY_SLOT_COUNT: usize = {legacy_count};\n");
    let mut specialty_rows = String::from("const SPECIALTIES: &[(&str, &str, &str, &str)] = &[\n");

    let mut departments = HashSet::new();
    let mut department_order = Vec::new();
    let mut directories = HashSet::new();
    let mut case_ids = HashSet::new();
    let mut primary = false;
    for (position, entry) in rows(&manifest["departments"], "specialties.departments")
        .iter()
        .enumerate()
    {
        let department = text(entry, "id", "specialties entry");
        let profile = text(entry, "profile", department);
        let directory = Path::new(text(entry, "directory", department));
        assert!(
            directory
                .components()
                .all(|c| matches!(c, Component::Normal(_))),
            "{department}: directory must stay inside database/"
        );
        assert!(
            departments.insert(department),
            "duplicate specialty {department}"
        );
        department_order.push(department);
        let dir = db.join(directory);
        let cases = source_file(&db, &dir, "cases.json", department);
        let drugs = source_file(&db, &dir, "drugs.json", department);
        let exams = source_file(&db, &dir, "exams.json", department);
        let canonical_dir = dir.canonicalize().expect("invalid specialty directory");
        assert!(
            canonical_dir != db && canonical_dir.starts_with(&db),
            "{department}: directory must stay inside database/"
        );
        assert!(
            directories.insert(canonical_dir),
            "duplicate specialty directory {}",
            directory.display()
        );
        let case_data = read_json(&cases);
        let cases_rows = rows(&case_data, &format!("{department}/cases.json"));
        assert!(!cases_rows.is_empty(), "{department}: no cases");
        for row in cases_rows {
            let id = text(row, "id", department);
            assert_eq!(
                row["department"], department,
                "{id}: wrong department for manifest entry {department}"
            );
            assert!(case_ids.insert(id.to_owned()), "duplicate case {id}");
        }
        let drug_data = read_json(&drugs);
        rows(
            &drug_data["items"],
            &format!("{department}/drugs.json items"),
        );
        rows(
            &drug_data["rules"],
            &format!("{department}/drugs.json rules"),
        );
        let exam_data = read_json(&exams);
        rows(
            &exam_data["checks"],
            &format!("{department}/exams.json checks"),
        );
        rows(
            &exam_data["groups"],
            &format!("{department}/exams.json groups"),
        );
        assert!(
            exam_data["resultsByCase"].is_object(),
            "{department}/exams.json resultsByCase: expected an object"
        );

        match profile {
            "primary" => {
                assert!(
                    !primary && position == 0 && department == "psychiatry",
                    "manifest primary must be the first psychiatry entry"
                );
                primary = true;
                code.push_str(&format!(
                    "const PRIMARY_DEPARTMENT: &str = {department:?};\nconst PRIMARY_CASES: &str = include_str!({cases:?});\nconst PRIMARY_DRUGS: &str = include_str!({drugs:?});\nconst PRIMARY_EXAMS: &str = include_str!({exams:?});\n"
                ));
            }
            "specialty" => {
                specialty_rows.push_str(&format!(
                    "({department:?}, include_str!({cases:?}), include_str!({drugs:?}), include_str!({exams:?})),\n"
                ));
            }
            _ => panic!("specialty {department}: unknown profile {profile}"),
        }
    }
    assert!(primary, "missing primary psychiatry manifest entry");
    check_registered_catalog_directories(&db, &db, &directories);
    let published_order: Vec<_> = rows(
        &baseline["departmentOrder"],
        "release-baseline.departmentOrder",
    )
    .iter()
    .map(|entry| entry.as_str().expect("invalid published department ID"))
    .collect();
    assert!(
        department_order.starts_with(&published_order),
        "published specialty manifest order must not change"
    );

    let catalogs = read_json(&db.join("shared/catalogs.json"));
    let advertised: HashSet<_> = rows(&catalogs["departments"], "catalogs.departments")
        .iter()
        .map(|entry| text(entry, "id", "catalogs.departments"))
        .collect();
    assert_eq!(
        advertised, departments,
        "specialties manifest and advertised departments disagree"
    );

    let index = read_json(&db.join("manifests/case-index.json"));
    let slots: Vec<(String, Option<usize>)> = serde_json::from_value(index)
        .expect("case-index.json: expected [case ID, legacy slot] rows");
    // Both Python schema validation and direct Cargo builds compare against
    // this same frozen prefix; appended cases retain their own new indices.
    let published_slots: Vec<(String, Option<usize>)> =
        serde_json::from_value(baseline["caseIndexPrefix"].clone())
            .expect("invalid release-baseline.caseIndexPrefix");
    assert_eq!(
        published_slots.len() as u64,
        baseline["caseCount"].as_u64().expect("invalid caseCount"),
        "release baseline caseIndexPrefix length mismatch"
    );
    assert!(
        slots.starts_with(&published_slots),
        "case-index.json published prefix changed; append new IDs with null old slot"
    );
    let mut legacy = HashSet::new();
    for (id, old) in slots {
        assert!(
            case_ids.remove(&id),
            "case-index.json missing or repeated case {id}"
        );
        if let Some(old) = old {
            assert!(
                old < legacy_count && legacy.insert(old),
                "case-index.json invalid or repeated legacy slot {old}"
            );
        }
    }
    assert!(
        case_ids.is_empty(),
        "case-index.json: append manifest cases missing from the index: {case_ids:?}"
    );
    assert_eq!(
        legacy.len(),
        legacy_count,
        "case-index.json incomplete legacy slots"
    );

    specialty_rows.push_str("];\n");
    code.push_str(&specialty_rows);
    fs::write(
        PathBuf::from(env::var_os("OUT_DIR").unwrap()).join("specialty_index.rs"),
        code,
    )
    .unwrap();
}
