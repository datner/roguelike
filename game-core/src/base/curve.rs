//! A number by floor (docs/plans/strata.md).

use serde::Deserialize;

/// A number by floor (docs/plans/strata.md): a bare number is the same on every floor; a curve is
/// points `(floor, value)`, strictly increasing by floor. Zero before the first point, the last
/// value after the last, and between two points the straight line rounded to nearest, halves up,
/// in integer arithmetic so a floor is the same on every machine.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(untagged)]
pub enum Amount {
    Flat(u32),
    Curve(Vec<(u32, u32)>),
}

impl Default for Amount {
    fn default() -> Self {
        Amount::Flat(0)
    }
}

impl Amount {
    /// The value on `floor`.
    pub fn at(&self, floor: u32) -> u32 {
        let points = match self {
            Amount::Flat(value) => return *value,
            Amount::Curve(points) => points,
        };
        let (Some(&(first, _)), Some(&(last, end))) = (points.first(), points.last()) else {
            return 0;
        };
        if floor < first {
            return 0;
        }
        if floor >= last {
            return end;
        }
        for pair in points.windows(2) {
            let ((x0, a), (x1, b)) = (pair[0], pair[1]);
            if floor >= x0 && floor <= x1 {
                let (x0, x1, a, b, f) = (
                    u64::from(x0),
                    u64::from(x1),
                    u64::from(a),
                    u64::from(b),
                    u64::from(floor),
                );
                let span = x1 - x0;
                let sum = a * (x1 - f) + b * (f - x0);
                return u32::try_from((sum * 2 + span) / (2 * span)).unwrap_or(u32::MAX);
            }
        }
        end
    }

    /// Whether it is a flat number or a curve with at least one point, floors strictly increasing.
    pub fn check(&self) -> Result<(), &'static str> {
        match self {
            Amount::Flat(_) => Ok(()),
            Amount::Curve(points) if points.is_empty() => Err("a curve needs at least one point"),
            Amount::Curve(points) if points.windows(2).any(|pair| pair[0].0 >= pair[1].0) => {
                Err("a curve's floors must be strictly increasing")
            }
            Amount::Curve(_) => Ok(()),
        }
    }
}

impl From<u32> for Amount {
    fn from(value: u32) -> Self {
        Amount::Flat(value)
    }
}
