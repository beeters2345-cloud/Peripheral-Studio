use super::*;
use serde_json::Value;

const CONFORMANCE: &str = include_str!("../../../community-kit/psfx-conformance.json");

pub(crate) fn param_from_json(v: &Value) -> Option<Param> {
    let hex = |s: &str| -> Option<[f32; 3]> {
        let h = s.strip_prefix('#')?;
        if h.len() != 6 {
            return None;
        }
        let c = |k: usize| u8::from_str_radix(h.get(k..k + 2)?, 16).ok().map(|v| v as f32 / 255.0);
        Some([c(0)?, c(2)?, c(4)?])
    };
    match v {
        Value::Bool(b) => Some(Param::Num(if *b { 1.0 } else { 0.0 })),
        Value::Number(n) => Some(Param::Num(n.as_f64()? as f32)),
        Value::String(s) => hex(s).map(Param::Color),
        Value::Array(a) => a.iter().map(|x| x.as_str().and_then(hex)).collect::<Option<Vec<_>>>().map(Param::Palette),
        _ => None,
    }
}

fn inputs(v: &Value) -> Inputs {
    let g = |k: &str| v[k].as_f64().unwrap() as f32;
    Inputs {
        x: g("x"),
        y: g("y"),
        lx: g("lx"),
        ly: g("ly"),
        aspect: g("aspect"),
        t: g("t"),
        i: g("i"),
        n: g("n"),
        size_w: g("size_w"),
        size_h: g("size_h"),
        press: g("press"),
        hit_x: g("hit_x"),
        hit_y: g("hit_y"),
        hit_age: g("hit_age"),
        level: g("level"),
    }
}

/// The shared cases: compile errors must match, outputs must match the blessed values. With
/// PSFX_BLESS=1 the file's expectations are rewritten from this implementation.
#[test]
fn conformance_cases() {
    let mut doc: Value = serde_json::from_str(CONFORMANCE).unwrap();
    let inp = inputs(&doc["inputs"]);
    let params: BTreeMap<String, Param> = doc["params"].as_object().unwrap().iter().map(|(k, v)| (k.clone(), param_from_json(v).unwrap())).collect();
    let bless = std::env::var("PSFX_BLESS").is_ok();
    let mut failures = Vec::new();
    for case in doc["cases"].as_array_mut().unwrap() {
        let src = case["src"].as_str().unwrap().to_string();
        let r = compile(&src, &params);
        if let Some(want) = case.get("error").and_then(Value::as_str) {
            match r {
                Ok(_) => failures.push(format!("{src:?}: compiled, expected error {want:?}")),
                Err(e) if !e.message.contains(want) => failures.push(format!("{src:?}: error {:?} lacks {want:?}", e.message)),
                Err(_) => {}
            }
            continue;
        }
        let prog = match r {
            Ok(p) => p,
            Err(e) => {
                failures.push(format!("{src:?}: {e}"));
                continue;
            }
        };
        let (c, a) = prog.run(&inp);
        let got = [c[0], c[1], c[2], a];
        if bless {
            case["expect"] = serde_json::json!(got.iter().map(|v| (*v as f64 * 1e5).round() / 1e5).collect::<Vec<_>>());
            continue;
        }
        let want: Vec<f32> = case["expect"].as_array().unwrap_or_else(|| panic!("{src:?} has no expect; run with PSFX_BLESS=1")).iter().map(|v| v.as_f64().unwrap() as f32).collect();
        if got.iter().zip(&want).any(|(g, w)| (g - w).abs() > 2e-3) {
            failures.push(format!("{src:?}: got {got:?}, want {want:?}"));
        }
    }
    if bless {
        let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../../community-kit/psfx-conformance.json");
        std::fs::write(path, serde_json::to_string_pretty(&doc).unwrap() + "\n").unwrap();
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

#[test]
fn reports_the_inputs_a_program_needs() {
    let p = compile("color = gray(level);", &BTreeMap::new()).unwrap();
    assert!(p.uses_audio && !p.uses_keys && !p.uses_time);
    let p = compile("color = gray(1 - press + t);", &BTreeMap::new()).unwrap();
    assert!(p.uses_keys && p.uses_time && !p.uses_audio);
}

#[test]
fn limits_bound_the_cost_of_a_program() {
    let long = format!("color = gray({});", vec!["x"; 1200].join(" + "));
    assert!(compile(&long, &BTreeMap::new()).unwrap_err().message.contains("too long"));
    let deep = format!("color = gray({}x{});", "(".repeat(60), ")".repeat(60));
    assert!(compile(&deep, &BTreeMap::new()).unwrap_err().message.contains("nested"));
    let huge = "x".repeat(9000);
    assert!(compile(&huge, &BTreeMap::new()).is_err());
    let mut bad = BTreeMap::new();
    bad.insert("sin".to_string(), Param::Num(1.0));
    assert!(compile("color = 1;", &bad).unwrap_err().message.contains("not allowed"));
}

#[test]
fn outputs_are_always_finite_and_in_range() {
    let p = compile("color = rgb(1 / 0, -5, log(-1)) * 1e30; alpha = 7;", &BTreeMap::new()).unwrap();
    let (c, a) = p.run(&Inputs::default());
    assert!(c.iter().all(|v| (0.0..=1.0).contains(v)) && a == 1.0, "{c:?} {a}");
    let p = compile("color = gray(sqrt(-1) * pow(-8, 0.5));", &BTreeMap::new()).unwrap();
    assert_eq!(p.run(&Inputs::default()).0, [0.0, 0.0, 0.0]);
}

/// A realistic effect on a full keyboard stays far inside one frame's budget.
#[test]
fn a_full_keyboard_frame_is_cheap() {
    let src = "let n1 = noise(x * 6 + t, y * 3); let ring = 1 - smoothstep(0, 0.1, abs(dist(x, y, hit_x, hit_y) - hit_age)); color = mix(hsv(x - t * 0.2, 1, 1), #ffffff, ring) * (0.4 + 0.6 * n1);";
    let p = compile(src, &BTreeMap::new()).unwrap();
    let start = std::time::Instant::now();
    let mut acc = 0.0;
    for frame in 0..100 {
        for i in 0..110 {
            let inp = Inputs { x: i as f32 / 110.0, y: 0.5, aspect: 3.0, t: frame as f32 / 30.0, hit_age: 0.3, ..Default::default() };
            acc += p.run(&inp).0[0];
        }
    }
    let per_frame = start.elapsed().as_secs_f64() * 1000.0 / 100.0;
    assert!(acc.is_finite());
    // Debug builds are slow; release is about 20x faster. One frame at 30 fps is 33 ms.
    assert!(per_frame < 10.0, "{per_frame:.2} ms per frame");
}
