use xsd_schema::SchemaSet;
use xsd_schema::validation::{
    CollectingValidationSink, SchemaValidator, SchemaValidity, ValidationFlags, drive_quick_xml,
};

use crate::error::Error;

pub(crate) fn validate_instance(schema: &SchemaSet, xml: &str) -> Result<bool, Error> {
    let validator = SchemaValidator::new(schema, ValidationFlags::default());
    let (mut errors, mut warnings) = (Vec::new(), Vec::new());
    let mut runtime = validator.start_run(CollectingValidationSink {
        errors: &mut errors,
        warnings: &mut warnings,
    });
    let outcome = drive_quick_xml(xml.as_bytes(), &mut runtime, schema)
        .map_err(|error| Error::xml(format!("failed to validate XML: {error}")))?;
    drop(runtime);
    Ok(errors.is_empty() && outcome.root_validity == Some(SchemaValidity::Valid))
}
