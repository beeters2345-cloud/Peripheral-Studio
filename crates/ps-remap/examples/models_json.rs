//! The registry as the interface sees it, for the browser demo:
//! `cargo run -p ps-remap --example models_json > app/src/dev/mice.generated.json`.
use ps_remap::{Action, registry::models};

fn main() {
    let v: Vec<_> = models()
        .iter()
        .map(|m| {
            let controls: Vec<_> = m.controls.iter().map(|c| serde_json::json!({ "id": c.id, "key": c.key, "label": c.label, "place": c.place, "panel": c.panel, "factory": c.factory.map(Action::decode) })).collect();
            serde_json::json!({ "id": m.id, "controls": controls, "panels": m.panels, "live_only": m.live_only, "note": m.note, "sources": m.sources, "evidence": m.evidence, "best": m.best(), "settings": m.settings })
        })
        .collect();
    println!("{}", serde_json::to_string(&v).unwrap());
}
