//! The example projects: data made up for learning on, and models drawn for them. They open as new, unsaved projects.
//! `teaching/make_data.R` makes the data.

use prism_sem_engine::analysis::sem::matrix::{self, MatrixData};
use prism_sem_engine::analysis::sem::{Estimator, Missing};
use prism_sem_engine::import;
use serde_json::{json, Value};

use crate::models::{Model, Options};
use crate::project::{Data, Loaded, Project, Source};

struct Example {
    id: &'static str,
    title: &'static str,
    summary: &'static str,
    file: &'static str,
    data: &'static str,
    labels: &'static [(&'static str, &'static str)],
    models: &'static [(&'static str, &'static str)],
    options: fn(&mut Options),
}

const EXAMPLES: [Example; 4] = [
    Example {
        id: "work_support",
        title: "Work support, stress and burnout",
        summary: "Does support at work lower burnout by lowering stress? A mediation model with three latent variables, and two versions to compare. 350 cases.",
        file: "work_support.csv",
        data: include_str!("../teaching/work_support.csv"),
        labels: &[
            ("sup1", "My manager helps me when work is hard"),
            ("sup2", "I can count on my coworkers"),
            ("sup3", "I am told when I do good work"),
            ("sup4", "Someone at work listens to my problems"),
            ("str1", "I have too much to do"),
            ("str2", "I worry about work at home"),
            ("str3", "I feel rushed at work"),
            ("bur1", "I feel used up at the end of the day"),
            ("bur2", "I dread another day at work"),
            ("bur3", "I care less about my work than I did"),
        ],
        models: &[
            ("Partial mediation", "support =~ sup1 + sup2 + sup3 + sup4\nstress =~ str1 + str2 + str3\nburnout =~ bur1 + bur2 + bur3\n\nstress ~ a*support\nburnout ~ b*stress + c*support\n\nindirect := a*b\n"),
            ("Full mediation", "support =~ sup1 + sup2 + sup3 + sup4\nstress =~ str1 + str2 + str3\nburnout =~ bur1 + bur2 + bur3\n\nstress ~ a*support\nburnout ~ b*stress\n\nindirect := a*b\n"),
        ],
        options: |_| {},
    },
    Example {
        id: "team_talk",
        title: "A questionnaire on talk in teams",
        summary: "Do twelve items measure three things or one? A confirmatory factor analysis with skewed answers and some missing. 320 cases.",
        file: "team_talk.csv",
        data: include_str!("../teaching/team_talk.csv"),
        labels: &[
            ("open1", "We say what we think"),
            ("open2", "We share bad news early"),
            ("open3", "Anyone can raise a problem"),
            ("open4", "We admit mistakes"),
            ("lis1", "We let each other finish"),
            ("lis2", "We ask questions to understand"),
            ("lis3", "People pay attention when I talk"),
            ("lis4", "People pay attention when others talk"),
            ("con1", "Disagreements turn into arguments"),
            ("con2", "We avoid people we disagree with"),
            ("con3", "Old conflicts come up again"),
            ("con4", "Conflicts are left unsettled"),
        ],
        models: &[
            ("Three factors", "openness =~ open1 + open2 + open3 + open4\nlistening =~ lis1 + lis2 + lis3 + lis4\nconflict =~ con1 + con2 + con3 + con4\n"),
            ("One factor", "talk =~ open1 + open2 + open3 + open4 + lis1 + lis2 + lis3 + lis4 + con1 + con2 + con3 + con4\n"),
        ],
        options: |o| {
            o.estimator = Estimator::Mlr;
            o.missing = Missing::Fiml;
        },
    },
    Example {
        id: "reading_growth",
        title: "Reading over four terms",
        summary: "How fast do children's reading scores grow, and do books at home matter? A latent growth model. 240 cases.",
        file: "reading_growth.csv",
        data: include_str!("../teaching/reading_growth.csv"),
        labels: &[("books", "Children's books at home"), ("read1", "Reading score, term 1"), ("read2", "Reading score, term 2"), ("read3", "Reading score, term 3"), ("read4", "Reading score, term 4")],
        models: &[
            ("Straight-line growth", "start =~ 1*read1 + 1*read2 + 1*read3 + 1*read4\ngrowth =~ 0*read1 + 1*read2 + 2*read3 + 3*read4\n"),
            ("Books at home", "start =~ 1*read1 + 1*read2 + 1*read3 + 1*read4\ngrowth =~ 0*read1 + 1*read2 + 2*read3 + 3*read4\n\nstart ~ books\ngrowth ~ books\n"),
        ],
        options: |o| o.growth = true,
    },
    Example {
        id: "class_grades",
        title: "Grades, from a matrix",
        summary: "A path model from correlations and standard deviations alone, as an article might print them. 212 cases.",
        file: "class_grades.txt",
        data: include_str!("../teaching/class_grades.txt"),
        labels: &[],
        models: &[("Interest and hours", "interest ~ teaching\nhours ~ interest\ngrade ~ hours + interest\n")],
        options: |_| {},
    },
];

/// What there is to open.
pub fn list() -> Value {
    json!(EXAMPLES.iter().map(|e| json!({ "id": e.id, "title": e.title, "summary": e.summary, "models": e.models.iter().map(|m| m.0).collect::<Vec<_>>() })).collect::<Vec<_>>())
}

/// A new project with an example's data, and its models or one empty model to draw on.
pub fn open(id: &str, with_models: bool) -> Result<Project, String> {
    let e = EXAMPLES.iter().find(|e| e.id == id).ok_or("There is no such example.")?;
    let note = "These data were made up for learning. They describe no real people.".to_string();
    let data = if e.file.ends_with(".txt") { Data::Matrix { matrix: from_matrix(e.data)? } } else { from_csv(e)? };
    let loaded = Loaded::new(data, Source { name: e.file.into(), sheet: None, notes: vec![note] })?;
    let mut project = Project { data: Some(loaded), ..Project::default() };
    if with_models {
        project.models = e
            .models
            .iter()
            .zip(1..)
            .map(|((name, text), k)| {
                let mut m = Model::new(k, name);
                m.text = (*text).into();
                (e.options)(&mut m.options);
                m.refresh();
                m
            })
            .collect();
    } else {
        project.models.iter_mut().for_each(|m| (e.options)(&mut m.options));
    }
    Ok(project)
}

fn from_csv(e: &Example) -> Result<Data, String> {
    let (mut dataset, _) = import::read_bytes_with(e.file, e.id, e.data.as_bytes(), None, None).map_err(|x| x.to_string())?;
    for (name, label) in e.labels {
        if let Some(v) = dataset.variables.iter_mut().find(|v| v.name == *name) {
            v.label = (*label).into();
        }
    }
    Ok(Data::Cases { dataset })
}

/// Lines with the names, the standard deviations, the means and the sample size, and then the lower triangle.
fn from_matrix(text: &str) -> Result<MatrixData, String> {
    let mut lines = text.lines();
    let mut next = || lines.next().unwrap_or_default().to_string();
    let numbers = |s: String| s.split_whitespace().map(|x| x.parse().map_err(|_| format!("{x} is not a number."))).collect::<Result<Vec<f64>, _>>();
    let variables = next().split_whitespace().map(str::to_string).collect();
    let (sds, means) = (Some(numbers(next())?), Some(numbers(next())?));
    let n = next().trim().parse().map_err(|_| "The sample size is not a number.")?;
    let (_, matrix) = matrix::parse(&lines.collect::<Vec<_>>().join("\n")).map_err(|e| e.to_string())?;
    Ok(MatrixData { sds, means, variables, matrix, n })
}
