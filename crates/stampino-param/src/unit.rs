//! Units of length (ARCHITECTURE.md §4.4, ADR-0019, amended 2026-11-22): a closed set, each
//! with its symbol and its factor to the metre. A graph carries one.

/// A unit of length a graph is written in.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Unit {
    /// 10⁻⁶ m.
    Micrometre,
    /// 10⁻³ m.
    Millimetre,
    /// 10⁻² m.
    Centimetre,
    /// The metre.
    Metre,
    /// 0.0254 m, exactly by definition.
    Inch,
}

impl Unit {
    /// Every unit, in the order of their factors.
    pub const ALL: [Self; 5] =
        [Self::Micrometre, Self::Millimetre, Self::Centimetre, Self::Inch, Self::Metre];

    /// Its symbol, in ASCII: what brodo's `GridMeta::unit` holds, and what a graph's
    /// canonical form writes.
    #[must_use]
    pub const fn symbol(self) -> &'static str {
        match self {
            Self::Micrometre => "um",
            Self::Millimetre => "mm",
            Self::Centimetre => "cm",
            Self::Metre => "m",
            Self::Inch => "in",
        }
    }

    /// The unit whose symbol is `symbol`, if any.
    #[must_use]
    pub fn from_symbol(symbol: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|unit| unit.symbol() == symbol)
    }

    /// One of it, in metres: the nearest `f64` to its definition.
    #[must_use]
    pub const fn metres(self) -> f64 {
        match self {
            Self::Micrometre => 1e-6,
            Self::Millimetre => 1e-3,
            Self::Centimetre => 1e-2,
            Self::Metre => 1.0,
            Self::Inch => 0.0254,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::Unit;

    #[test]
    fn each_unit_has_its_symbol_and_factor() {
        let cases = [
            (Unit::Micrometre, "um", 0.000_001),
            (Unit::Millimetre, "mm", 0.001),
            (Unit::Centimetre, "cm", 0.01),
            (Unit::Metre, "m", 1.0),
            (Unit::Inch, "in", 0.0254),
        ];
        for (unit, symbol, metres) in cases {
            assert_eq!(unit.symbol(), symbol, "{unit:?}");
            assert_eq!(Unit::from_symbol(symbol), Some(unit), "{symbol}");
            assert_eq!(unit.metres().to_bits(), f64::to_bits(metres), "{unit:?}");
        }
        assert_eq!(Unit::from_symbol("ft"), None);
    }
}
