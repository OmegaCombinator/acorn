//! Certificate replay divergence between `verify` and `check --strict` on the
//! same certificate — fully self-contained (in-memory mock, no acornlib).
//!
//! Imported facts are exported per usage mode: `verify` exports the full
//! lowered fact (`ExportedFact::Prove`), `check` exports pre-normalized
//! assumption clauses (`ExportedFact::Check`). The two surfaces replay a
//! certificate's `br` (boolean reduction) steps against different clause
//! layouts, so the same certificate can replay under verify and be rejected
//! by check (observed on acornlib-omega data/cardinal/countable.ac:
//! "br step 23 does not apply NegatedForallToExists@1 from premise 21").

use crate::elaborator::lowered_module::ExportedFact;
use crate::module::{LoadState, ModuleId};
use crate::project::{Project, ProjectConfig, UsageMode};

fn mock_project_with_mode(usage_mode: UsageMode) -> Project {
    let mock_dir = std::path::PathBuf::from("/mock");
    let config = ProjectConfig {
        usage_mode,
        use_filesystem: false,
        read_cache: false,
        write_cache: false,
        update_version: false,
    };
    Project::new(mock_dir.clone(), mock_dir.join("build"), config)
        .expect("mock project creation failed")
}

/// A base module whose exported fact has a negated forall disjunct plus a
/// second literal — the same shape as the failing source clause in
/// countable.ac.
const BASE_SRC: &str = r#"
        inductive Foo {
            mk
        }

        let p: Foo -> Foo -> Bool = axiom

        axiom imported_fact(x: Foo) {
            not (forall(y: Foo) { p(x, y) }) or exists(z: Foo) { p(z, x) }
        }
    "#;

/// Verify-mode and check-mode projects export the imported fact on different
/// surfaces (Prove vs Check). This is the mechanism behind the divergence.
#[test]
fn imported_fact_surface_differs_by_mode() {
    let mut vp = mock_project_with_mode(UsageMode::Verify);
    vp.mock("/mock/base.ac", BASE_SRC);
    let vid = vp.load_module_by_name("base").expect("load");
    let v_shape: Vec<String> = vp
        .get_module_export(vid)
        .expect("export")
        .facts()
        .map(|fact| match fact {
            ExportedFact::Prove(f) => format!("Prove({} steps)", f.steps.len()),
            ExportedFact::Check(c) => format!("Check({} assumptions)", c.assumptions.len()),
        })
        .collect();

    let mut cp = mock_project_with_mode(UsageMode::Check);
    cp.mock("/mock/base.ac", BASE_SRC);
    let cid = cp.load_module_by_name("base").expect("load");
    let c_shape: Vec<String> = cp
        .get_module_export(cid)
        .expect("export")
        .facts()
        .map(|fact| match fact {
            ExportedFact::Prove(f) => format!("Prove({} steps)", f.steps.len()),
            ExportedFact::Check(c) => format!("Check({} assumptions)", c.assumptions.len()),
        })
        .collect();

    eprintln!("verify export: {v_shape:?}");
    eprintln!("check  export: {c_shape:?}");

    assert!(v_shape.iter().any(|s| s.starts_with("Prove")));
    assert!(c_shape.iter().any(|s| s.starts_with("Check")));
    assert_ne!(v_shape, c_shape, "verify and check should export differently");
}

/// Loading the base module succeeds in both modes (sanity check that the
/// fixture is well-formed).
#[test]
fn base_module_loads_in_both_modes() {
    for mode in [UsageMode::Verify, UsageMode::Check] {
        let mut project = mock_project_with_mode(mode);
        project.mock("/mock/base.ac", BASE_SRC);
        let id = project.load_module_by_name("base").expect("load");
        match project.get_module_by_id(id) {
            LoadState::Ok(_) => {}
            LoadState::Error(e) => panic!("mode {mode:?}: {e}"),
            _ => panic!("no module"),
        }
    }
}
