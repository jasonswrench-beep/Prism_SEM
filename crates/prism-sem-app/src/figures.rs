//! The path diagram of a set of results, as SVG, PNG or PDF.

use std::collections::BTreeMap;
use std::sync::{Arc, LazyLock};

use prism_sem_engine::analysis::sem::diagram::{self, Diagram, Edge, EdgeKind};
use prism_sem_engine::apa;
use prism_sem_engine::result::ResultBundle;
use resvg::{tiny_skia, usvg};

use crate::project::Layout;

pub struct Figure {
    pub svg: String,
    pub alt: String,
}

/// The diagram of a fitted model with its estimates on the arrows, in the places the variables have now. A model of
/// several groups has a diagram for each.
pub fn of(text: &str, layout: &Layout, r: &ResultBundle, standardized: bool, group: Option<&str>) -> Result<Figure, String> {
    let mut d: Diagram = diagram::structure(text).map_err(|e| e.to_string())?;
    let mut values: BTreeMap<String, f64> = BTreeMap::new();
    for k in 1..=r.number("par.count").unwrap_or(0.0) as usize {
        let (Some(name), Some(v)) = (r.text(&format!("par.{k}.label")), r.number(&format!("par.{k}.{}", if standardized { "std" } else { "est" }))) else { continue };
        if group.is_some() && r.text(&format!("par.{k}.group")).is_some_and(|g| Some(g) != group) {
            continue;
        }
        values.entry(name.to_string()).or_insert(v);
        // The covariances added by default are part of the model that was fitted, so they are drawn too.
        if let Some((a, b)) = name.split_once(" ~~ ").filter(|(a, b)| a != b) {
            let has = |n: &str| d.nodes.iter().any(|x| x.name == n);
            let drawn = d.edges.iter().any(|e| e.kind == EdgeKind::Covariance && ((e.from == a && e.to == b) || (e.from == b && e.to == a)));
            if has(a) && has(b) && !drawn {
                d.edges.push(Edge { from: a.into(), to: b.into(), kind: EdgeKind::Covariance, modifier: None, level: None });
            }
        }
    }
    diagram::layout(&mut d, layout);
    let show = |v: f64| if standardized { apa::no_leading_zero(v, 2) } else { apa::num(v, 2) };
    let labels: BTreeMap<String, String> = d
        .edges
        .iter()
        .filter_map(|e| {
            let back = format!("{} ~~ {}", e.to, e.from);
            let v = values.get(&e.param()).or_else(|| values.get(&back).filter(|_| e.kind == EdgeKind::Covariance)).filter(|v| v.is_finite())?;
            Some((e.param(), show(*v)))
        })
        .collect();
    let mut alt = diagram::alt_text(&d, &labels, &group.map_or("model".into(), |g| format!("model in the group {g}")));
    if !standardized {
        alt = alt.replace("Values are standardized estimates.", "Values are unstandardized estimates.");
    }
    Ok(Figure { svg: diagram::svg(&d, &labels, &alt), alt })
}

/// The names of the groups a model was fitted to; none for a model without groups.
pub fn groups(r: &ResultBundle) -> Vec<String> {
    (1..=r.number("groups").unwrap_or(0.0) as usize).filter_map(|g| r.text(&format!("group.{g}.label")).map(str::to_string)).collect()
}

/// The computer's own fonts (Arial on Windows). Where there is no Arial, another plain sans serif stands in.
static FONTS: LazyLock<Arc<usvg::fontdb::Database>> = LazyLock::new(|| {
    let mut db = usvg::fontdb::Database::new();
    db.load_system_fonts();
    let has = |db: &usvg::fontdb::Database, name: &str| db.faces().any(|f| f.families.iter().any(|(n, _)| n == name));
    if let Some(name) = ["Arial", "Helvetica", "Liberation Sans", "DejaVu Sans", "Noto Sans", "FreeSans"].into_iter().find(|n| has(&db, n)) {
        db.set_sans_serif_family(name);
    }
    Arc::new(db)
});

fn tree(svg: &str) -> Result<usvg::Tree, String> {
    let options = usvg::Options { fontdb: FONTS.clone(), ..Default::default() };
    usvg::Tree::from_str(svg, &options).map_err(|e| format!("The diagram could not be drawn: {e}"))
}

/// The most pixels on a side.
const MAX_SIDE: f32 = 12_000.0;

/// The diagram at `scale` pixels to a unit, on white.
pub fn png(svg: &str, scale: f32) -> Result<Vec<u8>, String> {
    let tree = tree(svg)?;
    let size = tree.size();
    let scale = scale.min(MAX_SIDE / size.width().max(size.height()));
    let no = || "The diagram is too large to draw as a picture.".to_string();
    let px = size.to_int_size().scale_by(scale).ok_or_else(no)?;
    let mut map = tiny_skia::Pixmap::new(px.width(), px.height()).ok_or_else(no)?;
    map.fill(tiny_skia::Color::WHITE);
    resvg::render(&tree, tiny_skia::Transform::from_scale(scale, scale), &mut map.as_mut());
    map.encode_png().map_err(|e| e.to_string())
}

pub fn pdf(svg: &str) -> Result<Vec<u8>, String> {
    // 96 units to the inch, so the text prints at the size it is drawn.
    let page = svg2pdf::PageOptions { dpi: 96.0 };
    svg2pdf::to_pdf(&tree(svg)?, svg2pdf::ConversionOptions::default(), page).map_err(|e| format!("The PDF could not be written: {e}"))
}

/// The width and height of a diagram.
pub fn size(svg: &str) -> Result<(f32, f32), String> {
    let s = tree(svg)?.size();
    Ok((s.width(), s.height()))
}
