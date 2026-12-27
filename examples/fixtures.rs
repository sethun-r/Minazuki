//! Export the same native imports and scaled CDP events used in the Windows app.
use minazuki::{catalog::Store, mouse::Route};
use std::{fs, path::PathBuf};
fn main() -> anyhow::Result<()> {
    let mut args = std::env::args_os().skip(1).peekable();
    let trusted = args.peek().is_some_and(|arg| arg == "--trusted-fixtures");
    if trusted {
        args.next();
    }
    let mut paths = args.map(PathBuf::from);
    let store = Store::new(paths.next().expect("specify an output directory"))?;
    let catalog = paths
        .map(|p| {
            store.import(&p).or_else(|e| {
                if !trusted {
                    return Err(e);
                }
                let review = e.downcast::<minazuki::catalog::Review>()?;
                store.import_approved(&p, &review.0)
            })
        })
        .collect::<anyhow::Result<Vec<_>>>()?;
    fs::write(store.0.join("catalog.json"), serde_json::to_vec(&catalog)?)?;
    let controls: std::collections::BTreeMap<_, _> =
        catalog.iter().map(|p| (&p.id, &p.controls)).collect();
    fs::write(
        store.0.join("controls.json"),
        serde_json::to_vec(&controls)?,
    )?;
    let mut route = Route::default();
    for (held, x, y) in [
        (false, 120, 150),
        (true, 120, 150),
        (true, 360, 270),
        (false, 360, 270),
        (true, 120, 150),
        (false, 120, 150),
    ] {
        route.sample(true, held, x, y, 1.5, 0);
    }
    let packets: Vec<_> = std::iter::from_fn(|| route.take()).collect();
    fs::write(store.0.join("packets.json"), serde_json::to_vec(&packets)?)?;
    Ok(())
}
