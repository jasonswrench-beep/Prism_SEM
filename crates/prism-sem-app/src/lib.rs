//! The command layer of Prism SEM: everything the window asks for.
//!
//! The window sends a command by name with JSON arguments to [`run`]. The desktop program and the development server
//! both call it, so what is tested in a browser is what ships. An error is a sentence that can be shown as it is.
//!
//! Estimation, the checks before it and the data check work on a copy of what they need, with the session unlocked, so
//! the window can be used meanwhile.

mod builders;
mod files;
pub mod figures;
pub mod models;
pub mod project;
mod recovery;
pub mod report;
mod teaching;

use std::path::{Path, PathBuf};
use std::sync::Mutex;

use prism_sem_engine::analysis::sem::diagram::NodeKind;
use prism_sem_engine::analysis::sem::edit::Edit;
use prism_sem_engine::analysis::sem::{self, compare, matrix};
use prism_sem_engine::analysis::screening;
use prism_sem_engine::import::{self, TextOptions};
use prism_sem_engine::{job, templates};
use serde::de::DeserializeOwned;
use serde::Deserialize;
use serde_json::{json, Value};

use builders::Builder;
use files::Held;
use models::{Model, Options, Stored};
use project::{Data, Layout, Loaded, Project, Source, EXTENSION};
use recovery::Recovery;

type Answer = Result<Value, String>;

#[derive(Default)]
pub struct Session {
    project: Project,
    path: Option<PathBuf>,
    /// What was in the project's file when it was last read or written here.
    disk: Option<String>,
    /// Says to other windows that the project is open in this one.
    held: Option<Held>,
    /// The data before each change to them, and those that were undone.
    data_undo: Vec<Loaded>,
    data_redo: Vec<Loaded>,
    dirty: bool,
    /// Counts changes, so the recovery copy is written only when there is something new.
    edits: u64,
    recovery: Option<Recovery>,
}

fn parse<T: DeserializeOwned>(args: Value) -> Result<T, String> {
    serde_json::from_value(if args.is_null() { json!({}) } else { args }).map_err(|e| format!("The program asked for something it can't do: {e}"))
}

#[derive(Deserialize)]
struct Id {
    id: u32,
}

#[derive(Deserialize)]
struct PathArg {
    path: PathBuf,
}

/// Work that runs with the session unlocked.
enum Work {
    Estimate(Box<Model>, Loaded),
    Check(Box<Model>, Option<Loaded>),
    Screen(Vec<String>, Loaded),
    Invariance(Box<Model>, Loaded),
}

/// Runs one command.
pub fn run(session: &Mutex<Session>, command: &str, args: Value) -> Answer {
    let lock = || session.lock().unwrap_or_else(|e| e.into_inner());
    match command {
        "progress" => return Ok(json!(job::running())),
        "cancel" => return Ok(json!({ "cancelled": job::cancel(None) })),
        _ => {}
    }
    let caught = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        let Some(work) = lock().work(command, args.clone())? else { return lock().handle(command, args) };
        match work {
            Work::Check(m, d) => Ok(models::check(&m, d.as_ref())),
            Work::Screen(variables, d) => {
                let Data::Cases { dataset } = &*d.data else { return Err("A matrix has no cases to check.".into()) };
                screening::run(dataset, &variables).map(|s| json!(s)).map_err(|e| e.to_string())
            }
            Work::Estimate(m, d) => {
                let result = estimate(&m, &d)?;
                let mut s = lock();
                // The model may have been deleted while it was being estimated.
                let Some(k) = s.project.models.iter().position(|x| x.id == m.id) else { return Err("The model was deleted.".into()) };
                s.project.models[k].result = Some(result);
                s.changed();
                s.answer(m.id)
            }
            Work::Invariance(m, d) => {
                let result = invariance(&m, &d)?;
                let mut s = lock();
                let Some(k) = s.project.models.iter().position(|x| x.id == m.id) else { return Err("The model was deleted.".into()) };
                s.project.models[k].invariance = Some(result);
                s.changed();
                s.answer(m.id)
            }
        }
    }));
    caught.unwrap_or_else(|_| Err("Something went wrong inside Prism SEM, and that command was not carried out. Your project is as it was.".into()))
}

fn estimate(m: &Model, d: &Loaded) -> Result<Stored, String> {
    let job = job::begin(&format!("Estimating {}", m.name));
    let spec = m.spec(d)?;
    let bundle = match &*d.data {
        Data::Cases { dataset } => sem::run(dataset, &spec),
        Data::Matrix { matrix } => matrix::run(matrix, &spec),
    };
    if job.cancelled() {
        return Err("Estimation was stopped.".into());
    }
    let mut bundle = bundle.map_err(|e| e.to_string())?;
    // The diagram is drawn when it is shown, with the variables where they are then.
    bundle.charts.clear();
    Ok(Stored { text: m.text.clone(), options: m.options.clone(), data: d.fingerprint.clone(), ordered: m.ordered(d), borrowed: false, bundle })
}

fn invariance(m: &Model, d: &Loaded) -> Result<Stored, String> {
    let Data::Cases { dataset } = &*d.data else { return Err("Groups can be compared only with the cases, not with a matrix.".into()) };
    let job = job::begin(&format!("Testing invariance of {}", m.name));
    let bundle = sem::invariance::run(dataset, &m.invariance_spec(d)?);
    if job.cancelled() {
        return Err("The test was stopped.".into());
    }
    Ok(Stored { text: m.text.clone(), options: m.options.clone(), data: d.fingerprint.clone(), ordered: m.ordered(d), borrowed: false, bundle: bundle.map_err(|e| e.to_string())? })
}

impl Session {
    /// A session that keeps a copy of unsaved work in `dir`.
    pub fn with_recovery(dir: PathBuf) -> Self {
        Session { recovery: Some(Recovery::new(dir)), ..Self::default() }
    }

    fn changed(&mut self) {
        self.dirty = true;
        self.edits += 1;
    }

    fn replace(&mut self, project: Project, path: Option<PathBuf>) {
        self.clear_recovery();
        self.project = project;
        self.disk = path.as_deref().and_then(files::on_disk);
        self.path = path;
        self.hold();
        self.data_undo.clear();
        self.data_redo.clear();
        self.dirty = false;
        self.edits += 1;
    }

    /// Lets go of the last project's file, and says that this one's is open here.
    fn hold(&mut self) {
        self.held = None;
        self.held = self.recovery.as_ref().zip(self.path.as_ref()).and_then(|(r, p)| files::hold(&r.dir, p));
    }

    /// Whether another window has this project open.
    fn open_elsewhere(&mut self, path: &Path) -> bool {
        // This window's own share doesn't count.
        self.held = None;
        let answer = self.recovery.as_ref().is_some_and(|r| files::is_held(&r.dir, path));
        self.hold();
        answer
    }

    /// Whether saving to `path` would write over something saved there since this project was read or written. A file
    /// that is gone, or another one that the person chose to replace, is not that.
    fn changed_on_disk(&self, path: &Path) -> bool {
        let own = self.path.as_ref().is_some_and(|p| files::same_file(p, path));
        own && files::on_disk(path).is_some_and(|now| self.disk.as_ref().is_some_and(|then| *then != now))
    }

    /// Keeps the data as they are now, to go back to.
    fn remember_data(&mut self) {
        const STEPS: usize = 5;
        const CELLS: usize = 20_000_000;
        self.data_redo.clear();
        self.data_undo.extend(self.project.data.clone());
        while self.data_undo.len() > STEPS || (self.data_undo.len() > 1 && self.data_undo.iter().map(Loaded::cells).sum::<usize>() > CELLS) {
            self.data_undo.remove(0);
        }
    }

    fn name(&self) -> String {
        self.path.as_ref().and_then(|p| p.file_stem()).map_or_else(|| "Untitled project".into(), |s| s.to_string_lossy().into_owned())
    }

    fn model(&mut self, id: u32) -> Result<&mut Model, String> {
        self.project.models.iter_mut().find(|m| m.id == id).ok_or_else(|| "That model is no longer in the project.".into())
    }

    fn state(&self) -> Value {
        let data = self.project.data.as_ref();
        json!({
            "name": self.name(), "path": self.path, "dirty": self.dirty, "data": data.map(Loaded::summary),
            "can_undo_data": !self.data_undo.is_empty(), "can_redo_data": !self.data_redo.is_empty(),
            "models": self.project.models.iter().map(|m| json!({ "id": m.id, "name": m.name, "status": m.status(data), "empty": m.is_empty() })).collect::<Vec<_>>(),
        })
    }

    /// The project and one of its models, which is what the window shows after a change.
    fn answer(&self, id: u32) -> Answer {
        let m = self.project.models.iter().find(|m| m.id == id).or(self.project.models.first());
        Ok(json!({ "state": self.state(), "model": m.map(|m| m.view(self.project.data.as_ref())) }))
    }

    fn work(&self, command: &str, args: Value) -> Result<Option<Work>, String> {
        let one = |args: Value| -> Result<Box<Model>, String> {
            let a: Id = parse(args)?;
            Ok(Box::new(self.project.models.iter().find(|m| m.id == a.id).ok_or("That model is no longer in the project.")?.clone()))
        };
        let data = || self.project.data.clone().ok_or_else(|| "Open data or enter a matrix first.".to_string());
        Ok(match command {
            "check" => Some(Work::Check(one(args)?, self.project.data.clone())),
            "estimate" => Some(Work::Estimate(one(args)?, data()?)),
            "test_invariance" => Some(Work::Invariance(one(args)?, data()?)),
            "screen" => {
                #[derive(Deserialize)]
                struct A {
                    variables: Vec<String>,
                }
                let a: A = parse(args)?;
                Some(Work::Screen(a.variables, data()?))
            }
            _ => None,
        })
    }

    fn handle(&mut self, command: &str, args: Value) -> Answer {
        match command {
            "state" => return self.answer(0),
            "autosave" => return self.autosave(),
            // The window is closing and the person chose not to save, so no copy is kept either.
            "discard_changes" => {
                self.dirty = false;
                self.clear_recovery();
                self.held = None;
                return Ok(Value::Null);
            }
            "recovery_list" => return Ok(json!(self.recovery_list())),
            "recover" | "discard_recovery" => {
                #[derive(Deserialize)]
                struct A {
                    id: String,
                }
                let a: A = parse(args)?;
                self.recover(&a.id, command == "recover")?;
                return self.answer(0);
            }
            "new_project" => {
                self.replace(Project::default(), None);
                return self.answer(0);
            }
            "examples" => return Ok(teaching::list()),
            "open_example" => {
                #[derive(Deserialize)]
                struct A {
                    id: String,
                    models: bool,
                }
                let a: A = parse(args)?;
                self.replace(teaching::open(&a.id, a.models)?, None);
                return self.answer(0);
            }
            "open_project" => {
                let a: PathArg = parse(args)?;
                let bytes = std::fs::read(&a.path).map_err(|e| format!("The project could not be opened: {e}"))?;
                let p = Project::from_bytes(&bytes)?;
                self.replace(p, Some(a.path));
                self.disk = Some(project::fingerprint(&bytes));
                return self.answer(0);
            }
            "open_elsewhere" => {
                let a: PathArg = parse(args)?;
                return Ok(json!(self.open_elsewhere(&a.path)));
            }
            "changed_on_disk" | "save_project" => {
                #[derive(Deserialize)]
                struct A {
                    path: Option<PathBuf>,
                    /// Write over what another window or program saved there meanwhile.
                    #[serde(default)]
                    replace: bool,
                }
                let a: A = parse(args)?;
                let mut path = a.path.or_else(|| self.path.clone()).ok_or("Choose where to save the project.")?;
                if !path.extension().is_some_and(|e| e.eq_ignore_ascii_case(EXTENSION)) {
                    let mut p = path.into_os_string();
                    p.push(format!(".{EXTENSION}"));
                    path = p.into();
                }
                let changed = self.changed_on_disk(&path);
                if command == "changed_on_disk" {
                    return Ok(json!(changed));
                }
                if changed && !a.replace {
                    return Err("The project was not saved: its file was changed by another window or program after it was opened here. Use Save as to keep both.".into());
                }
                let bytes = self.project.to_bytes()?;
                project::write_atomic(&path, &bytes)?;
                self.disk = Some(project::fingerprint(&bytes));
                let moved = self.path.as_ref() != Some(&path);
                self.path = Some(path);
                if moved || self.held.is_none() {
                    self.hold();
                }
                self.dirty = false;
                self.clear_recovery();
                return self.answer(0);
            }
            _ => {}
        }
        if let Some(a) = self.data_command(command, &args)? {
            return Ok(a);
        }
        if let Some(a) = self.model_command(command, &args)? {
            return Ok(a);
        }
        self.result_command(command, args)
    }

    fn set_data(&mut self, data: Data, mut source: Source) -> Result<(), String> {
        // The same file read again keeps what was marked as ordinal, where the variables are still there.
        if let (None, Some(old)) = (&source.ordinal, self.project.data.as_ref().filter(|d| d.source.name == source.name)) {
            source.ordinal.clone_from(&old.source.ordinal);
        }
        let new = Loaded::new(data, source)?;
        self.remember_data();
        self.project.data = Some(new);
        self.changed();
        Ok(())
    }

    fn data_command(&mut self, command: &str, args: &Value) -> Result<Option<Value>, String> {
        let args = args.clone();
        Ok(Some(match command {
            "open_data" => {
                #[derive(Deserialize)]
                struct A {
                    path: PathBuf,
                    sheet: Option<String>,
                    options: Option<TextOptions>,
                }
                let a: A = parse(args)?;
                let (file, stem) = names(&a.path);
                if a.path.extension().is_some_and(|e| e.eq_ignore_ascii_case(EXTENSION)) {
                    return Err("That is a Prism SEM project. Use Open project.".into());
                }
                let bytes = std::fs::read(&a.path).map_err(|e| format!("The file could not be opened: {e}"))?;
                let (ds, r) = import::read_bytes_with(&file, &stem, &bytes, a.sheet.as_deref(), a.options.as_ref()).map_err(|e| e.to_string())?;
                if ds.n_rows() == 0 {
                    return Err("The file has no cases in it.".into());
                }
                let mut notes = r.notes.clone();
                notes.extend(r.renamed.iter().map(|(a, b)| format!("{a} is called {b} here, because names use letters, digits and _.")));
                if r.short_rows + r.long_rows > 0 {
                    notes.push(format!("{} rows have more or fewer values than there are names. Check that the file was read as you expect.", r.short_rows + r.long_rows));
                }
                self.set_data(Data::Cases { dataset: ds }, Source { name: file, sheet: r.sheet, notes, ordinal: None })?;
                self.answer(0)?
            }
            // The sheets to choose from before a workbook is opened, the one to suggest first. None when there is no choice.
            "sheets" => {
                #[derive(Deserialize)]
                struct A {
                    path: PathBuf,
                }
                let a: A = parse(args)?;
                if !a.path.extension().is_some_and(|e| e.eq_ignore_ascii_case("xlsx") || e.eq_ignore_ascii_case("xlsm")) {
                    return Ok(Some(json!([])));
                }
                let (file, stem) = names(&a.path);
                let bytes = std::fs::read(&a.path).map_err(|e| format!("The file could not be opened: {e}"))?;
                let sheets: Vec<String> = match import::read_bytes_with(&file, &stem, &bytes, None, None) {
                    Ok((_, r)) => r.sheet.into_iter().chain(r.other_sheets).collect(),
                    // The first sheet holds no data, and another may.
                    Err(_) => prism_sem_engine::xlsx::sheet_names(&bytes).map_err(|e| e.to_string())?.into_iter().map(|(n, _)| n).collect(),
                };
                json!(if sheets.len() > 1 { sheets } else { Vec::new() })
            }
            "preview_data" => {
                #[derive(Deserialize)]
                struct A {
                    path: PathBuf,
                    #[serde(default)]
                    options: TextOptions,
                }
                let a: A = parse(args)?;
                let bytes = std::fs::read(&a.path).map_err(|e| format!("The file could not be opened: {e}"))?;
                json!(import::preview_text(&names(&a.path).0, &bytes, &a.options).map_err(|e| e.to_string())?)
            }
            "open_matrix" => {
                #[derive(Deserialize)]
                struct A {
                    names: Option<String>,
                    matrix: String,
                    sds: Option<String>,
                    means: Option<String>,
                    n: usize,
                }
                let a: A = parse(args)?;
                let (mut variables, m) = matrix::parse(&a.matrix).map_err(|e| e.to_string())?;
                let words = |s: &str| s.split([' ', ',', ';', '\t', '\n', '\r']).filter(|w| !w.is_empty()).map(str::to_string).collect::<Vec<_>>();
                if let Some(given) = a.names.map(|s| words(&s)).filter(|v| !v.is_empty()) {
                    if given.len() != m.len() {
                        return Err(format!("There are {} names for {} variables.", given.len(), m.len()));
                    }
                    variables = given;
                }
                let numbers = |s: Option<String>, what: &str| -> Result<Option<Vec<f64>>, String> {
                    let v = words(&s.unwrap_or_default());
                    if v.is_empty() {
                        return Ok(None);
                    }
                    v.iter().map(|w| w.parse::<f64>().map_err(|_| format!("\"{w}\" among the {what} is not a number."))).collect::<Result<Vec<_>, _>>().map(Some)
                };
                let data = matrix::MatrixData { sds: numbers(a.sds, "standard deviations")?, means: numbers(a.means, "means")?, variables, matrix: m, n: a.n };
                data.covariance().map_err(|e| e.to_string())?;
                self.set_data(Data::Matrix { matrix: data }, Source { name: "Entered matrix".into(), ..Source::default() })?;
                self.answer(0)?
            }
            "data_page" => {
                #[derive(Deserialize)]
                struct A {
                    start: usize,
                    count: usize,
                }
                let a: A = parse(args)?;
                json!(self.project.data.as_ref().map(|d| d.page(a.start, a.count)).unwrap_or_default())
            }
            "set_ordinal" => {
                #[derive(Deserialize)]
                struct A {
                    variables: Vec<String>,
                }
                let a: A = parse(args)?;
                let mut d = self.project.data.clone().ok_or("Open data first.")?;
                d.set_ordinal(&a.variables)?;
                self.remember_data();
                self.project.data = Some(d);
                self.changed();
                self.answer(0)?
            }
            "undo_data" | "redo_data" => {
                let (from, to) = if command == "undo_data" { (&mut self.data_undo, &mut self.data_redo) } else { (&mut self.data_redo, &mut self.data_undo) };
                if let Some(d) = from.pop() {
                    to.extend(self.project.data.replace(d));
                    self.changed();
                }
                self.answer(0)?
            }
            "set_missing" => {
                #[derive(Deserialize)]
                struct A {
                    /// Every numeric variable when left out.
                    variables: Option<Vec<String>>,
                    codes: Vec<f64>,
                }
                let a: A = parse(args)?;
                let d = self.project.data.clone().ok_or("Open data first.")?;
                let Data::Cases { dataset } = &*d.data else { return Err("A matrix has no missing values.".into()) };
                let mut ds = dataset.clone();
                for name in a.variables.unwrap_or_else(|| d.numeric()) {
                    ds.variable_mut(&name).map_err(|e| e.to_string())?.missing_values.clone_from(&a.codes);
                }
                self.set_data(Data::Cases { dataset: ds }, d.source)?;
                self.answer(0)?
            }
            _ => return Ok(None),
        }))
    }

    fn model_command(&mut self, command: &str, args: &Value) -> Result<Option<Value>, String> {
        let args = args.clone();
        // Commands about one model name it; the rest of the arguments depend on the command.
        let data = self.project.data.clone();
        let id = || parse::<Id>(args.clone()).map(|a| a.id);
        let id = match command {
            "model" => return self.answer(id()?).map(Some),
            "new_model" => {
                let id = self.project.next_id();
                let name = self.project.free_name(&format!("Model {}", self.project.models.len() + 1));
                self.project.models.push(Model::new(id, &name));
                id
            }
            "copy_model" => {
                let new = self.project.next_id();
                let m = self.model(id()?)?.clone();
                let name = self.project.free_name(&format!("{} copy", m.name));
                let at = self.project.models.iter().position(|x| x.id == m.id).map_or(0, |k| k + 1);
                self.project.models.insert(at, m.copy(new, &name));
                new
            }
            "delete_model" => {
                let gone = id()?;
                self.project.models.retain(|m| m.id != gone);
                if self.project.models.is_empty() {
                    self.project.models = Project::default().models;
                }
                self.project.models[0].id
            }
            "rename_model" => {
                #[derive(Deserialize)]
                struct A {
                    id: u32,
                    name: String,
                }
                let a: A = parse(args)?;
                let name = a.name.trim();
                if name.is_empty() {
                    return Err("Give the model a name.".into());
                }
                if self.project.models.iter().any(|m| m.id != a.id && m.name.eq_ignore_ascii_case(name)) {
                    return Err(format!("Another model is already called {name}."));
                }
                self.model(a.id)?.name = name.into();
                a.id
            }
            "set_text" => {
                #[derive(Deserialize)]
                struct A {
                    id: u32,
                    text: String,
                }
                let a: A = parse(args)?;
                self.model(a.id)?.set_text(&a.text);
                a.id
            }
            "edit" => {
                #[derive(Deserialize)]
                struct A {
                    id: u32,
                    edit: Edit,
                }
                let a: A = parse(args)?;
                self.model(a.id)?.edit(&a.edit, data.as_ref())?;
                a.id
            }
            "place" => {
                #[derive(Deserialize)]
                struct A {
                    id: u32,
                    name: String,
                    kind: NodeKind,
                    at: Option<[f64; 2]>,
                }
                let a: A = parse(args)?;
                self.model(a.id)?.place(a.name.trim(), a.kind, a.at, data.as_ref())?;
                a.id
            }
            "move" => {
                #[derive(Deserialize)]
                struct A {
                    id: u32,
                    places: Layout,
                }
                let a: A = parse(args)?;
                self.model(a.id)?.move_to(a.places);
                a.id
            }
            "auto_layout" => {
                let id = id()?;
                self.model(id)?.auto_layout();
                id
            }
            "set_options" => {
                #[derive(Deserialize)]
                struct A {
                    id: u32,
                    options: Options,
                }
                let a: A = parse(args)?;
                self.model(a.id)?.set_options(a.options);
                a.id
            }
            "build" => {
                #[derive(Deserialize)]
                struct A {
                    id: u32,
                    builder: Builder,
                    /// Makes a new model with this name, rather than writing over the chosen one.
                    name: Option<String>,
                }
                let a: A = parse(args)?;
                let mut options = self.model(a.id)?.options.clone();
                let text = builders::build(&a.builder, &mut options, data.as_ref())?;
                let id = match a.name {
                    Some(n) => {
                        let id = self.project.next_id();
                        let name = self.project.free_name(n.trim());
                        self.project.models.push(Model::new(id, &name));
                        id
                    }
                    None => a.id,
                };
                self.model(id)?.write(text, options);
                id
            }
            "undo" | "redo" => {
                let id = id()?;
                let m = self.model(id)?;
                if command == "undo" {
                    m.undo();
                } else {
                    m.redo();
                }
                id
            }
            _ => return Ok(None),
        };
        self.changed();
        self.answer(id).map(Some)
    }

    fn stored(&self, id: u32) -> Result<(&Model, &Stored), String> {
        let m = self.project.models.iter().find(|m| m.id == id).ok_or("That model is no longer in the project.")?;
        m.result.as_ref().filter(|_| m.status(self.project.data.as_ref()) != "none").map(|r| (m, r)).ok_or_else(|| format!("{} has not been estimated yet.", m.name))
    }

    fn compared(&self, ids: &[u32]) -> Result<prism_sem_engine::ResultBundle, String> {
        let mut chosen = Vec::new();
        for id in ids {
            let (m, r) = self.stored(*id)?;
            chosen.push((m.name.clone(), &r.bundle));
        }
        let dataset = self.project.data.as_ref().and_then(|d| if let Data::Cases { dataset } = &*d.data { Some(dataset) } else { None });
        compare::run(&chosen, dataset).map_err(|e| e.to_string())
    }

    fn result_command(&self, command: &str, args: Value) -> Answer {
        /// What goes to Word.
        #[derive(Deserialize)]
        struct Out {
            ids: Vec<u32>,
            tables: Option<Vec<String>>,
            #[serde(default)]
            paragraph: bool,
            #[serde(default)]
            diagram: bool,
            #[serde(default)]
            checks: bool,
            #[serde(default)]
            method: bool,
            /// The tables of the invariance test that are wanted, and "paragraph" for its paragraph.
            #[serde(default)]
            invariance: Vec<String>,
            /// Adds a comparison of the models.
            #[serde(default)]
            compare: bool,
            path: Option<PathBuf>,
            /// The date, as the window shows it.
            date: Option<String>,
        }
        let data = self.project.data.as_ref();
        match command {
            "result" => {
                #[derive(Deserialize)]
                struct A {
                    id: u32,
                    #[serde(default)]
                    unstandardized: bool,
                    /// The group whose diagram is wanted, counted from 0.
                    #[serde(default)]
                    group: usize,
                }
                let a: A = parse(args)?;
                let (m, r) = self.stored(a.id)?;
                let groups = figures::groups(&r.bundle);
                let f = figures::of(&r.text, &m.layout, &r.bundle, !a.unstandardized, groups.get(a.group).or(groups.first()).map(String::as_str))?;
                Ok(json!({
                    "groups": groups,
                    "id": m.id, "name": m.name, "status": m.status(data), "bundle": shown(&r.bundle), "paragraph": paragraph(&r.bundle),
                    "svg": f.svg, "alt": f.alt, "method": models::method(&r.options), "cases": report::cases_line(&r.bundle),
                }))
            }
            "invariance" => {
                let a: Id = parse(args)?;
                let m = self.project.models.iter().find(|m| m.id == a.id).ok_or("That model is no longer in the project.")?;
                Ok(m.invariance.as_ref().filter(|_| m.invariance_status(data) != "none").map_or(Value::Null, |r| json!({ "id": m.id, "status": m.invariance_status(data), "bundle": shown(&r.bundle), "paragraph": paragraph(&r.bundle), "method": models::method(&Options { group: None, bootstrap: 0, ..r.options.clone() }), "cases": report::cases_line(&r.bundle), "partial": r.options.group_partial })))
            }
            "compare" => {
                #[derive(Deserialize)]
                struct A {
                    ids: Vec<u32>,
                }
                let a: A = parse(args)?;
                Ok(shown(&self.compared(&a.ids)?))
            }
            "export_diagram" => {
                #[derive(Deserialize)]
                struct A {
                    id: u32,
                    path: PathBuf,
                    #[serde(default)]
                    unstandardized: bool,
                    #[serde(default)]
                    group: usize,
                }
                let a: A = parse(args)?;
                let (m, r) = self.stored(a.id)?;
                let f = figures::of(&r.text, &m.layout, &r.bundle, !a.unstandardized, figures::groups(&r.bundle).get(a.group).map(String::as_str))?;
                let bytes = match a.path.extension().map(|e| e.to_string_lossy().to_lowercase()).as_deref() {
                    Some("svg") => f.svg.into_bytes(),
                    // 300 dots to the inch, which journals ask for.
                    Some("png") => figures::png(&f.svg, 300.0 / 96.0)?,
                    Some("pdf") => figures::pdf(&f.svg)?,
                    _ => return Err("Save the diagram as .svg, .png or .pdf.".into()),
                };
                project::write_atomic(&a.path, &bytes)?;
                Ok(json!({ "path": a.path }))
            }
            "copy" | "export_report" => {
                let a: Out = parse(args)?;
                let word = command == "export_report";
                let together = if a.compare { Some(self.compared(&a.ids)?) } else { None };
                let mut items = Vec::new();
                for id in &a.ids {
                    let (m, r) = self.stored(*id)?;
                    let mut figures = Vec::new();
                    if a.diagram && word {
                        let groups = figures::groups(&r.bundle);
                        for g in if groups.is_empty() { vec![None] } else { groups.iter().map(|g| Some(g.as_str())).collect() } {
                            let f = figures::of(&r.text, &m.layout, &r.bundle, true, g)?;
                            let (w, h) = figures::size(&f.svg)?;
                            let title = format!("{}: Path Diagram With Standardized Estimates{}", m.name, g.map_or(String::new(), |g| format!(", {g}")));
                            figures.push(report::Figure { png: figures::png(&f.svg, 300.0 / 96.0)?, title, alt: f.alt, width: w.into(), height: h.into() });
                        }
                    }
                    items.push(report::Item { title: m.name.clone(), bundle: &r.bundle, paragraph: if a.paragraph { paragraph(&r.bundle) } else { None }, stale: m.status(data) != "current", figures, tables: a.tables.as_deref(), checks: a.checks, method: a.method });
                }
                for m in a.ids.iter().filter_map(|id| self.project.models.iter().find(|m| m.id == *id)).filter(|_| !a.invariance.is_empty()) {
                    let Some(r) = m.invariance.as_ref().filter(|_| m.invariance_status(data) != "none") else { continue };
                    let own = a.invariance.iter().any(|t| t == "paragraph");
                    items.push(report::Item { title: format!("{}: Measurement invariance", m.name), bundle: &r.bundle, paragraph: if own { paragraph(&r.bundle) } else { None }, stale: m.invariance_status(data) != "current", figures: Vec::new(), tables: Some(&a.invariance), checks: a.checks, method: a.method });
                }
                if let Some(c) = &together {
                    items.push(report::Item { title: "Model comparison".into(), bundle: c, paragraph: None, stale: false, figures: Vec::new(), tables: None, checks: a.checks, method: false });
                }
                if !word {
                    let (html, text) = report::clipboard(&items);
                    return Ok(json!({ "html": html, "text": text }));
                }
                let path = a.path.ok_or("Choose where to save the report.")?;
                let mut meta = data.map(|d| format!("Data: {} · ", d.source.name)).unwrap_or_default();
                meta += &a.date.map(|d| format!("{d} · ")).unwrap_or_default();
                meta += &format!("Prism SEM {}", env!("CARGO_PKG_VERSION"));
                // A project that was never saved has no name to put at the top.
                let title = if self.path.is_some() { self.name() } else { "Structural equation modeling report".into() };
                project::write_atomic(&path, &report::docx(&title, &meta, &items)?)?;
                Ok(json!({ "path": path }))
            }
            other => Err(format!("There is no command {other}.")),
        }
    }
}

fn paragraph(b: &prism_sem_engine::ResultBundle) -> Option<String> {
    b.is_ok().then(|| templates::paragraph(b)).flatten()
}

/// A result for the window, its cells written as the exports write them.
fn shown(b: &prism_sem_engine::ResultBundle) -> Value {
    let tables: Vec<Value> = b.tables.iter().map(|t| json!({ "id": t.id, "title": t.title, "columns": t.columns, "rows": t.rows.iter().map(|r| r.iter().map(report::cell_text).collect::<Vec<_>>()).collect::<Vec<_>>(), "footnotes": t.footnotes })).collect();
    json!({ "title": b.title, "status": b.status, "tables": tables, "diagnostics": b.diagnostics, "method_note": b.method_note, "fields": b.fields })
}

/// A path's file name, and the name without its extension.
fn names(p: &Path) -> (String, String) {
    let text = |s: Option<&std::ffi::OsStr>| s.map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
    (text(p.file_name()), text(p.file_stem()))
}
