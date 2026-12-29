use crate::error::{Error, ErrorCode};

use super::diagnostics::Warning;
use super::version::OpenScenarioVersion;

const LATEST_MINOR: i32 = 4;

#[derive(Debug, Clone)]
pub(crate) struct VersionedEnum {
    class_name: &'static str,
    name: String,
    min_minor: i32,
    max_minor: i32,
    replacement: Option<&'static str>,
}

impl VersionedEnum {
    pub(crate) fn defined(
        class_name: &'static str,
        name: &'static str,
        min_minor: i32,
        max_minor: i32,
        replacement: Option<&'static str>,
    ) -> Self {
        Self {
            class_name,
            name: name.to_owned(),
            min_minor,
            max_minor,
            replacement,
        }
    }

    pub(crate) fn parsed(
        class_name: &'static str,
        value: &str,
        allowed: &[&str],
    ) -> Result<Self, Error> {
        let valid = allowed.contains(&value) || value.starts_with('$');
        if !valid {
            return Err(Error::invalid_enum(class_name, value));
        }
        Ok(Self {
            class_name,
            name: value.to_owned(),
            min_minor: 0,
            max_minor: LATEST_MINOR,
            replacement: None,
        })
    }

    pub(crate) fn wire_name(
        &self,
        version: OpenScenarioVersion,
    ) -> Result<(&str, Vec<Warning>), Error> {
        if self.min_minor > version.minor() {
            return Err(Error::new(
                ErrorCode::VersionFeature,
                format!(
                    "{}.{} is not part of OpenSCENARIO V{}.{}, was introduced in V{}.{}",
                    self.class_name,
                    self.name,
                    version.major(),
                    version.minor(),
                    version.major(),
                    self.min_minor
                ),
            ));
        }

        if self.max_minor < version.minor() {
            let message = format!(
                "{}.{} is not part of OpenSCENARIO V{}.{}, was deprecated in V{}.{}",
                self.class_name,
                self.name,
                version.major(),
                version.minor(),
                version.major(),
                self.max_minor
            );
            if let Some(replacement) = self.replacement {
                return Ok((
                    &self.name,
                    vec![Warning::deprecated(format!(
                        "{message} and replaced with: {replacement}"
                    ))],
                ));
            }
            return Err(Error::new(ErrorCode::VersionFeature, message));
        }

        Ok((&self.name, Vec::new()))
    }

    pub(crate) fn raw_name(&self) -> &str {
        &self.name
    }
}

impl PartialEq for VersionedEnum {
    fn eq(&self, other: &Self) -> bool {
        self.class_name == other.class_name && self.name == other.name
    }
}

impl Eq for VersionedEnum {}
