//! Charts as SVG, drawn the way APA figures are: white ground, black axes and text, no grid lines or chartjunk, axis
//! titles from the variable labels, tick values at round numbers, and greys rather than colors so a chart prints. The
//! same SVG is shown in the window, embedded in HTML, and (with its text turned into outlines) placed in .docx and PDF exports.
//!
//! Text is set in Arial at 13 px (Helvetica and other sans serifs as fallbacks), per APA's advice for figures. Every
//! value written into the SVG is escaped.

use std::fmt::Write as _;

use crate::dates::{self, DateKind};

pub const WIDTH: f64 = 640.0;
pub const HEIGHT: f64 = 420.0;
pub const LEFT: f64 = 78.0;
pub const RIGHT: f64 = 24.0;
const TOP: f64 = 20.0;
const BOTTOM: f64 = 64.0;
const FONT: &str = "Arial, Helvetica, 'Liberation Sans', sans-serif";

/// A chart in a result: its SVG, a title (the figure title in exports) and alternative text for screen readers.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Chart {
    pub id: String,
    pub title: String,
    pub alt: String,
    pub svg: String,
}

fn esc(s: &str) -> String {
    s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;")
}

/// Round tick values covering [lo, hi]: steps of 1, 2 or 5 times a power of ten, about `n` of them.
/// Ticks for an axis of counts, from 0: whole numbers only (1, 2 or 5 times a power of ten), never 2.5 or 7.5.
pub fn count_ticks(hi: f64, n: usize) -> Vec<f64> {
    let hi = if hi.is_finite() && hi > 0.0 { hi } else { 1.0 };
    let raw = hi / n.max(2) as f64;
    let mag = 10f64.powf(raw.log10().floor()).max(1.0);
    let step = [1.0, 2.0, 5.0, 10.0].iter().map(|m| m * mag).find(|s| *s >= raw).unwrap_or(10.0 * mag);
    let top = (hi / step).ceil().max(1.0) as usize;
    (0..=top).map(|k| k as f64 * step).collect()
}

pub fn ticks(lo: f64, hi: f64, n: usize) -> Vec<f64> {
    // Every chart indexes the first and last tick, so values that aren't finite (an interval to infinity, an overflow)
    // still give an axis.
    if !(lo.is_finite() && hi.is_finite() && (hi - lo).is_finite()) {
        return vec![0.0, 1.0];
    }
    let (lo, hi) = if hi > lo { (lo, hi) } else { (lo - 1.0, hi + 1.0) };
    let raw = (hi - lo) / n.max(2) as f64;
    let mag = 10f64.powf(raw.log10().floor());
    let step = [1.0, 2.0, 2.5, 5.0, 10.0].iter().map(|m| m * mag).find(|s| *s >= raw).unwrap_or(10.0 * mag);
    let start = (lo / step).floor() * step;
    let mut out = Vec::new();
    let mut k = 0.0;
    loop {
        let v = start + k * step;
        // Snap away floating-point noise (0.30000000000000004).
        let v = (v / step).round() * step;
        out.push(if v.abs() < step * 1e-9 { 0.0 } else { v });
        if v >= hi - step * 1e-9 {
            break;
        }
        k += 1.0;
        if k > 1000.0 {
            break;
        }
    }
    out
}

fn tick_text(v: f64, step: f64) -> String {
    // As many decimals as the step has (0.25 -> 2, 0.2 -> 1, 5 -> 0).
    let st = format!("{:.6}", step.abs());
    let decimals = st.trim_end_matches('0').split('.').nth(1).map_or(0, str::len);
    let s = format!("{v:.decimals$}");
    if s.trim_start_matches('-').chars().all(|c| c == '0' || c == '.') {
        return s.trim_start_matches('-').to_string();
    }
    thousands(&s).replace('-', "\u{2212}")
}

/// Commas between thousands in a number of five digits or more (12,500; 8,000,000), so large values can be read; four
/// digits stay as they are (a year such as 2024).
pub(crate) fn thousands(s: &str) -> String {
    let (sign, rest) = s.strip_prefix('-').map_or(("", s), |r| ("-", r));
    let (int, frac) = rest.split_once('.').map_or((rest, None), |(a, b)| (a, Some(b)));
    if int.len() < 5 || !int.chars().all(|c| c.is_ascii_digit()) {
        return s.to_string();
    }
    let mut out = String::new();
    for (i, c) in int.chars().enumerate() {
        if i > 0 && (int.len() - i) % 3 == 0 {
            out.push(',');
        }
        out.push(c);
    }
    format!("{sign}{out}{}", frac.map(|f| format!(".{f}")).unwrap_or_default())
}

/// About how wide a label is at the charts' 13-pixel font: digits are a little over half the size, commas and points less.
fn text_width(t: &str) -> f64 {
    t.chars().map(|c| if matches!(c, ',' | '.' | ':' | ' ') { 3.6 } else { 7.3 }).sum()
}

/// The kind of date on the x axis and on the y axis.
pub type Kinds = (Option<DateKind>, Option<DateKind>);

/// A tick's label, and the part of a date's label written below it on the y axis.
fn label(v: f64, step: f64, kind: Option<DateKind>) -> (String, Option<String>) {
    match kind {
        Some(k) => dates::tick_label(k, v, step),
        None => (tick_text(v, step), None),
    }
}

/// A linear scale from data values to pixels.
#[derive(Clone, Copy)]
struct Scale {
    d0: f64,
    d1: f64,
    p0: f64,
    p1: f64,
}

impl Scale {
    fn at(&self, v: f64) -> f64 {
        if self.d1 == self.d0 {
            return (self.p0 + self.p1) / 2.0;
        }
        self.p0 + (v - self.d0) / (self.d1 - self.d0) * (self.p1 - self.p0)
    }
}

/// The frame every chart shares: the SVG element, axes, ticks and axis titles. Returns the SVG so far and the scales.
struct Frame {
    out: String,
    x: Scale,
    y: Scale,
}

fn open(alt: &str) -> String {
    format!(
        "<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"0 0 {WIDTH} {HEIGHT}\" width=\"{WIDTH}\" height=\"{HEIGHT}\" role=\"img\" aria-label=\"{a}\" font-family=\"{FONT}\" font-size=\"13\"><title>{a}</title><rect width=\"{WIDTH}\" height=\"{HEIGHT}\" fill=\"#FFFFFF\"/>",
        a = esc(alt)
    )
}

/// A frame with numeric axes. `xt`/`yt` are the tick values; the axes span the first to the last tick.
fn frame(alt: &str, xt: &[f64], yt: &[f64], xlabel: &str, ylabel: &str) -> Frame {
    frame_dated(alt, xt, yt, xlabel, ylabel, (None, None))
}

/// [`frame`], with the kind of date each axis shows (x, y).
fn frame_dated(alt: &str, xt: &[f64], yt: &[f64], xlabel: &str, ylabel: &str, kinds: Kinds) -> Frame {
    let (x0, x1) = (*xt.first().unwrap_or(&0.0), *xt.last().unwrap_or(&1.0));
    let (y0, y1) = (*yt.first().unwrap_or(&0.0), *yt.last().unwrap_or(&1.0));
    let x = Scale { d0: x0, d1: x1, p0: LEFT, p1: WIDTH - RIGHT };
    let y = Scale { d0: y0, d1: y1, p0: HEIGHT - BOTTOM, p1: TOP };
    let mut out = open(alt);
    axes(&mut out, Some((xt, x)), (yt, y), xlabel, ylabel, kinds);
    Frame { out, x, y }
}

/// Draws the axes, ticks and titles. A None x axis is drawn by the caller (categories).
fn axes(out: &mut String, x: Option<(&[f64], Scale)>, y: (&[f64], Scale), xlabel: &str, ylabel: &str, kinds: Kinds) {
    let (yt, ys) = y;
    let base = HEIGHT - BOTTOM;
    let ystep = if yt.len() > 1 { yt[1] - yt[0] } else { 1.0 };
    // The scales, for annotations added later (chart_look).
    let _ = write!(out, "<!--scale:y {} {} {} {}-->", ys.d0, ys.d1, ys.p0, ys.p1);
    if let Some((_, xs)) = x {
        let _ = write!(out, "<!--scale:x {} {} {} {}-->", xs.d0, xs.d1, xs.p0, xs.p1);
    }
    let _ = write!(out, "<g stroke=\"#000\" stroke-width=\"1\" fill=\"none\"><line x1=\"{LEFT}\" y1=\"{TOP}\" x2=\"{LEFT}\" y2=\"{base}\"/><line x1=\"{LEFT}\" y1=\"{base}\" x2=\"{}\" y2=\"{base}\"/>", WIDTH - RIGHT);
    for v in yt {
        let p = ys.at(*v);
        let _ = write!(out, "<line x1=\"{}\" y1=\"{p:.2}\" x2=\"{LEFT}\" y2=\"{p:.2}\"/>", LEFT - 5.0);
    }
    if let Some((xt, xs)) = x {
        for v in xt {
            let p = xs.at(*v);
            let _ = write!(out, "<line x1=\"{p:.2}\" y1=\"{base}\" x2=\"{p:.2}\" y2=\"{}\"/>", base + 5.0);
        }
    }
    out.push_str("</g><g fill=\"#000\">");
    // Long labels on the y axis (8,000,000) would run into the axis title: they get a smaller font, to no less than 9.
    let widest = yt.iter().map(|v| { let (t, b) = label(*v, ystep, kinds.1); text_width(&t).max(b.as_deref().map_or(0.0, text_width)) }).fold(0.0, f64::max);
    let room = LEFT - 9.0 - 26.0;
    let yfont = if widest > room { format!(" font-size=\"{:.1}\"", (13.0 * room / widest).max(9.0)) } else { String::new() };
    for v in yt {
        let (text, below) = label(*v, ystep, kinds.1);
        // Two lines are centred on the tick; the lowest sits above it, clear of the x axis's labels.
        let at = ys.at(*v) - if below.is_none() { 0.0 } else if ys.at(*v) > base - 7.0 { 14.0 } else { 7.0 };
        let _ = write!(out, "<text x=\"{}\" y=\"{at:.2}\" text-anchor=\"end\" dominant-baseline=\"middle\" dy=\"0.35em\"{yfont}>{text}</text>", LEFT - 9.0);
        if let Some(b) = below {
            let _ = write!(out, "<text x=\"{}\" y=\"{:.2}\" text-anchor=\"end\" dominant-baseline=\"middle\" dy=\"0.35em\"{yfont}>{b}</text>", LEFT - 9.0, at + 14.0);
        }
    }
    if let Some((xt, xs)) = x {
        let xstep = if xt.len() > 1 { xt[1] - xt[0] } else { 1.0 };
        for v in xt {
            let (text, below) = label(*v, xstep, kinds.0);
            let text = below.map_or_else(|| text.clone(), |b| if kinds.0 == Some(DateKind::DateTime) && text.contains(':') { format!("{b} {text}") } else { format!("{text}-{b}") });
            // A label centred on a tick near either edge would be cut off: it is set against the edge instead.
            let (p, w) = (xs.at(*v), text_width(&text));
            let (x, anchor) = if p + w / 2.0 > WIDTH - 2.0 { (WIDTH - 2.0, "end") } else if p - w / 2.0 < 2.0 { (2.0, "start") } else { (p, "middle") };
            let _ = write!(out, "<text x=\"{x:.2}\" y=\"{}\" text-anchor=\"{anchor}\">{text}</text>", base + 21.0);
        }
    }
    let _ = write!(out, "<text x=\"{:.2}\" y=\"{}\" text-anchor=\"middle\">{}</text>", (LEFT + WIDTH - RIGHT) / 2.0, HEIGHT - 16.0, esc(xlabel));
    let _ = write!(out, "<text transform=\"translate(20 {:.2}) rotate(-90)\" text-anchor=\"middle\">{}</text>", (TOP + base) / 2.0, esc(ylabel));
    out.push_str("</g>");
}

fn close(mut out: String) -> String {
    out.push_str("</svg>");
    out
}

fn bounds(values: impl Iterator<Item = f64>) -> Option<(f64, f64)> {
    values.filter(|v| v.is_finite()).fold(None, |acc, v| Some(acc.map_or((v, v), |(lo, hi): (f64, f64)| (lo.min(v), hi.max(v)))))
}

/// A scatterplot with an optional straight line (intercept, slope) drawn across the x range.
/// Marks already drawn, by the 1-pixel spot they fall on. With many cases most marks land on top of others, and a
/// mark (a circle 6 to 7 pixels across) less than a pixel from one already drawn looks the same: drawing it once keeps
/// a chart of a million cases to a size a page can show, without changing how it looks.
#[derive(Default)]
struct Drawn(std::collections::HashSet<(i64, i64)>);

impl Drawn {
    /// True the first time a spot is seen.
    fn first(&mut self, x: f64, y: f64) -> bool {
        self.0.insert((x.round() as i64, y.round() as i64))
    }
}

/// Curves on axes that span `corners` (which are not drawn): survival, incidence and ROC curves run from 0 to 1 whatever
/// their data reach. Drawing the corners left a stray circle at the top right (PS-168).
pub fn curves_in(corners: &[(f64, f64)], curves: &[(String, Vec<(f64, f64)>)], xlabel: &str, ylabel: &str, alt: &str) -> String {
    curves_chart(corners, false, curves, xlabel, ylabel, alt, &[], CurveNames::Legend)
}

/// Where a chart of curves names them.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum CurveNames {
    /// A legend box in the corner the curves cross least.
    Legend,
    /// Each curve at its left end; the ten furthest from zero there (coefficient paths, PS-120).
    LeftEnd,
    /// Each curve where it passes the middle of the y axis (or of its own range), with a dot there (item curves, PS-115).
    Middle,
}

#[allow(clippy::too_many_arguments)]
fn curves_chart(points: &[(f64, f64)], draw_points: bool, curves: &[(String, Vec<(f64, f64)>)], xlabel: &str, ylabel: &str, alt: &str, vlines: &[(f64, String)], names: CurveNames) -> String {
    const DASH: [&str; 8] = ["", "6 4", "2 3", "8 3 2 3", "12 4", "1 5", "8 2 2 2 2 2", "4 2"];
    // A curve with no name continues the one before it (the lower ± 1 SE line): same line style, no legend entry.
    let mut style = Vec::with_capacity(curves.len());
    for (k, (name, _)) in curves.iter().enumerate() {
        let next = if name.is_empty() && k > 0 { style[k - 1] } else { style.last().map_or(0, |s| s + 1) };
        style.push(next);
    }
    let named: Vec<usize> = (0..curves.len()).filter(|&k| !curves[k].0.is_empty()).collect();
    // With no points, the curves set the axes.
    let all: Vec<(f64, f64)> = if points.is_empty() { curves.iter().flat_map(|c| c.1.iter().copied()).filter(|p| p.1.is_finite()).collect() } else { points.to_vec() };
    let (x0, x1) = bounds(all.iter().map(|p| p.0)).unwrap_or((0.0, 1.0));
    let (y0, y1) = bounds(all.iter().map(|p| p.1)).unwrap_or((0.0, 1.0));
    let xt = ticks(x0, x1, 7);
    let yt = ticks(y0, y1, 6);
    let (ylo, yhi) = (yt[0], yt[yt.len() - 1]);
    let mut fr = frame(alt, &xt, &yt, xlabel, ylabel);
    fr.out.push_str("<g fill=\"none\" stroke=\"#7A7A7A\" stroke-width=\"1\">");
    let mut drawn = Drawn::default();
    for (x, y) in points.iter().filter(|_| draw_points) {
        let (cx, cy) = (fr.x.at(*x), fr.y.at(*y));
        if drawn.first(cx, cy) {
            let _ = write!(fr.out, "<circle cx=\"{cx:.2}\" cy=\"{cy:.2}\" r=\"3\"/>");
        }
    }
    fr.out.push_str("</g>");
    for (k, (_, pts)) in curves.iter().enumerate() {
        let dash = DASH[style[k] % DASH.len()];
        let dash = if dash.is_empty() { String::new() } else { format!(" stroke-dasharray=\"{dash}\"") };
        let mut run: Vec<String> = Vec::new();
        let flush = |run: &mut Vec<String>, out: &mut String| {
            if run.len() > 1 {
                let _ = write!(out, "<polyline fill=\"none\" stroke=\"#000\" stroke-width=\"1.75\"{dash} points=\"{}\"/>", run.join(" "));
            }
            run.clear();
        };
        for (x, y) in pts {
            if y.is_finite() && *y >= ylo && *y <= yhi && *x >= xt[0] && *x <= xt[xt.len() - 1] {
                run.push(format!("{:.2},{:.2}", fr.x.at(*x), fr.y.at(*y)));
            } else {
                flush(&mut run, &mut fr.out);
            }
        }
        flush(&mut run, &mut fr.out);
    }
    let (px0, px1) = (fr.x.at(xt[0]), fr.x.at(xt[xt.len() - 1]));
    let (pytop, pybot) = (fr.y.at(yhi), fr.y.at(ylo));
    let halo = "paint-order=\"stroke\" stroke=\"#FFFFFF\" stroke-width=\"3\" stroke-linejoin=\"round\"";
    let mut vmarks: Vec<(f64, f64)> = Vec::new();
    let mut last_label: Option<f64> = None;
    for (x, label) in vlines {
        if !x.is_finite() || *x < xt[0] || *x > xt[xt.len() - 1] {
            continue;
        }
        let at = fr.x.at(*x);
        let _ = write!(fr.out, "<line x1=\"{at:.2}\" y1=\"{pytop:.2}\" x2=\"{at:.2}\" y2=\"{pybot:.2}\" stroke=\"#000\" stroke-width=\"1\" stroke-dasharray=\"2 3\"/>");
        // Two marks close together get their labels on two lines.
        let ly = if last_label.is_some_and(|l| (l - at).abs() < 60.0) { pytop + 26.0 } else { pytop + 12.0 };
        last_label = Some(at);
        let _ = write!(fr.out, "<text x=\"{:.2}\" y=\"{ly:.2}\" fill=\"#000\" font-size=\"11\" {halo}>{}</text>", at + 3.0, esc(label));
        for k in 0..=10 {
            vmarks.push((at, pytop + (pybot - pytop) * k as f64 / 10.0));
        }
    }
    if names == CurveNames::Middle && !named.is_empty() {
        // Where each curve crosses the middle of its range, in pixels; a label that would overlap one already placed
        // moves up or down a line at a time, with a leader back to its dot.
        let mut placed: Vec<(f64, f64, f64)> = Vec::new();
        let mut spots: Vec<(f64, f64, &str)> = Vec::new();
        for &k in &named {
            let pts: Vec<(f64, f64)> = curves[k].1.iter().copied().filter(|p| p.1.is_finite() && p.1 >= ylo && p.1 <= yhi && p.0 >= xt[0] && p.0 <= xt[xt.len() - 1]).collect();
            let (lo, hi) = pts.iter().fold((f64::INFINITY, f64::NEG_INFINITY), |m, p| (m.0.min(p.1), m.1.max(p.1)));
            // The middle of the y axis (P = .5 for right-or-wrong items: the item's location), or of the curve's own
            // range when it never gets there.
            let axis_mid = (ylo + yhi) / 2.0;
            let mid = if lo <= axis_mid && axis_mid <= hi { axis_mid } else { (lo + hi) / 2.0 };
            let cross = pts.windows(2).find(|w| (w[0].1 - mid) * (w[1].1 - mid) <= 0.0 && w[0].1 != w[1].1).map(|w| (w[0].0 + (mid - w[0].1) / (w[1].1 - w[0].1) * (w[1].0 - w[0].0), mid));
            if let Some((x, y)) = cross.or_else(|| pts.get(pts.len() / 2).copied()) {
                spots.push((fr.x.at(x), fr.y.at(y), curves[k].0.as_str()));
            }
        }
        spots.sort_by(|a, b| a.0.total_cmp(&b.0));
        for (x, y, name) in spots {
            let w = 6.5 * name.chars().count() as f64 + 4.0;
            let lx = if x + 6.0 + w > px1 { x - 6.0 - w } else { x + 6.0 };
            let free = |ty: f64| ty - 11.0 >= pytop && ty + 2.0 <= pybot && placed.iter().all(|(ax, ay, aw)| lx + w <= *ax || *ax + aw <= lx || (ty - ay).abs() >= 13.0);
            let ty = [0.0, -13.0, 13.0, -26.0, 26.0, -39.0, 39.0, -52.0, 52.0, -65.0, 65.0].iter().map(|d| y - 4.0 + d).find(|t| free(*t)).unwrap_or(y - 4.0);
            placed.push((lx, ty, w));
            let _ = write!(fr.out, "<circle cx=\"{x:.2}\" cy=\"{y:.2}\" r=\"2.5\" fill=\"#000\"/>");
            if (ty - (y - 4.0)).abs() > 0.5 {
                let _ = write!(fr.out, "<line x1=\"{x:.2}\" y1=\"{y:.2}\" x2=\"{:.2}\" y2=\"{:.2}\" stroke=\"#7A7A7A\" stroke-width=\"0.75\"/>", if lx > x { lx } else { lx + w }, ty - 4.0);
            }
            let _ = write!(fr.out, "<text x=\"{lx:.2}\" y=\"{ty:.2}\" fill=\"#000\" font-size=\"11\" {halo}>{}</text>", esc(name));
        }
    } else if names == CurveNames::LeftEnd && !named.is_empty() {
        // Each curve's left end, in pixels; the ten furthest from zero are named there, spread at least 12 px apart.
        let zero = fr.y.at(0.0_f64.clamp(ylo, yhi));
        let mut ends: Vec<(f64, &str)> = named
            .iter()
            .filter_map(|&k| curves[k].1.iter().find(|p| p.1.is_finite() && p.1 >= ylo && p.1 <= yhi).map(|p| (fr.y.at(p.1), curves[k].0.as_str())))
            .collect();
        ends.sort_by(|a, b| (b.0 - zero).abs().total_cmp(&(a.0 - zero).abs()));
        ends.truncate(10);
        ends.sort_by(|a, b| a.0.total_cmp(&b.0));
        let mut ys: Vec<f64> = ends.iter().map(|e| e.0 + 4.0).collect();
        for i in 1..ys.len() {
            ys[i] = ys[i].max(ys[i - 1] + 12.0);
        }
        if let Some(&last) = ys.last() {
            if last > pybot - 2.0 {
                let n = ys.len();
                ys[n - 1] = pybot - 2.0;
                for i in (0..n - 1).rev() {
                    ys[i] = ys[i].min(ys[i + 1] - 12.0);
                }
            }
        }
        for (e, y) in ends.iter().zip(&ys) {
            let _ = write!(fr.out, "<text x=\"{:.2}\" y=\"{y:.2}\" fill=\"#000\" font-size=\"11\" {halo}>{}</text>", px0 + 4.0, esc(e.1));
        }
    } else if !named.is_empty() {
        let width = 44.0 + 7.5 * named.iter().map(|&k| curves[k].0.chars().count()).max().unwrap_or(0) as f64;
        let height = 10.0 + 20.0 * named.len() as f64;
        // The corner the curves (and points) cross least, so the legend covers as little data as it can: top left first,
        // then top right, bottom left, bottom right (PS-168, PS-97, PS-108).
        let (py1, py0) = (pybot, pytop);
        let mut marks: Vec<(f64, f64)> = vmarks.clone();
        for (_, pts) in curves {
            let px: Vec<(f64, f64)> = pts.iter().filter(|p| p.1.is_finite() && p.1 >= ylo && p.1 <= yhi).map(|(x, y)| (fr.x.at(*x), fr.y.at(*y))).collect();
            for w in px.windows(2) {
                for k in 0..8 {
                    let t = k as f64 / 8.0;
                    marks.push((w[0].0 + t * (w[1].0 - w[0].0), w[0].1 + t * (w[1].1 - w[0].1)));
                }
            }
            marks.extend(px.last().copied());
        }
        if draw_points {
            marks.extend(points.iter().map(|(x, y)| (fr.x.at(*x), fr.y.at(*y))));
        }
        let corners = [(px0 + 12.0, py0 + 8.0), ((px1 - 12.0 - width).max(px0), py0 + 8.0), (px0 + 12.0, (py1 - 8.0 - height).max(py0)), ((px1 - 12.0 - width).max(px0), (py1 - 8.0 - height).max(py0))];
        let crossed = |(cx, cy): (f64, f64)| marks.iter().filter(|(x, y)| *x >= cx - 4.0 && *x <= cx + width + 4.0 && *y >= cy - 4.0 && *y <= cy + height + 4.0).count();
        let (lx, ly) = corners.iter().copied().min_by_key(|c| crossed(*c)).unwrap_or(corners[0]);
        let _ = write!(fr.out, "<rect x=\"{lx:.1}\" y=\"{ly:.1}\" width=\"{width:.1}\" height=\"{height:.1}\" fill=\"#FFFFFF\" stroke=\"#000\" stroke-width=\"0.75\"/>");
        for (row, &k) in named.iter().enumerate() {
            let name = &curves[k].0;
            let yy = ly + 15.0 + 20.0 * row as f64;
            let dash = DASH[style[k] % DASH.len()];
            let _ = write!(fr.out, "<line x1=\"{}\" y1=\"{yy}\" x2=\"{}\" y2=\"{yy}\" stroke=\"#000\" stroke-width=\"1.75\"{}/>", lx + 8.0, lx + 34.0, if dash.is_empty() { String::new() } else { format!(" stroke-dasharray=\"{dash}\"") });
            let _ = write!(fr.out, "<text x=\"{}\" y=\"{}\" fill=\"#000\">{}</text>", lx + 40.0, yy + 4.0, esc(name));
        }
    }
    close(fr.out)
}
