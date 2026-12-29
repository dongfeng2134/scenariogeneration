use std::fmt;

use crate::error::Error;

use super::diagnostics::Warning;
use super::version::OpenScenarioVersion;
use super::versioned_enum::VersionedEnum;

const PARAMETER_TYPE_NAMES: &[&str] = &[
    "integer",
    "int",
    "double",
    "string",
    "unsignedInt",
    "unsignedShort",
    "boolean",
    "dateTime",
];

/// Version-aware OpenSCENARIO `ParameterType`.
#[derive(Debug, Clone)]
pub struct ParameterType(VersionedEnum);

impl ParameterType {
    pub fn integer() -> Self {
        Self(VersionedEnum::defined(
            "ParameterType",
            "integer",
            0,
            1,
            Some("int"),
        ))
    }

    pub fn int() -> Self {
        Self(VersionedEnum::defined("ParameterType", "int", 2, 4, None))
    }

    pub fn double() -> Self {
        Self(VersionedEnum::defined(
            "ParameterType",
            "double",
            0,
            4,
            None,
        ))
    }

    pub fn string() -> Self {
        Self(VersionedEnum::defined(
            "ParameterType",
            "string",
            0,
            4,
            None,
        ))
    }

    pub fn unsigned_int() -> Self {
        Self(VersionedEnum::defined(
            "ParameterType",
            "unsignedInt",
            0,
            4,
            None,
        ))
    }

    pub fn unsigned_short() -> Self {
        Self(VersionedEnum::defined(
            "ParameterType",
            "unsignedShort",
            0,
            4,
            None,
        ))
    }

    pub fn boolean() -> Self {
        Self(VersionedEnum::defined(
            "ParameterType",
            "boolean",
            0,
            4,
            None,
        ))
    }

    pub fn date_time() -> Self {
        Self(VersionedEnum::defined(
            "ParameterType",
            "dateTime",
            0,
            4,
            None,
        ))
    }

    pub fn parse(value: &str) -> Result<Self, Error> {
        VersionedEnum::parsed("ParameterType", value, PARAMETER_TYPE_NAMES).map(Self)
    }

    pub fn from_semantic_name(value: &str) -> Result<Self, Error> {
        match value {
            "integer" => Ok(Self::integer()),
            "int" => Ok(Self::int()),
            "double" => Ok(Self::double()),
            "string" => Ok(Self::string()),
            "unsignedInt" => Ok(Self::unsigned_int()),
            "unsignedShort" => Ok(Self::unsigned_short()),
            "boolean" => Ok(Self::boolean()),
            "dateTime" => Ok(Self::date_time()),
            value if value.starts_with('$') => Self::parse(value),
            value => Err(Error::invalid_enum("ParameterType", value)),
        }
    }

    pub fn wire_name(&self, version: OpenScenarioVersion) -> Result<(&str, Vec<Warning>), Error> {
        self.0.wire_name(version)
    }

    pub fn raw_name(&self) -> &str {
        self.0.raw_name()
    }
}

impl PartialEq for ParameterType {
    fn eq(&self, other: &Self) -> bool {
        self.0 == other.0
    }
}

impl Eq for ParameterType {}

impl fmt::Display for ParameterType {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(self.raw_name())
    }
}

const RULE_NAMES: &[&str] = &[
    "greaterThan",
    "lessThan",
    "equalTo",
    "greaterOrEqual",
    "lessOrEqual",
    "notEqualTo",
];

/// Version-aware OpenSCENARIO constraint rule.
#[derive(Debug, Clone)]
pub struct Rule(VersionedEnum);

impl Rule {
    pub fn greater_than() -> Self {
        Self(VersionedEnum::defined("Rule", "greaterThan", 0, 4, None))
    }

    pub fn less_than() -> Self {
        Self(VersionedEnum::defined("Rule", "lessThan", 0, 4, None))
    }

    pub fn equal_to() -> Self {
        Self(VersionedEnum::defined("Rule", "equalTo", 0, 4, None))
    }

    pub fn greater_or_equal() -> Self {
        Self(VersionedEnum::defined("Rule", "greaterOrEqual", 1, 4, None))
    }

    pub fn less_or_equal() -> Self {
        Self(VersionedEnum::defined("Rule", "lessOrEqual", 1, 4, None))
    }

    pub fn not_equal_to() -> Self {
        Self(VersionedEnum::defined("Rule", "notEqualTo", 1, 4, None))
    }

    pub fn parse(value: &str) -> Result<Self, Error> {
        VersionedEnum::parsed("Rule", value, RULE_NAMES).map(Self)
    }

    pub fn wire_name(&self, version: OpenScenarioVersion) -> Result<(&str, Vec<Warning>), Error> {
        self.0.wire_name(version)
    }

    pub fn raw_name(&self) -> &str {
        self.0.raw_name()
    }
}

impl PartialEq for Rule {
    fn eq(&self, other: &Self) -> bool {
        self.0 == other.0
    }
}

impl Eq for Rule {}

impl fmt::Display for Rule {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(self.raw_name())
    }
}

const OBJECT_TYPE_NAMES: &[&str] = &["pedestrian", "vehicle", "miscellaneous", "external"];

/// Version-aware selection of entity types.
#[derive(Debug, Clone)]
pub struct ObjectType(VersionedEnum);

impl ObjectType {
    pub fn pedestrian() -> Self {
        Self(VersionedEnum::defined(
            "ObjectType",
            "pedestrian",
            0,
            4,
            None,
        ))
    }

    pub fn vehicle() -> Self {
        Self(VersionedEnum::defined("ObjectType", "vehicle", 0, 4, None))
    }

    pub fn miscellaneous() -> Self {
        Self(VersionedEnum::defined(
            "ObjectType",
            "miscellaneous",
            0,
            4,
            None,
        ))
    }

    pub fn external() -> Self {
        Self(VersionedEnum::defined("ObjectType", "external", 1, 4, None))
    }

    pub fn parse(value: &str) -> Result<Self, Error> {
        VersionedEnum::parsed("ObjectType", value, OBJECT_TYPE_NAMES).map(Self)
    }

    pub fn from_semantic_name(value: &str) -> Result<Self, Error> {
        match value {
            "pedestrian" => Ok(Self::pedestrian()),
            "vehicle" => Ok(Self::vehicle()),
            "miscellaneous" => Ok(Self::miscellaneous()),
            "external" => Ok(Self::external()),
            value if value.starts_with('$') => Self::parse(value),
            value => Err(Error::invalid_enum("ObjectType", value)),
        }
    }

    pub fn wire_name(&self, version: OpenScenarioVersion) -> Result<(&str, Vec<Warning>), Error> {
        self.0.wire_name(version)
    }

    pub fn raw_name(&self) -> &str {
        self.0.raw_name()
    }
}

impl PartialEq for ObjectType {
    fn eq(&self, other: &Self) -> bool {
        self.0 == other.0
    }
}

impl Eq for ObjectType {}

impl fmt::Display for ObjectType {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(self.raw_name())
    }
}
