//! The annotation document and its geometry. Coordinates are image pixels with the
//! screenshot's top-left at the origin; annotations may sit outside the image.

use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct P {
    pub x: f32,
    pub y: f32,
}

impl P {
    pub fn new(x: f32, y: f32) -> Self {
        Self { x, y }
    }

    pub fn dist(self, o: P) -> f32 {
        ((self.x - o.x).powi(2) + (self.y - o.y).powi(2)).sqrt()
    }

    /// Distance to the nearest point of the segment from `a` to `b`.
    pub fn dist_to_segment(self, a: P, b: P) -> f32 {
        let ab = b - a;
        let len2 = ab.x * ab.x + ab.y * ab.y;
        let along = if len2 == 0. { 0. } else { (((self - a).x * ab.x + (self - a).y * ab.y) / len2).clamp(0., 1.) };
        self.dist(P::new(a.x + ab.x * along, a.y + ab.y * along))
    }
}

impl std::ops::Add for P {
    type Output = P;
    fn add(self, o: P) -> P {
        P::new(self.x + o.x, self.y + o.y)
    }
}

impl std::ops::Sub for P {
    type Output = P;
    fn sub(self, o: P) -> P {
        P::new(self.x - o.x, self.y - o.y)
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct R {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}

impl R {
    pub fn new(x: f32, y: f32, w: f32, h: f32) -> Self {
        Self { x, y, w, h }
    }

    pub fn spanning(a: P, b: P) -> Self {
        let (x, y) = (a.x.min(b.x), a.y.min(b.y));
        Self::new(x, y, (a.x - b.x).abs(), (a.y - b.y).abs())
    }

    pub fn right(&self) -> f32 {
        self.x + self.w
    }

    pub fn bottom(&self) -> f32 {
        self.y + self.h
    }

    pub fn center(&self) -> P {
        P::new(self.x + self.w / 2., self.y + self.h / 2.)
    }

    pub fn contains(&self, p: P) -> bool {
        p.x >= self.x && p.x <= self.right() && p.y >= self.y && p.y <= self.bottom()
    }

    pub fn inflate(&self, d: f32) -> Self {
        Self::new(self.x - d, self.y - d, self.w + 2. * d, self.h + 2. * d)
    }

    pub fn union(&self, o: &R) -> Self {
        let (x, y) = (self.x.min(o.x), self.y.min(o.y));
        Self::new(x, y, self.right().max(o.right()) - x, self.bottom().max(o.bottom()) - y)
    }

    pub fn intersects(&self, o: &R) -> bool {
        self.x < o.right() && o.x < self.right() && self.y < o.bottom() && o.y < self.bottom()
    }

    pub fn clamp(&self, bounds: &R) -> Self {
        let x = self.x.max(bounds.x);
        let y = self.y.max(bounds.y);
        Self::new(x, y, (self.right().min(bounds.right()) - x).max(0.), (self.bottom().min(bounds.bottom()) - y).max(0.))
    }
}

/// Which edge of the image a callout's text box sits beyond.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Side {
    Left,
    Right,
    Top,
    Bottom,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub enum Target {
    Point(P),
    Rect(R),
    /// A text box on its own, without a connector.
    Free,
}

/// A connector from `anchor` (on the text box edge) to `target`. The box grows away
/// from the anchor, so typing never moves the connector.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Callout {
    pub target: Target,
    pub side: Side,
    pub anchor: P,
    pub text: String,
}

/// An arrow without a text box.
#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
pub struct Arrow {
    pub from: P,
    pub to: P,
}

/// An arrow end the user can drag: a callout's tip, or either end of a standalone arrow.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum End {
    Callout(usize),
    Head(usize),
    Tail(usize),
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Doc {
    /// Image pixels per point (2 on retina).
    pub scale: f32,
    pub callouts: Vec<Callout>,
    #[serde(default)]
    pub arrows: Vec<Arrow>,
    /// Rectangles without a text box.
    #[serde(default)]
    pub rects: Vec<R>,
    /// Fixed when the capture is taken, so changing settings never restyles old captures.
    #[serde(default)]
    pub style: Style,
}

/// How annotations look. Sizes are in points.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Style {
    /// Text boxes, lines and rects.
    pub accent: [u8; 3],
    /// Text in the boxes.
    pub ink: [u8; 3],
    /// Font family.
    pub font: String,
    pub text_size: f32,
    pub line_width: f32,
}

impl Default for Style {
    fn default() -> Self {
        Self { accent: [0xDC, 0x26, 0x26], ink: [0xFF, 0xFF, 0xFF], font: "Inter".into(), text_size: 15., line_width: 2.5 }
    }
}

/// A style's look, converted from points to image pixels.
pub struct Dims {
    pub accent: [u8; 3],
    pub ink: [u8; 3],
    pub font_family: String,
    pub font: f32,
    pub line: f32,
    pub pad_x: f32,
    pub pad_y: f32,
    pub max_text_w: f32,
    pub min_text_w: f32,
    pub radius: f32,
    pub stroke: f32,
    pub head: f32,
    /// How near the pointer must be to an arrow end, arrow or rect outline to grab it.
    pub grab: f32,
    pub gap: f32,
    pub margin: f32,
    pub spacing: f32,
    pub drag_threshold: f32,
}

impl Dims {
    pub fn new(scale: f32, style: &Style) -> Self {
        let s = scale;
        // Box padding and width follow the text size; the defaults are 15pt text.
        let t = style.text_size / 15. * s;
        Self {
            accent: style.accent,
            ink: style.ink,
            font_family: style.font.clone(),
            font: 15. * t,
            line: 21. * t,
            pad_x: 10. * t,
            pad_y: 6. * t,
            max_text_w: 280. * t,
            min_text_w: 6. * s,
            radius: 6. * s,
            stroke: style.line_width * s,
            head: (7. + 2. * style.line_width) * s,
            grab: 12. * s,
            gap: 40. * s,
            margin: 14. * s,
            spacing: 12. * s,
            drag_threshold: 4. * s,
        }
    }
}

impl Callout {
    /// Box rect for a text block of the given size. Left/right boxes line their first
    /// text line up with the anchor and grow downward.
    pub fn box_rect(&self, text: (f32, f32), d: &Dims) -> R {
        let (w, h) = (text.0 + 2. * d.pad_x, text.1 + 2. * d.pad_y);
        let at = self.anchor - anchor_in(self.side, w, h, d);
        R::new(at.x, at.y, w, h)
    }

    pub fn has_connector(&self) -> bool {
        self.target != Target::Free
    }

    /// The side of its target a box at `b` sits on, and the anchor that puts the box at `b`.
    /// The box takes the side it is furthest clear of the target on. The current side holds
    /// until another is clearer by `d.spacing`, so a box dragged along a diagonal doesn't flicker.
    pub fn facing(&self, b: R, d: &Dims) -> (Side, P) {
        let t = match self.target {
            Target::Point(p) => R::new(p.x, p.y, 0., 0.),
            Target::Rect(r) => r,
            Target::Free => return (self.side, anchor_for(self.side, b, d)),
        };
        let clear = [
            (Side::Right, b.x - t.right()),
            (Side::Left, t.x - b.right()),
            (Side::Bottom, b.y - t.bottom()),
            (Side::Top, t.y - b.bottom()),
        ];
        let (best, most) = clear.into_iter().max_by(|a, b| a.1.total_cmp(&b.1)).unwrap();
        let current = clear.into_iter().find(|(s, _)| *s == self.side).unwrap().1;
        let side = if current + d.spacing >= most { self.side } else { best };
        (side, anchor_for(side, b, d))
    }

    /// Where the connector ends: the point itself, or the rect edge facing the box. A free box's
    /// own anchor.
    pub fn tip(&self) -> P {
        let a = self.anchor;
        match self.target {
            Target::Point(p) => p,
            Target::Free => a,
            Target::Rect(r) => match self.side {
                Side::Right => P::new(r.right(), a.y.clamp(r.y, r.bottom())),
                Side::Left => P::new(r.x, a.y.clamp(r.y, r.bottom())),
                Side::Top => P::new(a.x.clamp(r.x, r.right()), r.y),
                Side::Bottom => P::new(a.x.clamp(r.x, r.right()), r.bottom()),
            },
        }
    }

    /// The tip's position along the image edge, and how far in from the edge it sits. The
    /// depth is off by a constant per side, so it compares tips whose boxes sit at different
    /// distances out.
    fn tip_along(&self) -> (f32, f32) {
        let t = self.tip();
        match self.side {
            Side::Left => (t.y, t.x),
            Side::Right => (t.y, -t.x),
            Side::Top => (t.x, t.y),
            Side::Bottom => (t.x, -t.y),
        }
    }

    /// Where a 45° line into the tip from after it (the way boxes get pushed) meets the image
    /// edge. Boxes on a side line up in this order.
    fn foot(&self) -> f32 {
        let (t, h) = self.tip_along();
        t + h
    }
}

/// The anchor that puts a box on `side` at `b`: the inverse of `Callout::box_rect`.
fn anchor_for(side: Side, b: R, d: &Dims) -> P {
    P::new(b.x, b.y) + anchor_in(side, b.w, b.h, d)
}

/// Where a `w` by `h` box on `side` has its anchor, from its top-left. Left and right boxes
/// line their first text line up with the anchor.
fn anchor_in(side: Side, w: f32, h: f32, d: &Dims) -> P {
    let first_line = d.pad_y + d.line / 2.;
    match side {
        Side::Right => P::new(0., first_line),
        Side::Left => P::new(w, first_line),
        Side::Top => P::new(w / 2., h),
        Side::Bottom => P::new(w / 2., 0.),
    }
}

/// Pick the image edge nearest the target and an anchor just beyond it, level with the
/// target. `separate` moves it off any neighbour.
pub fn place(target: &Target, image: (f32, f32), d: &Dims) -> (Side, P) {
    let (w, h) = image;
    let region = match *target {
        Target::Point(p) => R::new(p.x, p.y, 0., 0.),
        Target::Rect(r) => r,
        Target::Free => R::new(w / 2., h / 2., 0., 0.),
    };
    let c = region.center();
    let side = [(Side::Right, w - region.right()), (Side::Left, region.x), (Side::Bottom, h - region.bottom()), (Side::Top, region.y)]
        .into_iter()
        .min_by(|a, b| a.1.total_cmp(&b.1))
        .map(|(s, _)| s)
        .unwrap();

    let anchor = match side {
        Side::Right => P::new(w + d.gap, c.y),
        Side::Left => P::new(-d.gap, c.y),
        Side::Top => P::new(c.x, -d.gap),
        Side::Bottom => P::new(c.x, h + d.gap),
    };
    (side, anchor)
}

/// Push boxes apart along their side, so growing text never covers a neighbour and
/// connectors don't cross. Returns each callout's anchor after the push.
///
/// Boxes line up in `foot` order. A box clears the one before it, and the tip of any earlier
/// connector that reaches its tip from before it with a 45° cone edge ahead of this one's.
/// Pushing a box later along the side satisfies both, and only later boxes move.
///
/// Free boxes stay where the user put them, and the others clear them too.
pub fn separate(callouts: &[Callout], boxes: &mut [R], d: &Dims) -> Vec<P> {
    let mut anchors: Vec<P> = callouts.iter().map(|c| c.anchor).collect();
    let mut placed: Vec<usize> = (0..callouts.len()).filter(|&i| !callouts[i].has_connector()).collect();
    for side in [Side::Left, Side::Right, Side::Top, Side::Bottom] {
        let along_x = matches!(side, Side::Top | Side::Bottom);
        let mut order: Vec<usize> = (0..callouts.len()).filter(|&i| callouts[i].side == side && callouts[i].has_connector()).collect();
        order.sort_by(|&a, &b| callouts[a].foot().total_cmp(&callouts[b].foot()));
        let along = |p: P| if along_x { p.x } else { p.y };
        let behind = |b: &R, p: &R| if along_x { b.x < p.right() + d.spacing } else { b.y < p.bottom() + d.spacing };
        let mut done: Vec<usize> = Vec::new();
        for i in order {
            let (t, h) = callouts[i].tip_along();
            let clear = done
                .iter()
                .filter_map(|&j| {
                    let (tj, hj) = callouts[j].tip_along();
                    (along(anchors[j]) < tj && tj - hj > t - h).then(|| tj - hj + h.min(hj) + d.spacing)
                })
                .fold(f32::MIN, f32::max);
            let mut push = (clear - along(anchors[i])).max(0.);
            loop {
                let shift = if along_x { P::new(push, 0.) } else { P::new(0., push) };
                boxes[i].x += shift.x;
                boxes[i].y += shift.y;
                anchors[i] = P::new(anchors[i].x + shift.x, anchors[i].y + shift.y);
                let clash = placed.iter().copied().find(|&j| boxes[i].intersects(&boxes[j].inflate(d.spacing)));
                let Some(j) = clash.or(done.last().copied().filter(|&p| behind(&boxes[i], &boxes[p]))) else { break };
                push = if along_x { boxes[j].right() + d.spacing - boxes[i].x } else { boxes[j].bottom() + d.spacing - boxes[i].y };
            }
            placed.push(i);
            done.push(i);
        }
    }
    anchors
}

/// A connector to route: from its box's anchor on `side` to `tip`.
pub struct Connector {
    pub from: P,
    pub to: P,
    pub side: Side,
    /// Its own box, which it may touch.
    pub own: usize,
}

/// Each connector's path, from its anchor to its tip. A connector runs straight unless that
/// meets another line or crosses a box, and then takes one 45° bend if a bent path meets and
/// crosses fewer in all. `arrows` are fixed lines the connectors steer around.
pub fn route(connectors: &[Connector], arrows: &[(P, P)], boxes: &[R]) -> Vec<Vec<P>> {
    let mut paths: Vec<Vec<P>> = connectors.iter().map(|c| vec![c.from, c.to]).collect();
    let arrows: Vec<Vec<P>> = arrows.iter().map(|&(a, b)| vec![a, b]).collect();
    // Each pass steers around the paths the last one chose; two settle every case seen so far.
    for _ in 0..2 {
        for (i, c) in connectors.iter().enumerate() {
            let others: Vec<&[P]> = paths
                .iter()
                .enumerate()
                .filter(|&(j, _)| j != i)
                .map(|(_, path)| path.as_slice())
                .chain(arrows.iter().map(Vec::as_slice))
                .collect();
            let cost = |path: &[P]| {
                let lines = others.iter().filter(|other| meets(path, other)).count();
                let over = |r: &R| path.windows(2).any(|s| hits_rect(s[0], s[1], &r.inflate(-1.)));
                let covered = boxes.iter().enumerate().filter(|&(j, r)| j != c.own && over(r)).count();
                lines + covered
            };
            let candidates = std::iter::once(vec![c.from, c.to]).chain(bends(c));
            // Ties go to the earlier candidate, so a path only bends when that helps.
            paths[i] = candidates.min_by_key(|path| cost(path)).unwrap();
        }
    }
    paths
}

/// The two paths from `c.from` to `c.to` with one 45° bend: straight along an axis then
/// diagonal, and diagonal then along the axis. None leaves its box along the box's edge.
fn bends(c: &Connector) -> Vec<Vec<P>> {
    let d = c.to - c.from;
    let m = d.x.abs().min(d.y.abs());
    // An axis-aligned or diagonal connector is already as straight as a bend would make it.
    if m < 1. || (d.x.abs() - d.y.abs()).abs() < 1. {
        return Vec::new();
    }
    let diagonal = P::new(m * d.x.signum(), m * d.y.signum());
    let along_edge = match c.side {
        Side::Left | Side::Right => d.y.abs() > d.x.abs(),
        Side::Top | Side::Bottom => d.x.abs() > d.y.abs(),
    };
    let axis_first = vec![c.from, c.to - diagonal, c.to];
    let diagonal_first = vec![c.from, c.from + diagonal, c.to];
    if along_edge { vec![diagonal_first] } else { vec![axis_first, diagonal_first] }
}

/// Whether two polylines cross, touch or run along each other anywhere. Sharing an end of
/// both doesn't count, so connectors to the same tip don't meet.
fn meets(a: &[P], b: &[P]) -> bool {
    let ends = |path: &[P], p: P| [path[0], path[path.len() - 1]].iter().any(|&e| near(e, p));
    let segments = |path: &[P]| path.windows(2).map(|s| (s[0], s[1])).collect::<Vec<_>>();
    let (sa, sb) = (segments(a), segments(b));
    sa.iter().any(|&(p, q)| {
        sb.iter().any(|&(r, s)| match contact(p, q, r, s) {
            Contact::None => false,
            Contact::Along => true,
            Contact::At(x) => !(ends(a, x) && ends(b, x)),
        })
    })
}

enum Contact {
    None,
    /// The segments run along each other for some length.
    Along,
    /// They meet at one point.
    At(P),
}

/// Within half a pixel, so a tip computed twice still counts as the same point.
fn near(a: P, b: P) -> bool {
    let d = a - b;
    d.x * d.x + d.y * d.y < 0.25
}

/// Where segments `ab` and `cd` meet.
fn contact(a: P, b: P, c: P, d: P) -> Contact {
    let cross = |u: P, v: P| u.x * v.y - u.y * v.x;
    let (r, s) = (b - a, d - c);
    let denom = cross(r, s);
    let len = |v: P| (v.x * v.x + v.y * v.y).sqrt();
    // How far `p` lies off the line through `o` along `v`, in pixels.
    let off = |o: P, v: P, p: P| cross(v, p - o).abs() / len(v).max(f32::EPSILON);
    if denom.abs() <= f32::EPSILON * len(r) * len(s) * 16. {
        if off(a, r, c) > 0.5 {
            return Contact::None;
        }
        // Parallel on one line: project `cd` onto `ab` and see how much they share.
        let along = |p: P| ((p - a).x * r.x + (p - a).y * r.y) / len(r).max(f32::EPSILON);
        let (t0, t1) = (along(c).min(along(d)), along(c).max(along(d)));
        let (lo, hi) = (t0.max(0.), t1.min(len(r)));
        return if hi - lo > 0.5 {
            Contact::Along
        } else if hi - lo >= -0.5 {
            let t = (lo + hi) / 2. / len(r).max(f32::EPSILON);
            Contact::At(P::new(a.x + r.x * t, a.y + r.y * t))
        } else {
            Contact::None
        };
    }
    let t = cross(c - a, s) / denom;
    let u = cross(c - a, r) / denom;
    // Half a pixel of slack at each end, so a line ending on another counts as meeting it.
    let (st, su) = (0.5 / len(r).max(f32::EPSILON), 0.5 / len(s).max(f32::EPSILON));
    if t < -st || t > 1. + st || u < -su || u > 1. + su {
        return Contact::None;
    }
    Contact::At(P::new(a.x + r.x * t, a.y + r.y * t))
}

/// Whether segment `ab` passes through `r`.
fn hits_rect(a: P, b: P, r: &R) -> bool {
    let d = b - a;
    let (mut t0, mut t1) = (0f32, 1f32);
    for (p, q) in [(-d.x, a.x - r.x), (d.x, r.right() - a.x), (-d.y, a.y - r.y), (d.y, r.bottom() - a.y)] {
        if p == 0. {
            if q < 0. {
                return false;
            }
            continue;
        }
        let t = q / p;
        if p < 0. {
            t0 = t0.max(t);
        } else {
            t1 = t1.min(t);
        }
        if t0 > t1 {
            return false;
        }
    }
    r.w > 0. && r.h > 0.
}

#[cfg(test)]
mod tests {
    use super::*;

    fn connector(from: (f32, f32), to: (f32, f32)) -> Connector {
        Connector { from: P::new(from.0, from.1), to: P::new(to.0, to.1), side: Side::Right, own: 0 }
    }

    fn points(path: &[P]) -> Vec<(f32, f32)> {
        path.iter().map(|p| (p.x, p.y)).collect()
    }

    /// The connector's own box, and a box its straight path runs through.
    const BOXES: [R; 2] = [R { x: 200., y: 80., w: 80., h: 40. }, R { x: 90., y: 140., w: 20., h: 20. }];

    #[test]
    fn runs_straight_with_nothing_in_the_way() {
        let paths = route(&[connector((200., 100.), (0., 200.))], &[], &BOXES[..1]);
        assert_eq!(points(&paths[0]), [(200., 100.), (0., 200.)]);
    }

    #[test]
    fn bends_around_a_box() {
        let paths = route(&[connector((200., 100.), (0., 200.))], &[], &BOXES);
        assert_eq!(paths[0].len(), 3);
    }

    #[test]
    fn never_bends_onto_an_arrow_shaft() {
        let arrow = (P::new(120., 100.), P::new(180., 100.));
        let paths = route(&[connector((200., 100.), (0., 200.))], &[arrow], &BOXES);
        assert_eq!(points(&paths[0]), [(200., 100.), (100., 200.), (0., 200.)]);
    }

    #[test]
    fn never_bends_where_a_line_passes_through_the_bend() {
        let arrow = (P::new(100., 50.), P::new(100., 150.));
        let paths = route(&[connector((200., 100.), (0., 200.))], &[arrow], &BOXES);
        assert_eq!(points(&paths[0]), [(200., 100.), (100., 200.), (0., 200.)]);
    }

    #[test]
    fn a_dragged_box_lands_where_it_was_dropped_on_every_side() {
        let d = Dims::new(1., &Style::default());
        let b = R::new(300., 40., 120., 50.);
        let text = (b.w - 2. * d.pad_x, b.h - 2. * d.pad_y);
        for (target, side) in [
            (P::new(0., 60.), Side::Right),
            (P::new(600., 60.), Side::Left),
            (P::new(360., 0.), Side::Bottom),
            (P::new(360., 300.), Side::Top),
        ] {
            let c = Callout { target: Target::Point(target), side: Side::Right, anchor: P::new(0., 0.), text: String::new() };
            let (picked, anchor) = c.facing(b, &d);
            assert!(picked == side);
            assert_eq!(Callout { side: picked, anchor, ..c }.box_rect(text, &d), b);
        }
    }

    #[test]
    fn lines_meet_unless_they_only_share_an_end() {
        let p = |x, y| P::new(x, y);
        // Two connectors to the same tip.
        assert!(!meets(&[p(200., 100.), p(0., 200.)], &[p(200., 300.), p(0., 200.)]));
        // One ending on the other's shaft.
        assert!(meets(&[p(200., 100.), p(0., 200.)], &[p(100., 300.), p(100., 150.)]));
        // A line through a bend.
        assert!(meets(&[p(200., 100.), p(100., 100.), p(0., 200.)], &[p(100., 50.), p(100., 150.)]));
        // A shared end that is a bend, not the end, of one of them.
        assert!(meets(&[p(200., 100.), p(100., 100.), p(0., 200.)], &[p(100., 0.), p(100., 100.)]));
        // Running along each other.
        assert!(meets(&[p(200., 100.), p(0., 100.)], &[p(120., 100.), p(180., 100.)]));
        // Clear of each other.
        assert!(!meets(&[p(0., 0.), p(100., 0.)], &[p(0., 10.), p(100., 10.)]));
    }

    #[test]
    fn a_bend_must_cross_fewer_in_all() {
        // Straight crosses one line; each bend crosses one box instead.
        let arrow = (P::new(90., 130.), P::new(110., 170.));
        let boxes = [BOXES[0], R::new(140., 95., 20., 10.), R::new(40., 195., 20., 10.)];
        let paths = route(&[connector((200., 100.), (0., 200.))], &[arrow], &boxes);
        assert_eq!(paths[0].len(), 2);
    }
}
