//! The commands as the window sends them, from opening data to a report.

use std::path::PathBuf;
use std::sync::Mutex;

use prism_sem_app::{run, Session};
use serde_json::{json, Value};

struct App(Mutex<Session>);

impl App {
    fn new() -> Self {
        App(Mutex::new(Session::default()))
    }
    fn go(&self, cmd: &str, args: Value) -> Value {
        run(&self.0, cmd, args).unwrap_or_else(|e| panic!("{cmd}: {e}"))
    }
    fn no(&self, cmd: &str, args: Value) -> String {
        run(&self.0, cmd, args).expect_err(cmd)
    }
}

fn reference(name: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../prism-sem-engine/tests/reference").join(name)
}

/// A folder of its own for each test.
fn folder(test: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("prism-sem-{test}-{}", std::process::id()));
    std::fs::create_dir_all(&d).unwrap();
    d
}

const MEDIATION: &str = "# measurement\nvisual =~ w1 + w2 + w3\nverbal =~ w4 + w5 + w6\nspeed =~ w7 + w8 + w9\n\nverbal ~ a*visual   # first path\nspeed ~ b*verbal + c*visual\nindirect := a*b\n";

fn with_model() -> App {
    let app = App::new();
    app.go("open_data", json!({ "path": reference("factors.csv") }));
    let v = app.go("set_text", json!({ "id": 1, "text": MEDIATION }));
    assert_eq!(v["model"]["diagram"]["nodes"].as_array().unwrap().len(), 12);
    app
}

fn problems(check: &Value) -> Vec<String> {
    check["items"].as_array().unwrap().iter().filter(|i| i["state"] == "problem").map(|i| i["text"].as_str().unwrap().to_string()).collect()
}

fn kinds(v: &Value) -> Vec<(String, String)> {
    let mut k: Vec<(String, String)> = v["model"]["diagram"]["nodes"].as_array().unwrap().iter().map(|n| (n["name"].as_str().unwrap().into(), n["kind"].as_str().unwrap().into())).collect();
    k.sort();
    k
}

#[test]
fn a_model_is_drawn_checked_and_estimated() {
    let app = App::new();
    assert!(problems(&app.go("check", json!({ "id": 1 }))).iter().any(|p| p.contains("Open data")));
    let v = app.go("open_data", json!({ "path": reference("factors.csv") }));
    assert_eq!(v["state"]["data"]["kind"], "cases");
    // Drawn with nothing typed: a latent variable, its indicators, one after another.
    app.go("place", json!({ "id": 1, "name": "visual", "kind": "latent", "at": [200.0, 100.0] }));
    app.go("place", json!({ "id": 1, "name": "w1", "kind": "observed" }));
    assert!(app.no("place", json!({ "id": 1, "name": "w1", "kind": "observed" })).contains("already"));
    assert!(app.no("place", json!({ "id": 1, "name": "w2", "kind": "latent" })).contains("variable in the data"));
    assert!(problems(&app.go("check", json!({ "id": 1 }))).iter().any(|p| p.contains("no indicators")));
    for w in ["w1", "w2", "w3"] {
        app.go("edit", json!({ "id": 1, "edit": { "do": "add", "from": "visual", "to": w, "kind": "loading" } }));
    }
    let v = app.go("model", json!({ "id": 1 }));
    assert_eq!(v["model"]["text"], "visual =~ w1 + w2 + w3");
    // What was placed stays where it was put.
    let visual = v["model"]["diagram"]["nodes"].as_array().unwrap().iter().find(|n| n["name"] == "visual").unwrap().clone();
    assert_eq!((visual["x"].as_f64(), visual["y"].as_f64()), (Some(200.0), Some(100.0)));
    let c = app.go("check", json!({ "id": 1 }));
    assert_eq!(c["ready"], true, "{c}");
    assert!(c.to_string().contains("6 known values, 6 to estimate (df = 0)"), "{c}");
    let v = app.go("estimate", json!({ "id": 1 }));
    assert_eq!(v["model"]["status"], "current");
    let r = app.go("result", json!({ "id": 1 }));
    assert!(r["svg"].as_str().unwrap().contains(">visual<"));
    assert!(r["paragraph"].as_str().unwrap().contains("confirmatory factor analysis"));
}

#[test]
fn results_go_out_of_date_and_come_back() {
    let app = with_model();
    let status = |v: Value| v["model"]["status"].as_str().unwrap().to_string();
    assert_eq!(status(app.go("estimate", json!({ "id": 1 }))), "current");
    // A comment changes nothing that was estimated.
    let commented = format!("{MEDIATION}# a note\n");
    assert_eq!(status(app.go("set_text", json!({ "id": 1, "text": commented }))), "current");
    let v = app.go("edit", json!({ "id": 1, "edit": { "do": "remove", "from": "visual", "to": "speed", "kind": "regression" } }));
    assert!(v["model"]["text"].as_str().unwrap().contains("speed ~ b*verbal\n"), "{}", v["model"]["text"]);
    assert!(v["model"]["text"].as_str().unwrap().contains("# first path"));
    assert_eq!(status(v), "stale");
    assert_eq!(status(app.go("undo", json!({ "id": 1 }))), "current");
    assert_eq!(status(app.go("redo", json!({ "id": 1 }))), "stale");
    app.go("undo", json!({ "id": 1 }));
    // The data: a missing-value code makes them out of date, taking it away again makes them current.
    app.go("set_missing", json!({ "codes": [99.0] }));
    assert_eq!(status(app.go("model", json!({ "id": 1 }))), "stale");
    app.go("set_missing", json!({ "codes": [] }));
    assert_eq!(status(app.go("model", json!({ "id": 1 }))), "current");
    let options = json!({ "estimator": "mlr", "monte_carlo": 5000 });
    assert_eq!(status(app.go("set_options", json!({ "id": 1, "options": options }))), "stale");
}

#[test]
fn a_mistake_keeps_the_last_diagram() {
    let app = with_model();
    let v = app.go("set_text", json!({ "id": 1, "text": format!("{MEDIATION}verbal ~ + ~ x\n") }));
    assert_eq!(v["model"]["diagram"]["nodes"].as_array().unwrap().len(), 12);
    assert_eq!(v["model"]["mistake"]["line"], 9);
    assert!(problems(&app.go("check", json!({ "id": 1 }))).iter().any(|p| p.contains("line 9")));
    assert!(app.no("edit", json!({ "id": 1, "edit": { "do": "remove_variable", "name": "w1" } })).contains("mistake"));
    // An emptied syntax is an empty diagram.
    let v = app.go("set_text", json!({ "id": 1, "text": "# nothing yet\n" }));
    assert_eq!((v["model"]["mistake"].clone(), v["model"]["diagram"]["nodes"].as_array().unwrap().len()), (Value::Null, 0));
}

#[test]
fn variables_outlive_their_arrows() {
    let app = App::new();
    app.go("open_data", json!({ "path": reference("factors.csv") }));
    app.go("set_text", json!({ "id": 1, "text": "f =~ w1\nw9 ~ f" }));
    let v = app.go("edit", json!({ "id": 1, "edit": { "do": "remove", "from": "f", "to": "w1", "kind": "loading" } }));
    let pair = |a: &str, b: &str| (a.to_string(), b.to_string());
    assert_eq!(kinds(&v), [pair("f", "latent"), pair("w1", "observed"), pair("w9", "observed")]);
    let c = app.go("check", json!({ "id": 1 }));
    assert!(problems(&c).iter().any(|p| p.contains("f has no indicators")), "{c}");
    assert!(c.to_string().contains("w1 has no arrows"), "{c}");
    let v = app.go("edit", json!({ "id": 1, "edit": { "do": "remove_variable", "name": "f" } }));
    assert_eq!(kinds(&v), [pair("w1", "observed"), pair("w9", "observed")]);
    app.go("undo", json!({ "id": 1 }));
    let v = app.go("edit", json!({ "id": 1, "edit": { "do": "rename", "name": "f", "new": "skill" } }));
    assert_eq!(kinds(&v), [pair("skill", "latent"), pair("w1", "observed"), pair("w9", "observed")]);
    assert_eq!(v["model"]["text"], "w9 ~ skill");
}

#[test]
fn a_project_keeps_data_models_and_results() {
    let app = with_model();
    app.go("estimate", json!({ "id": 1 }));
    app.go("move", json!({ "id": 1, "places": { "visual": [321.0, 123.0], "nobody": [1.0, 1.0] } }));
    let v = app.go("copy_model", json!({ "id": 1 }));
    assert_eq!((v["model"]["id"].as_u64(), v["model"]["name"].as_str(), v["model"]["status"].as_str()), (Some(2), Some("Model 1 copy"), Some("current")));
    app.go("rename_model", json!({ "id": 2, "name": "No direct effect" }));
    assert!(app.no("rename_model", json!({ "id": 2, "name": "model 1" })).contains("already"));
    app.go("edit", json!({ "id": 2, "edit": { "do": "remove", "from": "visual", "to": "speed", "kind": "regression" } }));
    let dir = folder("project");
    assert!(app.no("save_project", json!({})).contains("Choose where"));
    let v = app.go("save_project", json!({ "path": dir.join("reading") }));
    assert_eq!((v["state"]["name"].as_str(), v["state"]["dirty"].as_bool()), (Some("reading"), Some(false)));

    let other = App::new();
    let v = other.go("open_project", json!({ "path": dir.join("reading.psem") }));
    let models: Vec<(&str, &str)> = v["state"]["models"].as_array().unwrap().iter().map(|m| (m["name"].as_str().unwrap(), m["status"].as_str().unwrap())).collect();
    assert_eq!(models, [("Model 1", "current"), ("No direct effect", "none")]);
    assert_eq!(v["state"]["dirty"], false);
    let at = |v: &Value| v["model"]["diagram"]["nodes"].as_array().unwrap().iter().find(|n| n["name"] == "visual").map(|n| (n["x"].as_f64().unwrap(), n["y"].as_f64().unwrap()));
    assert_eq!(at(&v), Some((321.0, 123.0)));
    assert!(other.go("result", json!({ "id": 1 }))["paragraph"].as_str().unwrap().contains("χ²(24)"));

    // Comparing needs both, and tests their difference.
    other.go("estimate", json!({ "id": 2 }));
    let c = other.go("compare", json!({ "ids": [1, 2] }));
    assert_eq!(c["tables"][1]["rows"].as_array().unwrap().len(), 1);

    // Damaged and newer files say so.
    std::fs::write(dir.join("bad.psem"), b"PK not a project").unwrap();
    assert!(other.no("open_project", json!({ "path": dir.join("bad.psem") })).contains("damaged"));
    std::fs::remove_dir_all(dir).ok();
}

#[test]
fn a_published_matrix_is_enough() {
    let app = App::new();
    let matrix = "1\n.45 1\n.38 .52 1";
    assert!(app.no("open_matrix", json!({ "names": "stress, sleep", "matrix": matrix, "n": 200 })).contains("2 names for 3"));
    assert!(app.no("open_matrix", json!({ "matrix": matrix, "sds": "1 2 x", "n": 200 })).contains("\"x\""));
    let v = app.go("open_matrix", json!({ "names": "stress sleep mood", "matrix": matrix, "sds": "2.1, 1.4, 3", "n": 200 }));
    assert_eq!((v["state"]["data"]["kind"].as_str(), v["state"]["data"]["cases"].as_u64()), (Some("matrix"), Some(200)));
    app.go("set_text", json!({ "id": 1, "text": "sleep ~ stress\nmood ~ sleep" }));
    let c = app.go("check", json!({ "id": 1 }));
    assert_eq!(c["ready"], true, "{c}");
    app.go("set_options", json!({ "id": 1, "options": { "estimator": "mlr" } }));
    assert!(problems(&app.go("check", json!({ "id": 1 })))[0].contains("cases themselves"));
    app.go("undo", json!({ "id": 1 }));
    let v = app.go("estimate", json!({ "id": 1 }));
    assert_eq!(v["model"]["status"], "current");
}

#[test]
fn problems_are_named_before_estimation() {
    let app = App::new();
    app.go("open_data", json!({ "path": reference("factors_missing.csv") }));
    let say = |text: &str| {
        app.go("set_text", json!({ "id": 1, "text": text }));
        app.go("check", json!({ "id": 1 }))
    };
    assert!(problems(&say("f =~ w1 + w2 + zz"))[0].contains("zz is not in the data"));
    assert!(problems(&say("f =~ NA*w1 + w2 + w3"))[0].contains("no scale"));
    assert!(problems(&say("f =~ w1 + w2"))[0].contains("not identified"));
    let c = say("f =~ w1 + w2 + w3 + w4");
    assert!(c["ready"] == true && c.to_string().contains("missing values and will be left out"), "{c}");
    app.go("set_options", json!({ "id": 1, "options": { "missing": "fiml" } }));
    assert!(!app.go("check", json!({ "id": 1 })).to_string().contains("left out"));
    assert!(app.no("result", json!({ "id": 1 })).contains("not been estimated"));
}

#[test]
fn exports_are_what_they_say() {
    let app = with_model();
    app.go("estimate", json!({ "id": 1 }));
    let dir = folder("exports");
    for (ext, start) in [("svg", &b"<svg"[..]), ("png", b"\x89PNG"), ("pdf", b"%PDF")] {
        let path = dir.join(format!("d.{ext}"));
        app.go("export_diagram", json!({ "id": 1, "path": path }));
        assert!(std::fs::read(&path).unwrap().starts_with(start), "{ext}");
    }
    assert!(app.no("export_diagram", json!({ "id": 1, "path": dir.join("d.bmp") })).contains(".svg"));
    app.go("export_report", json!({ "ids": [1], "path": dir.join("r.docx"), "tables": ["fit", "regressions"], "paragraph": true, "diagram": true, "checks": true, "method": true, "date": "December 26, 2026" }));
    let mut zip = zip::ZipArchive::new(std::fs::File::open(dir.join("r.docx")).unwrap()).unwrap();
    let mut body = String::new();
    std::io::Read::read_to_string(&mut zip.by_name("word/document.xml").unwrap(), &mut body).unwrap();
    assert!(body.contains("Table 2") && !body.contains("Table 3") && body.contains("Figure 1") && body.contains("December 26, 2026"));
    assert!(zip.by_name("word/media/figure1.png").is_ok());
    assert!(body.contains("Structural equation modeling report") && !body.contains("Untitled"));
    let c = app.go("copy", json!({ "ids": [1], "tables": ["regressions"], "paragraph": true }));
    assert!(c["html"].as_str().unwrap().contains("<b>Table 1</b>") && c["text"].as_str().unwrap().contains("verbal ~ visual\t"));
    std::fs::remove_dir_all(dir).ok();
}

#[test]
fn unsaved_work_is_offered_again() {
    let dir = folder("recovery");
    let app = App(Mutex::new(Session::with_recovery(dir.clone())));
    assert_eq!(app.go("autosave", json!({}))["saved"], false);
    app.go("set_text", json!({ "id": 1, "text": "y ~ x" }));
    assert_eq!(app.go("autosave", json!({}))["saved"], true);
    assert_eq!(app.go("autosave", json!({}))["saved"], false);
    // This window's own copy is not offered to it.
    assert_eq!(app.go("recovery_list", json!({})), json!([]));
    // As if another window had crashed an hour ago.
    let own = std::process::id().to_string();
    std::fs::rename(dir.join(format!("recovery-{own}.psem")), dir.join("recovery-7.psem")).unwrap();
    std::fs::remove_file(dir.join(format!("recovery-{own}.json"))).unwrap();
    std::fs::write(dir.join("recovery-7.json"), json!({ "instance": "7", "name": "Lost", "path": null, "saved_at": 1, "heartbeat": 1 }).to_string()).unwrap();
    let next = App(Mutex::new(Session::with_recovery(dir.clone())));
    assert_eq!(next.go("recovery_list", json!({}))[0]["name"], "Lost");
    let v = next.go("recover", json!({ "id": "7" }));
    assert_eq!((v["model"]["text"].as_str(), v["state"]["dirty"].as_bool()), (Some("y ~ x"), Some(true)));
    assert_eq!(next.go("recovery_list", json!({})), json!([]));
    std::fs::remove_dir_all(dir).ok();
}

#[test]
fn work_that_is_not_wanted_leaves_no_copy() {
    let dir = folder("discard");
    let app = App(Mutex::new(Session::with_recovery(dir.clone())));
    app.go("set_text", json!({ "id": 1, "text": "y ~ x" }));
    assert_eq!(app.go("autosave", json!({}))["saved"], true);
    app.go("discard_changes", json!({}));
    // The program saves a last copy on its way out, which must not bring it back.
    assert_eq!(app.go("autosave", json!({}))["saved"], false);
    assert_eq!(std::fs::read_dir(&dir).unwrap().count(), 0);
    std::fs::remove_dir_all(dir).ok();
}

/// Every example opens unsaved, is ready to estimate, and gives the χ² and df that lavaan 0.7-4 gives for it.
#[test]
fn the_examples_open_and_agree_with_lavaan() {
    let app = App::new();
    let known = [("work_support", vec![(35.629, 32.0), (36.222, 33.0)]), ("team_talk", vec![(69.804, 51.0), (649.304, 54.0)]), ("reading_growth", vec![(1.496, 5.0), (1.838, 7.0)]), ("course_climate", vec![(24.508, 48.0), (5.966, 18.0), (17.087, 24.0)]), ("class_grades", vec![])];
    let list = app.go("examples", Value::Null);
    assert_eq!(list.as_array().unwrap().iter().map(|e| e["id"].as_str().unwrap()).collect::<Vec<_>>(), known.iter().map(|k| k.0).collect::<Vec<_>>());
    for (id, fits) in known {
        let v = app.go("open_example", json!({ "id": id, "models": true }));
        assert_eq!((&v["state"]["dirty"], &v["state"]["path"]), (&json!(false), &Value::Null));
        for (k, m) in v["state"]["models"].as_array().unwrap().iter().enumerate() {
            assert_eq!(app.go("check", json!({ "id": m["id"] }))["ready"], true, "{id}");
            app.go("estimate", json!({ "id": m["id"] }));
            let r = app.go("result", json!({ "id": m["id"] }));
            assert_eq!(r["bundle"]["status"]["state"], "ok", "{id}: {}", r["bundle"]["status"]);
            let f = &r["bundle"]["fields"];
            if let Some((chisq, df)) = fits.get(k) {
                assert!((f["fit.chisq"].as_f64().unwrap() - chisq).abs() < 0.002, "{id}: {}", f["fit.chisq"]);
                assert_eq!(f["fit.df"].as_f64(), Some(*df));
            }
        }
        // To draw it yourself: the same data and an empty model.
        let v = app.go("open_example", json!({ "id": id, "models": false }));
        assert_eq!(v["model"]["text"], "");
        assert!(!v["state"]["data"].is_null());
    }
}

#[test]
fn impossible_correlations_are_pointed_out() {
    let app = App::new();
    let model = "f =~ a + b\ng =~ c + d";
    let said = |matrix: &str| {
        app.go("open_matrix", json!({ "names": "a b c d", "matrix": matrix, "n": 300 }));
        app.go("set_text", json!({ "id": 1, "text": model }));
        app.go("estimate", json!({ "id": 1 }));
        let r = app.go("result", json!({ "id": 1 }));
        r["bundle"]["diagnostics"].as_array().unwrap().iter().find(|d| d["id"] == "impossible").map(|d| d["message"].as_str().unwrap().to_string())
    };
    assert_eq!(said("1\n.6 1\n.3 .3 1\n.3 .3 .6 1"), None);
    let message = said("1\n.4 1\n.6 .6 1\n.6 .6 .4 1").expect("a factor correlation of 1.5");
    assert!(message.contains("f and g is beyond 1"), "{message}");
}

fn status(v: &Value) -> &str {
    v["model"]["status"].as_str().unwrap()
}

fn options(v: &Value, change: Value) -> Value {
    let mut o = v["model"]["options"].clone();
    o.as_object_mut().unwrap().extend(change.as_object().unwrap().clone());
    o
}

const TOPICS: &str = "belonging =~ bel1 + bel2 + bel3\nclarity =~ cla1 + cla2 + cla3\ninterest =~ int1 + int2 + int3\n";

#[test]
fn ordinal_variables_are_marked_and_used() {
    let app = App::new();
    app.go("open_example", json!({ "id": "course_climate", "models": false }));
    let v = app.go("set_text", json!({ "id": 1, "text": TOPICS }));
    let of = |v: &Value, n: &str| v["state"]["data"]["variables"].as_array().unwrap().iter().find(|x| x["name"] == n).unwrap().clone();
    assert_eq!((of(&v, "bel1")["ordinal"].clone(), of(&v, "bel1")["categories"].clone()), (json!(true), json!(5)));
    assert_eq!((of(&v, "id")["ordinal"].clone(), of(&v, "id")["categories"].clone()), (json!(false), Value::Null));
    assert_eq!(of(&v, "format")["categories"], 2);
    assert_eq!(status(&app.go("estimate", json!({ "id": 1 }))), "current");
    let r = app.go("result", json!({ "id": 1 }));
    assert!(r["method"].as_str().unwrap().contains("WLSMV"), "{}", r["method"]);
    assert!(r["bundle"]["tables"].as_array().unwrap().iter().any(|t| t["id"] == "thresholds"));
    // Taking one mark away changes the results that are wanted; one outside the model wouldn't.
    let marks: Vec<String> = ["bel1", "bel2", "bel3", "cla1", "cla2", "cla3", "int1", "int2"].map(String::from).to_vec();
    app.go("set_ordinal", json!({ "variables": marks }));
    let v = app.go("model", json!({ "id": 1 }));
    assert_eq!(status(&v), "stale");
    assert!(app.no("set_ordinal", json!({ "variables": ["id"] })).contains("2 to 20"));
    app.go("set_ordinal", json!({ "variables": [] }));
    assert!(problems(&app.go("check", json!({ "id": 1 }))).iter().any(|p| p.contains("marked as ordinal")));
    assert!(app.no("estimate", json!({ "id": 1 })).contains("marked as ordinal"));
    // Marked, but estimated as continuous: said, not refused, and the marks have no bearing on the results.
    app.go("set_ordinal", json!({ "variables": marks }));
    app.go("set_options", json!({ "id": 1, "options": options(&v, json!({ "estimator": "mlr" })) }));
    let c = app.go("check", json!({ "id": 1 }));
    assert_eq!(c["ready"], true);
    assert!(c.to_string().contains("treated as continuous"), "{c}");
    app.go("estimate", json!({ "id": 1 }));
    app.go("set_ordinal", json!({ "variables": [] }));
    assert_eq!(status(&app.go("model", json!({ "id": 1 }))), "current");
    // The marks are saved with the project.
    app.go("set_ordinal", json!({ "variables": ["bel1", "cla2"] }));
    let path = folder("ordinal").join("a.psem");
    app.go("save_project", json!({ "path": path }));
    let v = app.go("open_project", json!({ "path": path }));
    assert_eq!((of(&v, "cla2")["ordinal"].clone(), of(&v, "cla1")["ordinal"].clone()), (json!(true), json!(false)));
}

#[test]
fn groups_are_compared_and_invariance_is_tested() {
    let app = App::new();
    app.go("open_example", json!({ "id": "course_climate", "models": true }));
    let v = app.go("estimate", json!({ "id": 1 }));
    let r = app.go("result", json!({ "id": 1 }));
    assert_eq!(r["groups"], json!(["In person", "Online"]));
    let other = app.go("result", json!({ "id": 1, "group": 1 }));
    assert_ne!(r["svg"], other["svg"]);
    assert!(other["alt"].as_str().unwrap().contains("group Online"));
    assert!(r["paragraph"].as_str().unwrap().contains("2 groups at once"), "{}", r["paragraph"]);
    // What is left free matters only when something is held equal.
    assert_eq!(status(&app.go("set_options", json!({ "id": 1, "options": options(&v, json!({ "group_partial": ["bel3 ~1"] })) }))), "current");
    assert_eq!(app.go("invariance", json!({ "id": 1 })), Value::Null);
    app.go("set_options", json!({ "id": 1, "options": options(&v, json!({ "group_partial": [] })) }));
    app.go("test_invariance", json!({ "id": 1 }));
    let i = app.go("invariance", json!({ "id": 1 }));
    assert_eq!(i["status"], "current");
    let f = &i["bundle"]["fields"];
    assert_eq!((f["steps"].as_f64(), f["step.1.id"].as_str()), (Some(5.0), Some("configural")));
    // The item that was made to differ is the one found, and freeing it is a new test.
    assert_eq!((f["step.4.id"].as_str(), f["step.4.verdict"].as_str()), (Some("scalar"), Some("fails")));
    let first = (1..60).find(|k| f[&format!("release.scalar.{k}.new")] == 1.0).unwrap();
    assert_eq!(f[&format!("release.scalar.{first}.name")], "bel3 ~1");
    app.go("set_options", json!({ "id": 1, "options": options(&v, json!({ "group_partial": ["bel3 ~1"] })) }));
    assert_eq!(app.go("invariance", json!({ "id": 1 }))["status"], "stale");
    app.go("test_invariance", json!({ "id": 1 }));
    let i = app.go("invariance", json!({ "id": 1 }));
    assert_eq!(i["bundle"]["fields"]["step.4.verdict"], "holds");
    assert!(i["bundle"]["fields"]["lmean.belonging.Online.est"].as_f64().unwrap() < -0.1);
    assert!(i["paragraph"].as_str().unwrap().contains("partial invariance"));
    // A report of both.
    let dir = folder("groups");
    app.go("export_report", json!({ "path": dir.join("r.docx"), "ids": [1], "diagram": true, "paragraph": true, "invariance": ["paragraph", "invariance", "latent_means"] }));
    let c = app.go("copy", json!({ "ids": [1], "tables": [], "invariance": ["invariance"] }));
    assert!(c["text"].as_str().unwrap().starts_with("Table 1\nMeasurement invariance"), "{}", c["text"]);
    // And it comes back with the project.
    app.go("save_project", json!({ "path": dir.join("g.psem") }));
    app.go("open_project", json!({ "path": dir.join("g.psem") }));
    assert_eq!(app.go("invariance", json!({ "id": 1 }))["status"], "current");
    // Without groups there is nothing to test, and the variable that makes them can't be modeled.
    app.go("set_options", json!({ "id": 1, "options": options(&v, json!({ "group": null })) }));
    assert!(app.no("test_invariance", json!({ "id": 1 })).contains("groups"));
    app.go("set_options", json!({ "id": 1, "options": options(&v, json!({ "group": "id" })) }));
    assert!(problems(&app.go("check", json!({ "id": 1 }))).iter().any(|p| p.contains("can't make groups")));
}

#[test]
fn models_are_built_from_a_few_choices() {
    let app = App::new();
    app.go("open_example", json!({ "id": "course_climate", "models": false }));
    let factors = json!([{ "name": "belonging", "items": ["bel1", "bel2", "bel3"] }, { "name": "clarity", "items": ["cla1", "cla2", "cla3"] }, { "name": "interest", "items": ["int1", "int2", "int3"] }]);
    let mut df = Vec::new();
    for kind in ["factors", "bifactor", "higher_order"] {
        let v = app.go("build", json!({ "id": 1, "name": kind, "builder": { "kind": kind, "general": "climate", "factors": factors } }));
        let id = v["model"]["id"].clone();
        assert_eq!(app.go("check", json!({ "id": id }))["ready"], true, "{kind}");
        app.go("estimate", json!({ "id": id }));
        let r = app.go("result", json!({ "id": id }));
        assert_eq!(r["bundle"]["status"]["state"], "ok", "{}", r["bundle"]["status"]);
        df.push(r["bundle"]["fields"]["fit.df"].as_f64().unwrap());
    }
    assert_eq!(df, [24.0, 18.0, 24.0]);
    // As the example has them, so the two can't drift apart.
    let built: Vec<Value> = [2, 3, 4].iter().map(|id| app.go("model", json!({ "id": id }))["model"]["text"].clone()).collect();
    let app2 = App::new();
    app2.go("open_example", json!({ "id": "course_climate", "models": true }));
    for (k, b) in built.iter().enumerate() {
        assert_eq!(&app2.go("model", json!({ "id": k + 1 }))["model"]["text"], b);
    }
    // Two items for a factor: their loadings are held equal where they must be.
    let two = json!([{ "name": "a", "items": ["bel1", "bel2"] }, { "name": "b", "items": ["cla1", "cla2"] }, { "name": "c", "items": ["int1", "int2", "int3"] }]);
    let v = app.go("build", json!({ "id": 1, "builder": { "kind": "bifactor", "general": "g", "factors": two } }));
    assert_eq!(v["model"]["id"], 1);
    assert!(v["model"]["text"].as_str().unwrap().contains("a =~ l_a*bel1 + l_a*bel2\n"));
    let mut same = two.clone();
    same[0]["items"][0] = json!("cla1");
    assert!(app.no("build", json!({ "id": 1, "builder": { "kind": "factors", "factors": same } })).contains("two factors"));

    app.go("open_example", json!({ "id": "reading_growth", "models": false }));
    let at = |t: [f64; 4]| json!((0..4).map(|k| json!({ "variable": format!("read{}", k + 1), "time": t[k] })).collect::<Vec<_>>());
    let mut df = Vec::new();
    for (shape, equal) in [("linear", false), ("quadratic", false), ("free", false), ("linear", true)] {
        let v = app.go("build", json!({ "id": 1, "builder": { "kind": "growth", "occasions": at([0.0, 1.0, 2.0, 3.5]), "shape": shape, "equal_residuals": equal, "predictors": ["books"] } }));
        assert_eq!(v["model"]["options"]["growth"], true);
        app.go("estimate", json!({ "id": 1 }));
        let r = app.go("result", json!({ "id": 1 }));
        assert_eq!(r["bundle"]["status"]["state"], "ok", "{}", r["bundle"]["status"]);
        df.push(r["bundle"]["fields"]["fit.df"].as_f64().unwrap());
    }
    assert_eq!(df, [7.0, 2.0, 5.0, 10.0]);
    assert!(app.no("build", json!({ "id": 1, "builder": { "kind": "growth", "occasions": at([0.0, 1.0, 1.0, 3.0]), "shape": "linear" } })).contains("in order"));
}

#[test]
fn two_windows_do_not_undo_each_others_work() {
    let dir = folder("windows");
    let window = || App(Mutex::new(Session::with_recovery(dir.join("own"))));
    let path = dir.join("p.psem");
    let (a, b) = (window(), window());
    a.go("save_project", json!({ "path": path }));
    assert_eq!(a.go("open_elsewhere", json!({ "path": path })), false);
    assert_eq!(b.go("open_elsewhere", json!({ "path": path })), true);
    b.go("open_project", json!({ "path": path }));
    b.go("set_text", json!({ "id": 1, "text": "y ~ x" }));
    b.go("save_project", json!({}));
    assert_eq!(b.go("changed_on_disk", json!({})), false);
    // The first window doesn't know of it, so it may not write over it unasked.
    a.go("set_text", json!({ "id": 1, "text": "y ~ z" }));
    assert_eq!(a.go("changed_on_disk", json!({})), true);
    assert!(a.no("save_project", json!({})).contains("not saved"));
    assert!(a.no("save_project", json!({ "path": path })).contains("not saved"));
    let c = window();
    assert_eq!(c.go("open_project", json!({ "path": path }))["model"]["text"], "y ~ x");
    c.go("new_project", json!({}));
    // Under another name both are kept, and the project is still open in the second window.
    a.go("save_project", json!({ "path": dir.join("q.psem") }));
    assert_eq!(a.go("open_elsewhere", json!({ "path": path })), true);
    b.go("discard_changes", json!({}));
    assert_eq!(a.go("open_elsewhere", json!({ "path": path })), false);
    // Replacing it takes a yes, and then it is this window's own again.
    std::fs::write(dir.join("q.psem"), "something else").unwrap();
    a.go("save_project", json!({ "replace": true }));
    a.go("save_project", json!({}));
    drop((a, b, c));
    assert_eq!(std::fs::read_dir(dir.join("own")).unwrap().count(), 0);
    std::fs::remove_dir_all(dir).ok();
}

#[test]
fn recovered_work_does_not_replace_a_file_saved_since() {
    let dir = folder("recovered");
    let (own, path) = (dir.join("own"), dir.join("p.psem"));
    let app = App(Mutex::new(Session::with_recovery(own.clone())));
    app.go("save_project", json!({ "path": path }));
    app.go("set_text", json!({ "id": 1, "text": "y ~ x" }));
    app.go("autosave", json!({}));
    let me = std::process::id();
    let note: Value = serde_json::from_slice(&std::fs::read(own.join(format!("recovery-{me}.json"))).unwrap()).unwrap();
    std::fs::rename(own.join(format!("recovery-{me}.psem")), own.join("recovery-7.psem")).unwrap();
    std::fs::write(own.join("recovery-7.json"), note.to_string()).unwrap();
    let other = App::new();
    other.go("save_project", json!({ "path": path, "replace": true }));
    other.go("set_text", json!({ "id": 1, "text": "y ~ z" }));
    other.go("save_project", json!({}));
    let next = App(Mutex::new(Session::with_recovery(own)));
    next.go("recover", json!({ "id": "7" }));
    assert_eq!(next.go("changed_on_disk", json!({})), true);
    std::fs::remove_dir_all(dir).ok();
}

#[test]
fn a_name_in_other_capitals_is_not_in_the_data() {
    let app = with_model();
    app.go("set_text", json!({ "id": 1, "text": "visual =~ w1 + W2 + w3 + z9" }));
    assert_eq!(problems(&app.go("check", json!({ "id": 1 })))[0], "W2 and z9 are not in the data. Capital letters count: the data have w2");
}

#[test]
fn a_workbook_says_which_sheets_it_has_before_it_is_opened() {
    let dir = folder("sheets");
    let write = |name: &str, sheets: &[(&str, &str)]| {
        use std::io::Write;
        let path = dir.join(name);
        let mut zip = zip::ZipWriter::new(std::fs::File::create(&path).unwrap());
        let mut part = |name: &str, body: String| {
            zip.start_file(name, zip::write::SimpleFileOptions::default()).unwrap();
            zip.write_all(body.as_bytes()).unwrap();
        };
        let (main, rel) = ("http://schemas.openxmlformats.org/spreadsheetml/2006/main", "http://schemas.openxmlformats.org/officeDocument/2006/relationships");
        let each = |f: &dyn Fn(usize, &str) -> String| sheets.iter().enumerate().map(|(k, (n, _))| f(k + 1, n)).collect::<String>();
        part("[Content_Types].xml", "<Types xmlns=\"http://schemas.openxmlformats.org/package/2006/content-types\"/>".into());
        part("_rels/.rels", format!("<Relationships xmlns=\"http://schemas.openxmlformats.org/package/2006/relationships\"><Relationship Id=\"r1\" Type=\"{rel}/officeDocument\" Target=\"xl/workbook.xml\"/></Relationships>"));
        part("xl/workbook.xml", format!("<workbook xmlns=\"{main}\" xmlns:r=\"{rel}\"><sheets>{}</sheets></workbook>", each(&|k, n| format!("<sheet name=\"{n}\" sheetId=\"{k}\" r:id=\"r{k}\"/>"))));
        part("xl/_rels/workbook.xml.rels", format!("<Relationships xmlns=\"http://schemas.openxmlformats.org/package/2006/relationships\">{}</Relationships>", each(&|k, _| format!("<Relationship Id=\"r{k}\" Type=\"{rel}/worksheet\" Target=\"worksheets/sheet{k}.xml\"/>"))));
        for (k, (_, column)) in sheets.iter().enumerate() {
            let rows = if column.is_empty() { String::new() } else { format!("<row r=\"1\"><c r=\"A1\" t=\"inlineStr\"><is><t>{column}</t></is></c></row><row r=\"2\"><c r=\"A2\"><v>1</v></c></row><row r=\"3\"><c r=\"A3\"><v>2</v></c></row>") };
            part(&format!("xl/worksheets/sheet{}.xml", k + 1), format!("<worksheet xmlns=\"{main}\"><sheetData>{rows}</sheetData></worksheet>"));
        }
        zip.finish().unwrap();
        path
    };
    let app = with_model();
    let two = write("two.xlsx", &[("Wave 1", "a"), ("Wave 2", "b")]);
    assert_eq!(app.go("sheets", json!({ "path": two })), json!(["Wave 1", "Wave 2"]));
    // Asking changes nothing.
    assert_eq!(app.go("state", json!({}))["state"]["data"]["source"], "factors.csv");
    let v = app.go("open_data", json!({ "path": two, "sheet": "Wave 2" }));
    assert_eq!((v["state"]["data"]["sheet"].as_str(), v["state"]["data"]["variables"][0]["name"].as_str()), (Some("Wave 2"), Some("b")));
    // Undo goes back to what was there, not to a sheet that was never chosen.
    assert_eq!(app.go("undo_data", json!({}))["state"]["data"]["source"], "factors.csv");
    assert_eq!(app.go("sheets", json!({ "path": write("cover.xlsx", &[("Cover", ""), ("Data 1", "b")]) })), json!(["Cover", "Data 1"]));
    assert_eq!(app.go("sheets", json!({ "path": write("one.xlsx", &[("Only", "a")]) })), json!([]));
    assert_eq!(app.go("sheets", json!({ "path": reference("factors.csv") })), json!([]));
    std::fs::remove_dir_all(dir).ok();
}

#[test]
fn replaced_data_can_be_brought_back() {
    let app = with_model();
    app.go("estimate", json!({ "id": 1 }));
    let v = app.go("open_data", json!({ "path": reference("growth.csv") }));
    assert_eq!((status(&v), v["state"]["can_undo_data"].as_bool()), ("stale", Some(true)));
    let v = app.go("undo_data", json!({}));
    assert_eq!((status(&v), v["state"]["data"]["source"].as_str()), ("current", Some("factors.csv")));
    assert_eq!((v["state"]["can_undo_data"].as_bool(), v["state"]["can_redo_data"].as_bool()), (Some(false), Some(true)));
    assert_eq!(app.go("redo_data", json!({}))["state"]["data"]["source"], "growth.csv");
    app.go("undo_data", json!({}));
    app.go("set_missing", json!({ "variables": ["w1"], "codes": [1.0] }));
    let v = app.go("undo_data", json!({}));
    assert_eq!((status(&v), v["state"]["can_redo_data"].as_bool()), ("current", Some(true)));
    // Nothing is carried into another project.
    assert_eq!(app.go("new_project", json!({}))["state"]["can_redo_data"], false);
}

#[test]
fn a_changed_copy_has_no_results_of_its_own() {
    let app = with_model();
    app.go("estimate", json!({ "id": 1 }));
    let v = app.go("copy_model", json!({ "id": 1 }));
    assert_eq!((v["model"]["id"].as_u64(), v["model"]["status"].as_str()), (Some(2), Some("current")));
    let v = app.go("set_text", json!({ "id": 2, "text": "visual =~ w1 + w2 + w3" }));
    assert_eq!(v["model"]["status"], "none");
    assert!(app.no("result", json!({ "id": 2 })).contains("not been estimated"));
    assert_eq!(app.go("undo", json!({ "id": 2 }))["model"]["status"], "current");
    app.go("set_text", json!({ "id": 2, "text": "visual =~ w1 + w2 + w3" }));
    app.go("estimate", json!({ "id": 2 }));
    assert_eq!(app.go("set_text", json!({ "id": 2, "text": "verbal =~ w4 + w5 + w6" }))["model"]["status"], "stale");
}

#[test]
fn verdicts_notes_and_tables_say_what_is_so() {
    let app = App::new();
    let v = app.go("open_example", json!({ "id": "course_climate", "models": true }));
    app.go("estimate", json!({ "id": 1 }));
    app.go("estimate", json!({ "id": 2 }));
    // The same variables and cases, one model by group and one not.
    let c = app.go("compare", json!({ "ids": [1, 2] }));
    let note = c["tables"][0]["footnotes"][0].as_str().unwrap();
    assert!(note.contains("fitted to the groups") && !note.contains("variables"), "{note}");
    app.go("test_invariance", json!({ "id": 1 }));
    let i = app.go("invariance", json!({ "id": 1 }));
    assert_eq!(i["bundle"]["fields"]["step.5.verdict"], "unclear");
    let p = i["paragraph"].as_str().unwrap();
    assert!(p.contains("scalar invariance was rejected") && p.contains("strict invariance was left unclear"), "{p}");
    app.go("set_options", json!({ "id": 1, "options": options(&v, json!({ "group_partial": ["bel3 ~1"] })) }));
    app.go("test_invariance", json!({ "id": 1 }));
    let i = app.go("invariance", json!({ "id": 1 }));
    let rows = i["bundle"]["tables"][0]["rows"].as_array().unwrap();
    assert_eq!(rows[2][0], "Metric (equal thresholds and loadings)");
    assert_eq!(rows[3][0], "Scalar (equal thresholds, loadings and intercepts, except the intercept of bel3)");
    assert!(i["paragraph"].as_str().unwrap().contains("with the intercept of bel3 left free"));
    assert!(!i.to_string().replace("\"bel3 ~1\"", "").contains("Left free in every group (partial invariance): bel3 ~1"));
    // Values pasted into Word stay on one line.
    let html = app.go("copy", json!({ "ids": [2], "tables": ["loadings"] }))["html"].as_str().unwrap().to_string();
    assert!(html.contains("<\u{a0}.001".replace('<', "&lt;").as_str()) && html.contains("\u{a0}=~\u{a0}bel1") && !html.contains("&lt; .001"), "{html}");
    // The loadings of a growth model are fixed at more than 1.
    app.go("open_example", json!({ "id": "reading_growth", "models": false }));
    let at: Vec<Value> = (0..4).map(|k| json!({ "variable": format!("read{}", k + 1), "time": k })).collect();
    app.go("build", json!({ "id": 1, "builder": { "kind": "growth", "occasions": at, "shape": "linear" } }));
    app.go("estimate", json!({ "id": 1 }));
    let r = app.go("result", json!({ "id": 1 }));
    let loadings = r["bundle"]["tables"].as_array().unwrap().iter().find(|t| t["id"] == "loadings").unwrap();
    assert!(loadings["footnotes"][0].as_str().unwrap().contains("fixed at the values shown"), "{loadings}");
}
