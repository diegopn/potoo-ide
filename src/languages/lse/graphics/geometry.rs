#[derive(Clone, Copy, Default, Debug, PartialEq)]
pub(super) struct Point {
    pub(super) x: f64,
    pub(super) y: f64,
}

impl Point {
    pub(super) fn new(x: f64, y: f64) -> Result<Self, String> {
        if x.is_finite() && y.is_finite() && x.abs() <= 1e12 && y.abs() <= 1e12 {
            Ok(Self { x, y })
        } else {
            Err("LSE: coordenada gráfica fora dos limites.".into())
        }
    }

    fn transform(self, m: [f64; 6]) -> Result<Self, String> {
        Self::new(
            m[0] * self.x + m[1] * self.y + m[4],
            m[2] * self.x + m[3] * self.y + m[5],
        )
    }
}

#[derive(Clone, Default)]
pub(super) struct Form {
    pub(super) segments: Vec<(Point, Point)>,
    pub(super) end: Point,
}

impl Form {
    pub(super) fn vector(code: &str, end: Point) -> Result<Self, String> {
        let code = code.to_ascii_uppercase();
        // The IDE uses A/C for drawn absolute/connected vectors and E/G for
        // absolute/connected positioning. The host API leaves geometry to us.
        let segments = match code.as_str() {
            "A" | "C" => vec![(Point::default(), end)],
            "E" | "G" => Vec::new(),
            _ => return Err("LSE: VEC requer A, C, E ou G.".into()),
        };
        Ok(Self { segments, end })
    }

    pub(super) fn transform(&self, m: [f64; 6]) -> Result<Self, String> {
        let end = self.end.transform(m)?;
        let segments = self
            .segments
            .iter()
            .map(|&(a, b)| Ok((a.transform(m)?, b.transform(m)?)))
            .collect::<Result<Vec<_>, String>>()?;
        Ok(Self { segments, end })
    }

    pub(super) fn combine(
        &self,
        other: &Self,
        connect: bool,
        limit: usize,
    ) -> Result<Self, String> {
        if self.segments.len().saturating_add(other.segments.len()) > limit {
            return Err("LSE: limite de segmentos gráficos atingido.".into());
        }
        let other = if connect {
            other.transform([1.0, 0.0, 0.0, 1.0, self.end.x, self.end.y])?
        } else {
            other.clone()
        };
        let mut segments = self.segments.clone();
        segments.extend(other.segments);
        Ok(Self {
            segments,
            end: other.end,
        })
    }
}

#[derive(Clone, Copy)]
pub(super) struct Viewport {
    x1: f64,
    y1: f64,
    x2: f64,
    y2: f64,
}

impl Default for Viewport {
    fn default() -> Self {
        Self {
            x1: 0.0,
            y1: 0.0,
            x2: 100.0,
            y2: 100.0,
        }
    }
}

impl Viewport {
    pub(super) fn percent() -> Self {
        Self::default()
    }

    pub(super) fn new(x1: f64, y1: f64, x2: f64, y2: f64) -> Result<Self, String> {
        Point::new(x1, y1)?;
        Point::new(x2, y2)?;
        if x2 <= x1 || y2 <= y1 || x2 - x1 < 1e-9 || y2 - y1 < 1e-9 {
            return Err("LSE: limites de enquadramento inválidos.".into());
        }
        Ok(Self { x1, y1, x2, y2 })
    }

    pub(super) fn pixel_line(
        self,
        a: Point,
        b: Point,
        width: f64,
        height: f64,
        margins: Viewport,
    ) -> Option<(f64, f64, f64, f64)> {
        // Clip in normalized coordinates before sending bounded screen values.
        let x = (a.x - self.x1) / (self.x2 - self.x1);
        let y = (a.y - self.y1) / (self.y2 - self.y1);
        let dx = (b.x - a.x) / (self.x2 - self.x1);
        let dy = (b.y - a.y) / (self.y2 - self.y1);
        let (mut lo, mut hi): (f64, f64) = (0.0, 1.0);
        for (p, q) in [(-dx, x), (dx, 1.0 - x), (-dy, y), (dy, 1.0 - y)] {
            if p == 0.0 {
                if q < 0.0 {
                    return None;
                }
            } else {
                let t = q / p;
                if p < 0.0 {
                    lo = lo.max(t);
                } else {
                    hi = hi.min(t);
                }
                if lo > hi {
                    return None;
                }
            }
        }
        let point = |t: f64| {
            let nx = (x + t * dx).clamp(0.0, 1.0);
            let ny = (y + t * dy).clamp(0.0, 1.0);
            let px = (margins.x1 + nx * (margins.x2 - margins.x1)) / 100.0;
            let py = (margins.y1 + ny * (margins.y2 - margins.y1)) / 100.0;
            (px * (width - 1.0), (1.0 - py) * (height - 1.0))
        };
        let (x1, y1) = point(lo);
        let (x2, y2) = point(hi);
        Some((x1, y1, x2, y2))
    }
}
