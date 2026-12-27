//! Results for Word: a .docx report, and tables to paste.
//!
//! Adapted from Prism Statistics' export. Tables follow APA style: a bold "Table n" label, an italic title, horizontal
//! rules only, and notes beginning with an italic *Note.* The .docx is written directly as Office Open XML, with no
//! template. Everything comes from the result bundles, so an exported number can't differ from the screen.

use std::io::{Cursor, Write};

use prism_sem_engine::apa;
use prism_sem_engine::result::{Cell, ResultBundle, Status, Table};

/// One model's results, or a comparison, to export.
pub struct Item<'a> {
    pub title: String,
    pub bundle: &'a ResultBundle,
    pub paragraph: Option<String>,
    pub stale: bool,
    /// One for each group of a model with groups.
    pub figures: Vec<Figure>,
    /// The tables to show, by id; all of them when None.
    pub tables: Option<&'a [String]>,
    pub checks: bool,
    pub method: bool,
}

pub struct Figure {
    pub png: Vec<u8>,
    pub title: String,
    pub alt: String,
    pub width: f64,
    pub height: f64,
}

impl Item<'_> {
    fn shown(&self) -> impl Iterator<Item = &Table> {
        self.bundle.tables.iter().filter(|t| self.tables.is_none_or(|ids| ids.contains(&t.id)))
    }
}

pub const STALE: &str = "Out of date: the model or the data changed after these results were estimated. Estimate the model again before reporting them.";

/// A table cell as text, the way the Output tab writes it.
pub fn cell_text(c: &Cell) -> String {
    match c {
        Cell::Text { text } => text.clone(),
        Cell::Number { value, decimals } => {
            if value.is_finite() {
                // Thousands separators, as APA style has them for 1,000 and above.
                apa::grouped(*value, *decimals as usize)
            } else {
                "—".into()
            }
        }
        Cell::Count { value } => apa::thousands(*value),
        Cell::Bare { value, decimals } => {
            if value.is_finite() {
                apa::no_leading_zero(*value, *decimals as usize)
            } else {
                "—".into()
            }
        }
        Cell::P { value } => {
            if value.is_finite() {
                apa::p_cell(*value)
            } else {
                "—".into()
            }
        }
        Cell::Empty => String::new(),
    }
}

/// A piece of text with its style.
#[derive(Debug, Clone, PartialEq)]
pub struct Run {
    pub text: String,
    pub italic: bool,
    pub sub: bool,
}

/// Splits text marked with `*italic*` and `<sub>subscript</sub>` into runs.
pub fn runs(text: &str) -> Vec<Run> {
    let mut out = Vec::new();
    let mut rest = text;
    let push = |out: &mut Vec<Run>, t: &str, italic: bool, sub: bool| {
        if !t.is_empty() {
            out.push(Run { text: t.to_string(), italic, sub });
        }
    };
    while !rest.is_empty() {
        let star = rest.find('*');
        let sub = rest.find("<sub>");
        match (star, sub) {
            (Some(s), b) if b.is_none_or(|b| s < b) => match rest[s + 1..].find('*') {
                Some(e) if e > 0 => {
                    push(&mut out, &rest[..s], false, false);
                    push(&mut out, &rest[s + 1..s + 1 + e], true, false);
                    rest = &rest[s + 2 + e..];
                }
                _ => {
                    push(&mut out, rest, false, false);
                    break;
                }
            },
            (_, Some(b)) => match rest[b..].find("</sub>") {
                Some(e) => {
                    push(&mut out, &rest[..b], false, false);
                    push(&mut out, &rest[b + 5..b + e], false, true);
                    rest = &rest[b + e + 6..];
                }
                None => {
                    push(&mut out, rest, false, false);
                    break;
                }
            },
            _ => {
                push(&mut out, rest, false, false);
                break;
            }
        }
    }
    out
}

/// Statistical symbols that APA sets in italics when they head a column.
const SYMBOLS: [&str; 6] = ["z", "p", "df", "SE", "R²", "χ²"];

/// A column heading with its leading statistical symbol in italics ("p (two-sided)" → *p* (two-sided)).
fn heading_runs(h: &str) -> Vec<Run> {
    let first = h.split([' ', '(']).next().unwrap_or("");
    if SYMBOLS.contains(&first) {
        let mut v = vec![Run { text: first.to_string(), italic: true, sub: false }];
        if h.len() > first.len() {
            v.push(Run { text: h[first.len()..].to_string(), italic: false, sub: false });
        }
        v
    } else {
        vec![Run { text: h.to_string(), italic: false, sub: false }]
    }
}

pub fn cases_line(b: &ResultBundle) -> String {
    let mut s = format!("{} of {} cases analyzed", apa::thousands(b.cases.analyzed), apa::thousands(b.cases.total));
    if !b.cases.excluded.is_empty() {
        s += &format!("; left out: {}", b.cases.excluded.iter().map(|e| format!("{} ({})", e.reason, e.count)).collect::<Vec<_>>().join(", "));
    }
    s + "."
}

// ---------------------------------------------------------------- to paste

fn html_runs(runs: &[Run]) -> String {
    runs.iter()
        .map(|r| match (r.italic, r.sub) {
            (true, _) => format!("<i>{}</i>", xml(&r.text)),
            (_, true) => format!("<sub>{}</sub>", xml(&r.text)),
            _ => xml(&r.text),
        })
        .collect()
}

/// How wide a character of Times New Roman is, in thousandths of the size of the type.
fn char_width(c: char) -> usize {
    match c {
        'i' | 'j' | 'l' | 't' | '/' => 278,
        '.' | ',' | ' ' | '\u{a0}' => 250,
        'f' | 'r' | 's' | '-' | '(' | ')' | '[' | ']' | '|' | ':' | ';' => 389,
        'm' => 778,
        'w' | 'A'..='L' | 'N'..='V' | 'X'..='Z' => 722,
        '0'..='9' | '_' => 500,
        '=' | '~' | '<' | '>' | '+' | '−' => 564,
        'M' | 'W' | '@' | '%' => 944,
        'a'..='z' => 500,
        // Greek letters, accents and anything else, with some to spare.
        _ => 780,
    }
}

/// How a table is laid out on the page: the size of its type in points, the width of each column in twentieths of a
/// point, and whether each column keeps its values on one line.
struct Fit {
    points: usize,
    widths: Vec<usize>,
    whole: Vec<bool>,
}

/// The width of a page between its margins, in twentieths of a point.
const PAGE: usize = 9360;
/// On each side of a cell.
const CELL_PAD: usize = 80;

/// Every value on one line, in type of 12 points or, where the table would be wider than the page, as small as 10. When
/// that isn't enough, the columns of words share what the numbers leave, and break between words.
fn fit(t: &Table) -> Fit {
    let wide = |s: &str, points: usize| s.chars().map(char_width).sum::<usize>() * points * 20 / 1000;
    let columns = t.columns.len();
    let values = |k: usize| t.rows.iter().filter_map(move |r| r.get(k));
    let widths = |points: usize| -> Vec<usize> {
        (0..columns)
            .map(|k| {
                // Its longest word, and no more than about two lines.
                let heading = t.columns[k].split_whitespace().map(|w| wide(w, points)).max().unwrap_or(0).max(wide(&t.columns[k], points) * 11 / 20);
                let value = values(k).map(|c| wide(&cell_text(c), points)).max().unwrap_or(0);
                // A little to spare, because Word's own spacing differs.
                heading.max(value) * 21 / 20 + 2 * CELL_PAD + 20
            })
            .collect()
    };
    let words: Vec<bool> = (0..columns).map(|k| k == 0 || values(k).any(|c| matches!(c, Cell::Text { text } if text.contains(' ')) && !cell_text(c).starts_with('<'))).collect();
    for points in [12, 11, 10] {
        let w = widths(points);
        if w.iter().sum::<usize>() <= PAGE {
            return Fit { points, widths: w, whole: vec![true; columns] };
        }
    }
    let mut w = widths(10);
    let sum = |of: bool, w: &[usize]| w.iter().zip(&words).filter(|x| *x.1 == of).map(|x| x.0).sum::<usize>();
    let (long, rest) = (sum(true, &w), sum(false, &w));
    let left = PAGE.saturating_sub(rest).max(1400);
    for (x, _) in w.iter_mut().zip(&words).filter(|x| *x.1) {
        *x = *x * left / long.max(1);
    }
    Fit { points: 10, widths: w, whole: words.iter().map(|w| !w).collect() }
}

/// A value that Word keeps on one line. Its spaces don't break, because a pasted cell's own setting may not be kept.
fn kept(c: &Cell, whole: bool) -> String {
    let s = cell_text(c);
    if whole || s.starts_with("< ") { s.replace(' ', "\u{a0}") } else { s }
}

const FAMILY: &str = "font-family:'Times New Roman',serif";
const FACE: &str = "font-family:'Times New Roman',serif;font-size:12pt";

/// A table with its styles written on every cell, which is what Word keeps when it is pasted.
fn html_table(t: &Table, number: usize) -> String {
    let mut s = format!("<p style=\"{FACE};margin:12pt 0 0\"><b>Table {number}</b></p><p style=\"{FACE};margin:0 0 6pt\"><i>{}</i></p>", xml(&t.title));
    let f = fit(t);
    let points = |twips: usize| format!("{:.1}pt", twips as f64 / 20.0);
    s += &format!("<table style=\"border-collapse:collapse;width:{};border-top:1.5pt solid #000;border-bottom:1.5pt solid #000\"><thead><tr>", points(f.widths.iter().sum()));
    let align = |i: usize| if i == 0 { "left" } else { "center" };
    let face = format!("{FAMILY};font-size:{}pt", f.points);
    for (i, c) in t.columns.iter().enumerate() {
        s += &format!("<th style=\"{face};width:{};font-weight:normal;border-bottom:.75pt solid #000;padding:2pt 4pt;text-align:{}\">{}</th>", points(f.widths[i]), align(i), html_runs(&heading_runs(c)));
    }
    s += "</tr></thead><tbody>";
    for row in &t.rows {
        s += "<tr>";
        for (i, c) in row.iter().enumerate() {
            let (nowrap, style) = if f.whole[i] { (" nowrap", ";white-space:nowrap") } else { ("", "") };
            s += &format!("<td{nowrap} style=\"{face};width:{};padding:1pt 4pt;text-align:{}{style}\">{}</td>", points(f.widths[i]), align(i), xml(&kept(c, f.whole[i])));
        }
        s += "</tr>";
    }
    s += "</tbody></table>";
    if !t.footnotes.is_empty() {
        s += &format!("<p style=\"{FACE};margin:4pt 0 12pt\"><i>Note.</i> {}</p>", xml(&t.footnotes.join(" ")));
    }
    s
}

/// The results as (HTML, plain text) for the clipboard.
pub fn clipboard(items: &[Item]) -> (String, String) {
    let (mut html, mut plain, mut n) = (String::new(), String::new(), 0);
    for it in items {
        if let Some(p) = &it.paragraph {
            html += &format!("<p style=\"{FACE};line-height:200%;text-indent:.5in\">{}</p>", html_runs(&runs(p)));
            plain += &runs(p).iter().map(|r| r.text.as_str()).collect::<String>();
            plain += "\n\n";
        }
        for t in it.shown() {
            n += 1;
            html += &html_table(t, n);
            plain += &format!("Table {n}\n{}\n{}\n", t.title, t.columns.join("\t"));
            for row in &t.rows {
                plain += &(row.iter().map(cell_text).collect::<Vec<_>>().join("\t") + "\n");
            }
            if !t.footnotes.is_empty() {
                plain += &format!("Note. {}\n", t.footnotes.join(" "));
            }
            plain.push('\n');
        }
    }
    (html, plain.trim_end().to_string())
}

// ---------------------------------------------------------------- .docx

fn xml(s: &str) -> String {
    s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;")
}

fn w_runs(runs: &[Run], bold: bool) -> String {
    w_text(runs, bold, 12)
}

/// In type of another size than the document's 12 points.
fn w_sized(runs: &[Run], points: usize) -> String {
    w_text(runs, false, points)
}

fn w_text(runs: &[Run], bold: bool, points: usize) -> String {
    runs.iter()
        .map(|r| {
            let mut rpr = String::new();
            if bold {
                rpr += "<w:b/>";
            }
            if r.italic {
                rpr += "<w:i/>";
            }
            if points != 12 {
                rpr += &format!("<w:sz w:val=\"{0}\"/><w:szCs w:val=\"{0}\"/>", 2 * points);
            }
            if r.sub {
                rpr += "<w:vertAlign w:val=\"subscript\"/>";
            }
            let rpr = if rpr.is_empty() { String::new() } else { format!("<w:rPr>{rpr}</w:rPr>") };
            format!("<w:r>{rpr}<w:t xml:space=\"preserve\">{}</w:t></w:r>", xml(&r.text))
        })
        .collect()
}

fn plain(text: &str) -> Vec<Run> {
    vec![Run { text: text.to_string(), italic: false, sub: false }]
}

fn w_para(style: Option<&str>, body: &str) -> String {
    match style {
        Some(s) => format!("<w:p><w:pPr><w:pStyle w:val=\"{s}\"/></w:pPr>{body}</w:p>"),
        None => format!("<w:p>{body}</w:p>"),
    }
}

fn w_cell(content: &str, center: bool, more: &str, width: usize) -> String {
    let jc = if center { "<w:jc w:val=\"center\"/>" } else { "" };
    format!("<w:tc><w:tcPr><w:tcW w:w=\"{width}\" w:type=\"dxa\"/>{more}</w:tcPr><w:p><w:pPr><w:pStyle w:val=\"TableText\"/>{jc}</w:pPr>{content}</w:p></w:tc>")
}

fn w_table(t: &Table, number: usize) -> String {
    let mut s = w_para(Some("TableNumber"), &w_runs(&plain(&format!("Table {number}")), true));
    s += &w_para(Some("TableTitle"), &w_runs(&[Run { text: t.title.clone(), italic: true, sub: false }], false));
    let line = |side: &str, sz: u32| format!("<w:{side} w:val=\"single\" w:sz=\"{sz}\" w:space=\"0\" w:color=\"000000\"/>");
    s += &format!(
        "<w:tbl><w:tblPr><w:tblW w:w=\"0\" w:type=\"auto\"/><w:tblBorders>{}{}</w:tblBorders><w:tblLayout w:type=\"autofit\"/><w:tblCellMar><w:left w:w=\"{CELL_PAD}\" w:type=\"dxa\"/><w:right w:w=\"{CELL_PAD}\" w:type=\"dxa\"/></w:tblCellMar><w:tblLook w:val=\"0020\" w:firstRow=\"1\" w:lastRow=\"0\" w:firstColumn=\"0\" w:lastColumn=\"0\" w:noHBand=\"1\" w:noVBand=\"1\"/></w:tblPr><w:tblGrid>",
        line("top", 12),
        line("bottom", 12)
    );
    let f = fit(t);
    let widths = &f.widths;
    for w in widths {
        s += &format!("<w:gridCol w:w=\"{w}\"/>");
    }
    s += "</w:tblGrid>";
    // The header row repeats on each page and has the rule beneath it.
    let under = format!("<w:tcBorders>{}</w:tcBorders>", line("bottom", 6));
    s += "<w:tr><w:trPr><w:tblHeader/><w:cantSplit/></w:trPr>";
    for (i, c) in t.columns.iter().enumerate() {
        s += &w_cell(&w_sized(&heading_runs(c), f.points), i > 0, &under, widths[i]);
    }
    s += "</w:tr>";
    for row in &t.rows {
        s += "<w:tr><w:trPr><w:cantSplit/></w:trPr>";
        for (i, c) in row.iter().enumerate() {
            s += &w_cell(&w_sized(&plain(&kept(c, f.whole[i])), f.points), i > 0, if f.whole[i] { "<w:noWrap/>" } else { "" }, widths[i]);
        }
        s += "</w:tr>";
    }
    s += "</w:tbl>";
    if !t.footnotes.is_empty() {
        let mut note = vec![Run { text: "Note.".into(), italic: true, sub: false }];
        note.push(Run { text: format!(" {}", t.footnotes.join(" ")), italic: false, sub: false });
        s += &w_para(Some("TableNote"), &w_runs(&note, false));
    } else {
        s += &w_para(Some("TableNote"), "");
    }
    s
}

const W_NS: &str = "xmlns:w=\"http://schemas.openxmlformats.org/wordprocessingml/2006/main\" xmlns:r=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships\" xmlns:wp=\"http://schemas.openxmlformats.org/drawingml/2006/wordprocessingDrawing\" xmlns:a=\"http://schemas.openxmlformats.org/drawingml/2006/main\" xmlns:pic=\"http://schemas.openxmlformats.org/drawingml/2006/picture\"";

/// A picture in its own paragraph with the alternative text word processors and screen readers show.
fn w_picture(rel: &str, id: usize, alt: &str, width: f64, height: f64) -> String {
    // At its own size (96 units to the inch), or as large as fits 6.5 by 7.5 inches.
    let fit = (6.5 * 96.0 / width).min(7.5 * 96.0 / height).min(1.0);
    let emu = |v: f64| (v * fit * 9525.0).round() as i64;
    let (cx, cy) = (emu(width), emu(height));
    let alt = xml(alt);
    format!("<w:p><w:pPr><w:keepNext/><w:spacing w:after=\"240\"/></w:pPr><w:r><w:drawing><wp:inline distT=\"0\" distB=\"0\" distL=\"0\" distR=\"0\"><wp:extent cx=\"{cx}\" cy=\"{cy}\"/><wp:docPr id=\"{id}\" name=\"Figure {id}\" descr=\"{alt}\"/><wp:cNvGraphicFramePr><a:graphicFrameLocks noChangeAspect=\"1\"/></wp:cNvGraphicFramePr><a:graphic><a:graphicData uri=\"http://schemas.openxmlformats.org/drawingml/2006/picture\"><pic:pic><pic:nvPicPr><pic:cNvPr id=\"{id}\" name=\"figure{id}.png\" descr=\"{alt}\"/><pic:cNvPicPr/></pic:nvPicPr><pic:blipFill><a:blip r:embed=\"{rel}\"/><a:stretch><a:fillRect/></a:stretch></pic:blipFill><pic:spPr><a:xfrm><a:off x=\"0\" y=\"0\"/><a:ext cx=\"{cx}\" cy=\"{cy}\"/></a:xfrm><a:prstGeom prst=\"rect\"><a:avLst/></a:prstGeom></pic:spPr></pic:pic></a:graphicData></a:graphic></wp:inline></w:drawing></w:r></w:p>")
}

fn document_xml(title: &str, meta: &str, items: &[Item]) -> (String, Vec<Vec<u8>>) {
    let mut body = w_para(Some("Title"), &w_runs(&plain(title), false));
    body += &w_para(Some("Meta"), &w_runs(&plain(meta), false));
    let mut n = 0;
    let mut media: Vec<Vec<u8>> = Vec::new();
    for it in items {
        let b = it.bundle;
        body += &w_para(Some("Heading1"), &w_runs(&plain(&it.title), false));
        body += &w_para(Some("Meta"), &w_runs(&plain(&cases_line(b)), false));
        if it.stale {
            body += &w_para(Some("Warning"), &w_runs(&plain(STALE), false));
        }
        if let Status::Failed { reason } = &b.status {
            body += &w_para(Some("Warning"), &(w_runs(&plain("Not interpreted. "), true) + &w_runs(&plain(reason), false)));
        }
        if let Some(p) = &it.paragraph {
            body += &w_para(Some("Results"), &w_runs(&runs(p), false));
        }
        for f in &it.figures {
            media.push(f.png.clone());
            let k = media.len();
            body += &w_para(Some("TableNumber"), &w_runs(&plain(&format!("Figure {k}")), false));
            body += &w_para(Some("TableTitle"), &w_runs(&plain(&f.title), false));
            body += &w_picture(&format!("rIdImg{k}"), k, &f.alt, f.width, f.height);
        }
        for t in it.shown() {
            n += 1;
            body += &w_table(t, n);
        }
        if it.checks && !b.diagnostics.is_empty() {
            body += &w_para(Some("Heading2"), &w_runs(&plain("Checks"), false));
            for d in &b.diagnostics {
                body += &w_para(Some("Check"), &(w_runs(&plain(&format!("{}: ", d.title)), true) + &w_runs(&plain(&format!("{}. {}", d.state.words(), d.message)), false)));
            }
        }
        if it.method && !b.method_note.is_empty() {
            body += &w_para(Some("Method"), &(w_runs(&plain("Method. "), true) + &w_runs(&plain(&b.method_note), false)));
        }
    }
    // US Letter, one-inch margins.
    body += "<w:sectPr><w:pgSz w:w=\"12240\" w:h=\"15840\"/><w:pgMar w:top=\"1440\" w:right=\"1440\" w:bottom=\"1440\" w:left=\"1440\" w:header=\"720\" w:footer=\"720\" w:gutter=\"0\"/></w:sectPr>";
    (format!("<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\n<w:document {W_NS}><w:body>{body}</w:body></w:document>"), media)
}

fn styles_xml() -> String {
    let style = |id: &str, name: &str, ppr: &str, rpr: &str| format!("<w:style w:type=\"paragraph\" w:customStyle=\"1\" w:styleId=\"{id}\"><w:name w:val=\"{name}\"/><w:basedOn w:val=\"Normal\"/><w:qFormat/><w:pPr>{ppr}</w:pPr><w:rPr>{rpr}</w:rPr></w:style>");
    let heading = |id: &str, name: &str, level: u8, ppr: &str, rpr: &str| format!("<w:style w:type=\"paragraph\" w:styleId=\"{id}\"><w:name w:val=\"{name}\"/><w:basedOn w:val=\"Normal\"/><w:next w:val=\"Normal\"/><w:qFormat/><w:pPr><w:keepNext/>{ppr}<w:outlineLvl w:val=\"{level}\"/></w:pPr><w:rPr>{rpr}</w:rPr></w:style>");
    format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\n<w:styles {W_NS}><w:docDefaults><w:rPrDefault><w:rPr><w:rFonts w:ascii=\"Times New Roman\" w:hAnsi=\"Times New Roman\" w:cs=\"Times New Roman\" w:eastAsia=\"Times New Roman\"/><w:sz w:val=\"24\"/><w:szCs w:val=\"24\"/><w:lang w:val=\"en-US\"/></w:rPr></w:rPrDefault><w:pPrDefault><w:pPr><w:spacing w:after=\"120\" w:line=\"276\" w:lineRule=\"auto\"/></w:pPr></w:pPrDefault></w:docDefaults>\
<w:style w:type=\"paragraph\" w:default=\"1\" w:styleId=\"Normal\"><w:name w:val=\"Normal\"/><w:qFormat/></w:style>\
<w:style w:type=\"paragraph\" w:styleId=\"Title\"><w:name w:val=\"Title\"/><w:basedOn w:val=\"Normal\"/><w:qFormat/><w:pPr><w:spacing w:after=\"60\"/></w:pPr><w:rPr><w:b/><w:sz w:val=\"32\"/><w:szCs w:val=\"32\"/></w:rPr></w:style>\
{}{}{}{}{}{}{}{}{}{}{}\
<w:style w:type=\"table\" w:default=\"1\" w:styleId=\"TableNormal\"><w:name w:val=\"Normal Table\"/><w:tblPr><w:tblInd w:w=\"0\" w:type=\"dxa\"/><w:tblCellMar><w:top w:w=\"0\" w:type=\"dxa\"/><w:left w:w=\"108\" w:type=\"dxa\"/><w:bottom w:w=\"0\" w:type=\"dxa\"/><w:right w:w=\"108\" w:type=\"dxa\"/></w:tblCellMar></w:tblPr></w:style></w:styles>",
        heading("Heading1", "heading 1", 0, "<w:spacing w:before=\"480\" w:after=\"60\"/>", "<w:b/><w:sz w:val=\"28\"/><w:szCs w:val=\"28\"/>"),
        heading("Heading2", "heading 2", 1, "<w:spacing w:before=\"240\" w:after=\"60\"/>", "<w:b/>"),
        style("Meta", "Result Details", "", "<w:color w:val=\"555555\"/><w:sz w:val=\"20\"/><w:szCs w:val=\"20\"/>"),
        style("Warning", "Result Warning", "<w:pBdr><w:left w:val=\"single\" w:sz=\"18\" w:space=\"6\" w:color=\"B45309\"/></w:pBdr>", ""),
        style("TableNumber", "Table Number", "<w:keepNext/><w:spacing w:before=\"240\" w:after=\"0\"/>", "<w:b/>"),
        style("TableTitle", "Table Title", "<w:keepNext/><w:spacing w:after=\"120\"/>", "<w:i/>"),
        style("TableText", "Table Text", "<w:spacing w:after=\"0\" w:line=\"240\" w:lineRule=\"auto\"/>", ""),
        style("TableNote", "Table Note", "<w:spacing w:before=\"60\" w:after=\"240\"/>", "<w:sz w:val=\"22\"/><w:szCs w:val=\"22\"/>"),
        style("Check", "Check", "<w:ind w:left=\"360\"/><w:spacing w:after=\"60\"/>", "<w:sz w:val=\"22\"/><w:szCs w:val=\"22\"/>"),
        style("Results", "Results Paragraph", "<w:spacing w:line=\"480\" w:lineRule=\"auto\"/><w:ind w:firstLine=\"720\"/>", ""),
        style("Method", "Method Note", "<w:spacing w:before=\"120\"/>", "<w:color w:val=\"333333\"/><w:sz w:val=\"20\"/><w:szCs w:val=\"20\"/>"),
    )
}

/// The report as a .docx document. `meta` is the line under its title.
pub fn docx(title: &str, meta: &str, items: &[Item]) -> Result<Vec<u8>, String> {
    let (document, media) = document_xml(title, meta, items);
    let image_rels: String = media.iter().enumerate().map(|(i, _)| format!("<Relationship Id=\"rIdImg{}\" Type=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships/image\" Target=\"media/figure{}.png\"/>", i + 1, i + 1)).collect();
    let parts: [(&str, String); 6] = [
        (
            "[Content_Types].xml",
            "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\n<Types xmlns=\"http://schemas.openxmlformats.org/package/2006/content-types\"><Default Extension=\"rels\" ContentType=\"application/vnd.openxmlformats-package.relationships+xml\"/><Default Extension=\"xml\" ContentType=\"application/xml\"/><Default Extension=\"png\" ContentType=\"image/png\"/><Override PartName=\"/word/document.xml\" ContentType=\"application/vnd.openxmlformats-officedocument.wordprocessingml.document.main+xml\"/><Override PartName=\"/word/styles.xml\" ContentType=\"application/vnd.openxmlformats-officedocument.wordprocessingml.styles+xml\"/><Override PartName=\"/docProps/core.xml\" ContentType=\"application/vnd.openxmlformats-package.core-properties+xml\"/></Types>".into(),
        ),
        (
            "_rels/.rels",
            "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\n<Relationships xmlns=\"http://schemas.openxmlformats.org/package/2006/relationships\"><Relationship Id=\"rId1\" Type=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships/officeDocument\" Target=\"word/document.xml\"/><Relationship Id=\"rId2\" Type=\"http://schemas.openxmlformats.org/package/2006/relationships/metadata/core-properties\" Target=\"docProps/core.xml\"/></Relationships>".into(),
        ),
        (
            "word/_rels/document.xml.rels",
            "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\n<Relationships xmlns=\"http://schemas.openxmlformats.org/package/2006/relationships\"><Relationship Id=\"rId1\" Type=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships/styles\" Target=\"styles.xml\"/>{image_rels}</Relationships>".replace("{image_rels}", &image_rels),
        ),
        (
            "docProps/core.xml",
            format!(
                "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\n<cp:coreProperties xmlns:cp=\"http://schemas.openxmlformats.org/package/2006/metadata/core-properties\" xmlns:dc=\"http://purl.org/dc/elements/1.1/\"><dc:title>{}</dc:title><dc:creator>Prism SEM</dc:creator></cp:coreProperties>",
                xml(title)
            ),
        ),
        ("word/styles.xml", styles_xml()),
        ("word/document.xml", document),
    ];
    let mut zip = zip::ZipWriter::new(Cursor::new(Vec::new()));
    let options = zip::write::SimpleFileOptions::default().compression_method(zip::CompressionMethod::Deflated);
    let err = |e: zip::result::ZipError| format!("The document could not be written: {e}");
    for (name, body) in parts {
        zip.start_file(name, options).map_err(err)?;
        zip.write_all(body.as_bytes()).map_err(|e| e.to_string())?;
    }
    for (i, png) in media.iter().enumerate() {
        zip.start_file(format!("word/media/figure{}.png", i + 1), options).map_err(err)?;
        zip.write_all(png).map_err(|e| e.to_string())?;
    }
    Ok(zip.finish().map_err(err)?.into_inner())
}
