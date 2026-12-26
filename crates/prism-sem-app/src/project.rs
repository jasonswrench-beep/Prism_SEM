//! A project: the data, every model drawn for them, and each model's results, kept in one `.psem` file.
//!
//! The file is a zip of two parts. `project.json` holds the models, their diagram positions, settings and results;
//! `data.json` holds the data. Both are plain JSON, so a project can be read without Prism SEM.

use std::collections::BTreeMap;
use std::io::{Cursor, Write};
use std::path::Path;
use std::sync::Arc;

use prism_sem_engine::analysis::sem::matrix::MatrixData;
use prism_sem_engine::limits;
use prism_sem_engine::model::{Column, NumericCell};
use prism_sem_engine::Dataset;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

use crate::models::Model;

pub const EXTENSION: &str = "psem";
/// Raised when an older Prism SEM could not read what a newer one writes.
const FORMAT: u32 = 1;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "lowercase")]
pub enum Data {
    Cases { dataset: Dataset },
    Matrix { matrix: MatrixData },
}

/// Where the data came from, and what to say about how they were read.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Source {
    pub name: String,
    #[serde(default)]
    pub sheet: Option<String>,
    #[serde(default)]
    pub notes: Vec<String>,
}

/// The data with what is worked out from them once, when they change.
#[derive(Debug, Clone)]
pub struct Loaded {
    pub data: Arc<Data>,
    pub source: Source,
    /// Tells data apart by content, so results are out of date only when the values they came from have changed.
    pub fingerprint: String,
    /// The number of missing values of each variable.
    missing: Vec<usize>,
}

/// FNV-1a: the same on every computer and in every version, which the standard library's hash is not.
fn fingerprint(bytes: &[u8]) -> String {
    let h = bytes.iter().fold(0xcbf2_9ce4_8422_2325_u64, |h, b| (h ^ u64::from(*b)).wrapping_mul(0x0100_0000_01b3));
    format!("{h:016x}")
}

impl Loaded {
    pub fn new(data: Data, source: Source) -> Result<Self, String> {
        let bytes = serde_json::to_vec(&data).map_err(|e| e.to_string())?;
        let missing = match &data {
            Data::Cases { dataset } => dataset
                .variables
                .iter()
                .zip(dataset.columns.iter())
                .map(|(v, c)| match c {
                    Column::Numeric(_) => dataset.numeric_cells(&v.name).map_or(0, |cells| cells.iter().filter(|c| !matches!(c, NumericCell::Value(_))).count()),
                    Column::Text(t) => t.iter().filter(|x| x.as_ref().is_none_or(|x| x.trim().is_empty())).count(),
                })
                .collect(),
            Data::Matrix { .. } => Vec::new(),
        };
        Ok(Loaded { fingerprint: fingerprint(&bytes), data: Arc::new(data), source, missing })
    }

    /// The variables a model may use.
    pub fn numeric(&self) -> Vec<String> {
        match &*self.data {
            Data::Cases { dataset } => dataset.variables.iter().zip(dataset.columns.iter()).filter(|(_, c)| matches!(c, Column::Numeric(_))).map(|(v, _)| v.name.clone()).collect(),
            Data::Matrix { matrix } => matrix.variables.clone(),
        }
    }

    pub fn has(&self, name: &str) -> bool {
        match &*self.data {
            Data::Cases { dataset } => dataset.find(name).is_some(),
            Data::Matrix { matrix } => matrix.variables.iter().any(|v| v == name),
        }
    }

    pub fn summary(&self) -> Value {
        let common = json!({ "source": self.source.name, "sheet": self.source.sheet, "notes": self.source.notes });
        let mut v = match &*self.data {
            Data::Cases { dataset } => {
                let variables: Vec<Value> = dataset
                    .variables
                    .iter()
                    .zip(dataset.columns.iter())
                    .zip(&self.missing)
                    .map(|((v, c), m)| json!({ "name": v.name, "label": v.label, "numeric": matches!(c, Column::Numeric(_)), "missing_values": v.missing_values, "missing": m }))
                    .collect();
                json!({ "kind": "cases", "cases": dataset.n_rows(), "variables": variables })
            }
            Data::Matrix { matrix } => json!({
                "kind": "matrix",
                "cases": matrix.n,
                "variables": matrix.variables.iter().map(|n| json!({ "name": n, "label": "", "numeric": true, "missing_values": [], "missing": 0 })).collect::<Vec<_>>(),
                "matrix": matrix.matrix, "sds": matrix.sds, "means": matrix.means,
            }),
        };
        if let (Some(v), Value::Object(c)) = (v.as_object_mut(), common) {
            v.extend(c);
        }
        v
    }

    /// Rows `start..start + count` as text, for the grid.
    pub fn page(&self, start: usize, count: usize) -> Vec<Vec<String>> {
        let Data::Cases { dataset } = &*self.data else { return Vec::new() };
        (start..dataset.n_rows().min(start + count.min(1000)))
            .map(|r| {
                dataset
                    .variables
                    .iter()
                    .zip(dataset.columns.iter())
                    .map(|(v, c)| match c {
                        Column::Numeric(x) => x[r].map(|x| v.number_text(x)).unwrap_or_default(),
                        Column::Text(t) => t[r].clone().unwrap_or_default(),
                    })
                    .collect()
            })
            .collect()
    }
}

#[derive(Debug, Clone)]
pub struct Project {
    pub data: Option<Loaded>,
    pub models: Vec<Model>,
}

impl Default for Project {
    /// A new project starts with one empty model, so there is always something to draw on.
    fn default() -> Self {
        Project { data: None, models: vec![Model::new(1, "Model 1")] }
    }
}

#[derive(Serialize, Deserialize)]
struct Manifest {
    format: u32,
    program: String,
    #[serde(default)]
    source: Option<Source>,
    models: Vec<Model>,
}

#[derive(Deserialize)]
struct Version {
    format: u32,
}

impl Project {
    pub fn next_id(&self) -> u32 {
        self.models.iter().map(|m| m.id).max().unwrap_or(0) + 1
    }

    /// `name`, or `name 2`, `name 3`, ... when a model already has it.
    pub fn free_name(&self, name: &str) -> String {
        let taken = |n: &str| self.models.iter().any(|m| m.name.eq_ignore_ascii_case(n));
        if !taken(name) {
            return name.to_string();
        }
        (2..).map(|k| format!("{name} {k}")).find(|n| !taken(n)).expect("an unused number")
    }

    pub fn to_bytes(&self) -> Result<Vec<u8>, String> {
        let manifest = Manifest { format: FORMAT, program: format!("Prism SEM {}", env!("CARGO_PKG_VERSION")), source: self.data.as_ref().map(|d| d.source.clone()), models: self.models.clone() };
        let mut zip = zip::ZipWriter::new(Cursor::new(Vec::new()));
        let options = zip::write::SimpleFileOptions::default().compression_method(zip::CompressionMethod::Deflated);
        let err = |e: &dyn std::fmt::Display| format!("The project could not be written: {e}");
        zip.start_file("project.json", options).map_err(|e| err(&e))?;
        zip.write_all(&serde_json::to_vec(&manifest).map_err(|e| err(&e))?).map_err(|e| err(&e))?;
        if let Some(d) = &self.data {
            zip.start_file("data.json", options).map_err(|e| err(&e))?;
            zip.write_all(&serde_json::to_vec(&*d.data).map_err(|e| err(&e))?).map_err(|e| err(&e))?;
        }
        Ok(zip.finish().map_err(|e| err(&e))?.into_inner())
    }

    pub fn from_bytes(bytes: &[u8]) -> Result<Self, String> {
        let not = "This is not a Prism SEM project, or the file is damaged.";
        limits::check_zip(bytes, "This project").map_err(|e| e.to_string())?;
        let mut zip = zip::ZipArchive::new(Cursor::new(bytes)).map_err(|_| not.to_string())?;
        let mut part = |name: &str| -> Result<Option<Vec<u8>>, String> {
            match zip.by_name(name) {
                Ok(f) => limits::read_capped(f, "This project").map(Some).map_err(|e| e.to_string()),
                Err(zip::result::ZipError::FileNotFound) => Ok(None),
                Err(_) => Err(not.into()),
            }
        };
        let manifest = part("project.json")?.ok_or(not)?;
        let version: Version = serde_json::from_slice(&manifest).map_err(|_| not.to_string())?;
        if version.format > FORMAT {
            return Err("This project was saved by a newer version of Prism SEM. Update Prism SEM to open it.".into());
        }
        let manifest: Manifest = serde_json::from_slice(&manifest).map_err(|_| not.to_string())?;
        let data = match part("data.json")? {
            Some(b) => {
                let data: Data = serde_json::from_slice(&b).map_err(|_| "The data in this project can't be read. The file may be damaged.".to_string())?;
                match &data {
                    Data::Cases { dataset } => dataset.check().map_err(|e| e.to_string())?,
                    Data::Matrix { matrix } => matrix.covariance().map(|_| ()).map_err(|e| e.to_string())?,
                }
                Some(Loaded::new(data, manifest.source.unwrap_or_default())?)
            }
            None => None,
        };
        let mut p = Project { data, models: Vec::new() };
        for mut m in manifest.models {
            if p.models.iter().any(|x| x.id == m.id) {
                m.id = p.next_id();
            }
            m.refresh();
            p.models.push(m);
        }
        if p.models.is_empty() {
            p.models = Project::default().models;
        }
        Ok(p)
    }
}

/// Writes beside the file and then renames, so a crash or a full disk never leaves half a file in place of a good one.
pub fn write_atomic(path: &Path, bytes: &[u8]) -> Result<(), String> {
    let mut temp = path.as_os_str().to_owned();
    temp.push(".tmp");
    let done = std::fs::write(&temp, bytes).and_then(|()| std::fs::rename(&temp, path));
    done.map_err(|e| {
        let _ = std::fs::remove_file(&temp);
        format!("The file could not be saved: {e}")
    })
}

pub type Layout = BTreeMap<String, [f64; 2]>;
