//! Run `cargo run -p rabbitden-core --features bindings --example export_contracts -- --check` in CI.
use rabbitden_core::*;
use specta::Types;
use specta_typescript::Typescript;
use std::{fs, path::PathBuf};

fn main() -> std::result::Result<(), Box<dyn std::error::Error>> {
    let types = Types::default()
        .register::<LibrarySnapshot>()
        .register::<LibraryOverview>()
        .register::<LibraryPageRequest>()
        .register::<LibraryPage>()
        .register::<ScanJob>()
        .register::<ScanActivity>()
        .register::<ScanJobPage>()
        .register::<ScanJobPageRequest>()
        .register::<ScanUpdate>()
        .register::<ScanIssuePageRequest>()
        .register::<ScanIssuePage>()
        .register::<WorkspaceBackup>()
        .register::<WorkspaceRestorePlan>()
        .register::<DiagnosticPreview>()
        .register::<RaIdentification>()
        .register::<RaGameOwnership>()
        .register::<RaPublicCatalogRequest>()
        .register::<RaPublicCatalogBrowsePage>()
        .register::<RaPublicCatalogSystems>()
        .register::<RaSavedPublicCatalogGame>()
        .register::<RaGameSets>()
        .register::<RaSelectedGameProgress>()
        .register::<Capabilities>()
        .register::<ErrorCode>();
    let exporter = Typescript::default()
        .header("// Generated with Specta from rabbitden-core. Do not edit by hand.\n// Run: cargo run -p rabbitden-core --features bindings --example export_contracts\n");
    let target =
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../packages/contracts/src/index.ts");
    if std::env::args().any(|arg| arg == "--check") {
        let output = exporter.export(&types, specta_serde::Format)?;
        if fs::read_to_string(&target)? != output {
            return Err(
                "Generated contracts differ; rerun the exporter and commit the result".into(),
            );
        }
        println!("Rust/TypeScript contracts match.");
    } else {
        exporter.export_to(&target, &types, specta_serde::Format)?;
        println!("Wrote {}", target.display());
    }
    Ok(())
}
