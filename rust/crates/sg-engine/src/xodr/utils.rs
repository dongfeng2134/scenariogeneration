use crate::xosc::NumericValue;

use super::enumerations::{RawDataPostProcessing, RawDataSource};
use super::xml::XmlElement;

pub(crate) fn float_string(value: f64) -> String {
    NumericValue::number(value).python_string()
}

pub fn coeffs_for_poly3(
    length: f64,
    lane_offset: f64,
    zero_start: bool,
    lane_width_end: Option<f64>,
) -> (f64, f64, f64, f64) {
    let start_heading = 0.0;
    let end_heading = 0.0;
    let start = if zero_start { 0.0 } else { lane_offset };
    let end = lane_width_end.unwrap_or(if zero_start { lane_offset } else { 0.0 });

    // Cubic Hermite interpolation with zero derivatives at both ends.
    let d = 2.0 * (start - end) / length.powi(3);
    let c = (end - start - d * length.powi(3)) / length.powi(2);
    let b = start_heading - end_heading;
    (start, b, c, d)
}

/// Common OpenDRIVE metadata inherited by nearly every element.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct XodrBase {
    user_data: Vec<UserData>,
    data_quality: Option<DataQuality>,
}

impl XodrBase {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn add_userdata(&mut self, userdata: UserData) {
        self.user_data.push(userdata);
    }

    pub fn add_dataquality(&mut self, dataquality: DataQuality) {
        self.data_quality = Some(dataquality);
    }

    pub fn user_data(&self) -> &[UserData] {
        &self.user_data
    }

    pub fn data_quality(&self) -> Option<&DataQuality> {
        self.data_quality.as_ref()
    }

    pub(crate) fn append_to(&self, element: &mut XmlElement) {
        for user_data in &self.user_data {
            element.add_child(user_data.to_element());
        }
        if let Some(data_quality) = &self.data_quality {
            element.add_child(data_quality.to_element());
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UserData {
    code: String,
    value: Option<String>,
    content: Vec<XmlElement>,
}

impl UserData {
    pub fn new(code: impl Into<String>, value: Option<impl Into<String>>) -> Self {
        Self {
            code: code.into(),
            value: value.map(Into::into),
            content: Vec::new(),
        }
    }

    pub fn add_content(&mut self, content: XmlElement) {
        self.content.push(content);
    }

    pub fn code(&self) -> &str {
        &self.code
    }

    pub fn value(&self) -> Option<&str> {
        self.value.as_deref()
    }

    pub fn content(&self) -> &[XmlElement] {
        &self.content
    }

    pub fn to_element(&self) -> XmlElement {
        let mut element = XmlElement::new("userData").attr("code", self.code.clone());
        if let Some(value) = &self.value {
            element.add_attr("value", value.clone());
        }
        for content in &self.content {
            element.add_child(content.clone());
        }
        element
    }
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct DataQuality {
    date: Option<String>,
    post_processing: Option<RawDataPostProcessing>,
    source: Option<RawDataSource>,
    post_processing_comment: Option<String>,
    source_comment: Option<String>,
    xy_abs: Option<f64>,
    xy_rel: Option<f64>,
    z_abs: Option<f64>,
    z_rel: Option<f64>,
}

impl DataQuality {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn add_raw_data_info(
        &mut self,
        date: impl Into<String>,
        post_processing: RawDataPostProcessing,
        source: RawDataSource,
        post_processing_comment: Option<impl Into<String>>,
        source_comment: Option<impl Into<String>>,
    ) {
        self.date = Some(date.into());
        self.post_processing = Some(post_processing);
        self.source = Some(source);
        self.post_processing_comment = post_processing_comment.map(Into::into);
        self.source_comment = source_comment.map(Into::into);
    }

    pub fn add_error(&mut self, xy_abs: f64, xy_rel: f64, z_abs: f64, z_rel: f64) {
        self.xy_abs = Some(xy_abs);
        self.xy_rel = Some(xy_rel);
        self.z_abs = Some(z_abs);
        self.z_rel = Some(z_rel);
    }

    pub fn date(&self) -> Option<&str> {
        self.date.as_deref()
    }

    pub fn post_processing(&self) -> Option<RawDataPostProcessing> {
        self.post_processing
    }

    pub fn source(&self) -> Option<RawDataSource> {
        self.source
    }

    pub fn post_processing_comment(&self) -> Option<&str> {
        self.post_processing_comment.as_deref()
    }

    pub fn source_comment(&self) -> Option<&str> {
        self.source_comment.as_deref()
    }

    pub fn xy_abs(&self) -> Option<f64> {
        self.xy_abs
    }

    pub fn xy_rel(&self) -> Option<f64> {
        self.xy_rel
    }

    pub fn z_abs(&self) -> Option<f64> {
        self.z_abs
    }

    pub fn z_rel(&self) -> Option<f64> {
        self.z_rel
    }

    pub fn to_element(&self) -> XmlElement {
        let mut element = XmlElement::new("dataQuality");
        if let (Some(date), Some(post_processing), Some(source)) =
            (&self.date, &self.post_processing, &self.source)
        {
            let mut raw = XmlElement::new("rawData")
                .attr("date", date.clone())
                .attr("postProcessing", post_processing.as_str())
                .attr("source", source.as_str());
            if let Some(comment) = &self.post_processing_comment {
                raw.add_attr("postProcessingComment", comment.clone());
            }
            if let Some(comment) = &self.source_comment {
                raw.add_attr("sourceComment", comment.clone());
            }
            element.add_child(raw);
        }
        if let (Some(xy_abs), Some(xy_rel), Some(z_abs), Some(z_rel)) =
            (self.xy_abs, self.xy_rel, self.z_abs, self.z_rel)
        {
            element.add_child(
                XmlElement::new("error")
                    .attr("xyAbsolute", float_string(xy_abs))
                    .attr("xyRelative", float_string(xy_rel))
                    .attr("zAbsolute", float_string(z_rel))
                    .attr("zRelative", float_string(z_rel)),
            );
            let _ = z_abs;
        }
        element
    }
}
