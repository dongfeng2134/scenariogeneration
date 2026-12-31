use crate::error::Error;

/// An integer OpenSCENARIO value or a `$`-prefixed parameter expression.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum IntegerValue {
    Number(i64),
    Expression(String),
    Unset,
}

impl IntegerValue {
    pub fn number(value: i64) -> Self {
        Self::Number(value)
    }

    pub fn expression(value: impl Into<String>) -> Self {
        Self::Expression(value.into())
    }

    pub const fn unset() -> Self {
        Self::Unset
    }

    pub fn parse(value: &str) -> Result<Self, Error> {
        if value.starts_with('$') {
            return Ok(Self::expression(value));
        }
        value.trim().parse::<i64>().map(Self::number).map_err(|_| {
            Error::validation(format!(
                "{value} is not a valid type of int input to openscenario, \
                     if a string is used as a int value (parameter or expression), \
                     it should have a $ as the first char."
            ))
        })
    }

    pub fn python_string(&self) -> String {
        match self {
            Self::Number(value) => value.to_string(),
            Self::Expression(value) => value.clone(),
            Self::Unset => "None".to_owned(),
        }
    }
}

/// A numeric OpenSCENARIO value or a `$`-prefixed parameter expression.
///
/// `Unset` preserves the historical Python conversion of `None` to the
/// attribute string `"None"`; it is retained for compatibility, although a
/// valid OpenSCENARIO document normally uses `Number` or `Expression`.
#[derive(Debug, Clone, PartialEq)]
pub enum NumericValue {
    Number(f64),
    Expression(String),
    Unset,
}

// Domain models use value equality for collection/condition identity; NaN is
// retained by `PartialEq` but conditions and containers still need a total
// equality bound.
impl Eq for NumericValue {}

impl NumericValue {
    pub fn number(value: f64) -> Self {
        Self::Number(value)
    }

    pub fn expression(value: impl Into<String>) -> Self {
        Self::Expression(value.into())
    }

    pub const fn unset() -> Self {
        Self::Unset
    }

    pub fn parse(value: &str) -> Result<Self, Error> {
        if value.starts_with('$') {
            return Ok(Self::expression(value));
        }

        let trimmed = value.trim();
        let lower = trimmed.to_ascii_lowercase();
        let parsed = match lower.as_str() {
            "nan" => Some(f64::NAN),
            "inf" | "+inf" | "infinity" | "+infinity" => Some(f64::INFINITY),
            "-inf" | "-infinity" => Some(f64::NEG_INFINITY),
            _ => trimmed.parse::<f64>().ok(),
        };
        parsed
            .map(Self::number)
            .ok_or_else(|| Error::invalid_float(value))
    }

    pub fn python_string(&self) -> String {
        match self {
            Self::Number(value) => python_float_string(*value),
            Self::Expression(value) => value.clone(),
            Self::Unset => "None".to_owned(),
        }
    }

    pub(crate) fn is_truthy(&self) -> bool {
        match self {
            Self::Number(value) => *value != 0.0,
            Self::Expression(value) => !value.is_empty(),
            Self::Unset => false,
        }
    }
}

fn python_float_string(value: f64) -> String {
    if value.is_nan() {
        return "nan".to_owned();
    }
    if value.is_infinite() {
        return if value.is_sign_negative() {
            "-inf".to_owned()
        } else {
            "inf".to_owned()
        };
    }

    let rendered = format!("{value:?}");
    if let Some((mantissa, exponent)) = rendered.split_once('e') {
        if let Ok(exponent) = exponent.parse::<i32>() {
            let mantissa = mantissa.strip_suffix(".0").unwrap_or(mantissa);
            return format!("{mantissa}e{exponent:+03}");
        }
        return rendered;
    }
    rendered
}

#[cfg(test)]
mod tests {
    use super::NumericValue;

    #[test]
    fn formats_numbers_like_python_str() {
        assert_eq!(NumericValue::number(1.0).python_string(), "1.0");
        assert_eq!(NumericValue::number(-0.0).python_string(), "-0.0");
        assert_eq!(
            NumericValue::number(0.123456789).python_string(),
            "0.123456789"
        );
        assert_eq!(NumericValue::number(1e20).python_string(), "1e+20");
        assert_eq!(NumericValue::number(1e-5).python_string(), "1e-05");
        assert_eq!(NumericValue::number(f64::INFINITY).python_string(), "inf");
        assert_eq!(NumericValue::number(f64::NAN).python_string(), "nan");
    }

    #[test]
    fn preserves_expressions_and_unset_compatibility() {
        assert_eq!(NumericValue::expression("$steer").python_string(), "$steer");
        assert_eq!(NumericValue::unset().python_string(), "None");
    }
}
