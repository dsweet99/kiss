use kiss::{Config, GateConfig};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum ThresholdOp {
    AtMost,
    AtLeast,
    StrictLess,
    Equal,
}

impl ThresholdOp {
    pub(crate) const fn as_str(self) -> &'static str {
        match self {
            Self::AtMost => "<=",
            Self::AtLeast => ">=",
            Self::StrictLess => "<",
            Self::Equal => "==",
        }
    }
}

pub(crate) enum ThresholdValue {
    Usize(fn(&Config, &GateConfig) -> usize),
    F64(fn(&Config, &GateConfig) -> f64),
}

impl ThresholdValue {
    pub(crate) fn format(&self, c: &Config, g: &GateConfig) -> String {
        match self {
            Self::Usize(f) => match f(c, g) {
                usize::MAX => "unlimited".to_string(),
                v => v.to_string(),
            },
            Self::F64(f) => format!("{:.2}", f(c, g)),
        }
    }
}

pub(crate) struct RuleSpec {
    pub(crate) metric: &'static str,
    pub(crate) op: ThresholdOp,
    pub(crate) threshold: ThresholdValue,
    pub(crate) description: &'static str,
}
