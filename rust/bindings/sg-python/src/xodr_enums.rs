use std::collections::hash_map::DefaultHasher;
use std::hash::{Hash, Hasher};

use pyo3::exceptions::PyTypeError;
use pyo3::prelude::*;
use pyo3::sync::PyOnceLock;
use pyo3::types::{PyList, PyModule};
use sg_engine::xodr::*;

macro_rules! py_xodr_enum {
    (@common
        $py:ident, $core:ty, $label:literal,
        [$(($attr:ident, $pyname:literal, $variant:ident)),+ $(,)?]
    ) => {
        #[pyclass(name = $label, module = "scenariogeneration.xodr.enumerations")]
        #[derive(Clone, Copy)]
        pub(crate) struct $py {
            pub(crate) inner: $core,
        }

        impl From<$core> for $py {
            fn from(inner: $core) -> Self {
                Self { inner }
            }
        }

        #[pymethods]
        impl $py {
            $(
                #[classattr]
                #[pyo3(name = $pyname)]
                fn $attr() -> Self {
                    Self {
                        inner: <$core>::$variant,
                    }
                }
            )+

            #[getter]
            fn name(&self) -> &'static str {
                match self.inner {
                    $(<$core>::$variant => $pyname,)+
                }
            }

            fn __str__(&self) -> String {
                format!("{}.{}", $label, self.name())
            }

            fn __repr__(&self) -> String {
                format!("<{}.{}: {}>", $label, self.name(), self.inner.as_str())
            }

            fn __eq__(&self, other: &Bound<'_, PyAny>) -> bool {
                other
                    .extract::<PyRef<'_, Self>>()
                    .map(|other| self.inner == other.inner)
                    .unwrap_or(false)
            }

            fn __hash__(&self) -> isize {
                let mut hasher = DefaultHasher::new();
                self.inner.as_str().hash(&mut hasher);
                hasher.finish() as isize
            }
        }
    };

    (
        $py:ident, $core:ty, $label:literal, @no_conversion,
        $variants:tt
    ) => {
        py_xodr_enum!(@common $py, $core, $label, $variants);
    };

    (
        $py:ident, $core:ty, $label:literal, $from_any:ident,
        [$(($attr:ident, $pyname:literal, $variant:ident)),+ $(,)?]
    ) => {
        py_xodr_enum!(
            @common
            $py, $core, $label,
            [$(($attr, $pyname, $variant)),+]
        );

        pub(crate) fn $from_any(value: &Bound<'_, PyAny>) -> PyResult<$core> {
            if let Ok(value) = value.extract::<PyRef<'_, $py>>() {
                return Ok(value.inner);
            }
            if let Ok(name) = value
                .getattr("name")
                .and_then(|name| name.extract::<String>())
            {
                $(
                    if name == $pyname {
                        return Ok(<$core>::$variant);
                    }
                )+
            }
            if let Ok(value) = value.extract::<String>() {
                $(
                    if value == $pyname || value == <$core>::$variant.as_str() {
                        return Ok(<$core>::$variant);
                    }
                )+
                return Err(PyTypeError::new_err(format!(
                    "{value} is not a valid string input for Enumeration type {}",
                    $label
                )));
            }
            Err(PyTypeError::new_err(format!(
                "{} is not a valid input for Enumeration type {}",
                crate::xosc_parameters::python_string(value)?,
                $label
            )))
        }
    };
}

py_xodr_enum!(
    PyTrafficRule,
    TrafficRule,
    "TrafficRule",
    traffic_rule_from_any,
    [(rht, "RHT", Rht), (lht, "LHT", Lht), (none, "none", None)]
);
py_xodr_enum!(
    PyMarkRule,
    MarkRule,
    "MarkRule",
    mark_rule_from_any,
    [
        (no_passing, "no_passing", NoPassing),
        (caution, "caution", Caution),
        (none, "none", None),
    ]
);
py_xodr_enum!(
    PyCrossSectionProfileType,
    CrossSectionProfileType,
    "CrossSectionProfileType",
    cross_section_profile_type_from_any,
    [
        (constant, "constant", Constant),
        (linear, "linear", Linear),
        (quadratic, "quadratic", Quadratic),
        (cubic, "cubic", Cubic),
    ]
);
py_xodr_enum!(
    PyStripMode,
    StripMode,
    "StripMode",
    strip_mode_from_any,
    [
        (independent, "independent", Independent),
        (relative, "relative", Relative),
    ]
);
py_xodr_enum!(
    PyLaneAccessRule,
    LaneAccessRule,
    "LaneAccessRule",
    lane_access_rule_from_any,
    [(allow, "allow", Allow), (deny, "deny", Deny)]
);
py_xodr_enum!(
    PyPersonCategory,
    PersonCategory,
    "PersonCategory",
    person_category_from_any,
    [(pedestrian, "pedestrian", Pedestrian)]
);
py_xodr_enum!(
    PyVehicleCategory,
    VehicleCategory,
    "VehicleCategory",
    vehicle_category_from_any,
    [
        (bicycle, "bicycle", Bicycle),
        (car, "car", Car),
        (semi_trailer, "semiTrailer", SemiTrailer),
        (trailer, "trailer", Trailer),
        (train, "train", Train),
        (tram, "tram", Tram),
        (van, "van", Van),
        (bus, "bus", Bus),
        (heavy_truck, "heavyTruck", HeavyTruck),
        (
            micro_mobility_device,
            "microMobilityDevice",
            MicroMobilityDevice
        ),
        (motorcycle, "motorcycle", Motorcycle),
        (other, "other", Other),
        (land_vehicle, "landVehicle", LandVehicle),
        (semi_tractor, "semiTractor", SemiTractor),
        (standup_scooter, "standupScooter", StandupScooter),
        (work_machine, "workMachine", WorkMachine),
    ]
);
py_xodr_enum!(
    PySignalLaneSemantic,
    SignalLaneSemantic,
    "SignalLaneSemantic",
    signal_lane_semantic_from_any,
    [
        (no_overtake_cars, "noOvertakeCars", NoOvertakeCars),
        (no_overtake_cars_end, "noOvertakeCarsEnd", NoOvertakeCarsEnd),
        (no_overtake_trucks, "noOvertakeTrucks", NoOvertakeTrucks),
        (
            no_overtake_trucks_end,
            "noOvertakeTrucksEnd",
            NoOvertakeTrucksEnd
        ),
        (
            priority_over_oncoming,
            "priorityOverOncoming",
            PriorityOverOncoming
        ),
        (roundabout, "roundabout", Roundabout),
        (yield_for_oncoming, "yieldForOncoming", YieldForOncoming),
        (other, "other", Other),
    ]
);
py_xodr_enum!(
    PySignalRestrictionType,
    SignalRestrictionType,
    "SignalRestrictionType",
    @no_conversion,
    [
        (prohibited, "prohibited", Prohibited),
        (
            supplementary_allows,
            "supplementaryAllows",
            SupplementaryAllows
        ),
        (
            supplementary_prohibits,
            "supplementaryProhibits",
            SupplementaryProhibits
        ),
    ]
);
py_xodr_enum!(
    PyLaneLayer,
    LaneLayer,
    "LaneLayer",
    lane_layer_from_any,
    [
        (permanent, "permanent", Permanent),
        (temporary, "temporary", Temporary),
    ]
);
py_xodr_enum!(
    PyLaneType,
    LaneType,
    "LaneType",
    lane_type_from_any,
    [
        (none, "none", None),
        (driving, "driving", Driving),
        (stop, "stop", Stop),
        (shoulder, "shoulder", Shoulder),
        (biking, "biking", Biking),
        (walking, "walking", Walking),
        (sidewalk, "sidewalk", Sidewalk),
        (curb, "curb", Curb),
        (border, "border", Border),
        (restricted, "restricted", Restricted),
        (parking, "parking", Parking),
        (bidirectional, "bidirectional", Bidirectional),
        (median, "median", Median),
        (special1, "special1", Special1),
        (special2, "special2", Special2),
        (special3, "special3", Special3),
        (road_works, "roadWorks", RoadWorks),
        (tram, "tram", Tram),
        (rail, "rail", Rail),
        (entry, "entry", Entry),
        (exit, "exit", Exit),
        (off_ramp, "offRamp", OffRamp),
        (on_ramp, "onRamp", OnRamp),
        (connecting_ramp, "connectingRamp", ConnectingRamp),
        (bus, "bus", Bus),
        (taxi, "taxi", Taxi),
        (hov, "HOV", Hov),
        (mwy_entry, "mwyEntry", MwyEntry),
        (mwy_exit, "mwyExit", MwyExit),
        (shared, "shared", Shared),
        (slip_lane, "slipLane", SlipLane),
    ]
);
py_xodr_enum!(
    PyRoadMarkColor,
    RoadMarkColor,
    "RoadMarkColor",
    road_mark_color_from_any,
    [
        (standard, "standard", Standard),
        (blue, "blue", Blue),
        (green, "green", Green),
        (red, "red", Red),
        (white, "white", White),
        (yellow, "yellow", Yellow),
        (orange, "orange", Orange),
        (black, "black", Black),
    ]
);
py_xodr_enum!(
    PyRoadMarkWeight,
    RoadMarkWeight,
    "RoadMarkWeight",
    road_mark_weight_from_any,
    [(standard, "standard", Standard), (bold, "bold", Bold),]
);
py_xodr_enum!(
    PyRoadMarkType,
    RoadMarkType,
    "RoadMarkType",
    road_mark_type_from_any,
    [
        (none, "none", None),
        (solid, "solid", Solid),
        (broken, "broken", Broken),
        (solid_solid, "solid_solid", SolidSolid),
        (solid_broken, "solid_broken", SolidBroken),
        (broken_solid, "broken_solid", BrokenSolid),
        (broken_broken, "broken_broken", BrokenBroken),
        (botts_dots, "botts_dots", BottsDots),
        (grass, "grass", Grass),
        (curb, "curb", Curb),
        (custom, "custom", Custom),
        (edge, "edge", Edge),
    ]
);
py_xodr_enum!(
    PyRoadType,
    RoadType,
    "RoadType",
    road_type_from_any,
    [
        (unknown, "unknown", Unknown),
        (rural, "rural", Rural),
        (motorway, "motorway", Motorway),
        (town, "town", Town),
        (low_speed, "lowSpeed", LowSpeed),
        (pedestrian, "pedestrian", Pedestrian),
        (bicycle, "bicycle", Bicycle),
        (town_expressway, "townExpressway", TownExpressway),
        (town_collector, "townCollector", TownCollector),
        (town_arterial, "townArterial", TownArterial),
        (town_private, "townPrivate", TownPrivate),
        (town_local, "townLocal", TownLocal),
        (town_play_street, "townPlayStreet", TownPlayStreet),
    ]
);
py_xodr_enum!(
    PyLaneChange,
    LaneChange,
    "LaneChange",
    lane_change_from_any,
    [
        (increase, "increase", Increase),
        (decrease, "decrease", Decrease),
        (both, "both", Both),
        (none, "none", None),
    ]
);
py_xodr_enum!(
    PyElementType,
    ElementType,
    "ElementType",
    element_type_from_any,
    [(road, "road", Road), (junction, "junction", Junction)]
);
py_xodr_enum!(
    PyContactPoint,
    ContactPoint,
    "ContactPoint",
    contact_point_from_any,
    [(start, "start", Start), (end, "end", End)]
);
py_xodr_enum!(
    PyCRGMode,
    CrgMode,
    "CRGMode",
    crg_mode_from_any,
    [
        (attached, "attached", Attached),
        (attached0, "attached0", Attached0),
        (genuine, "genuine", Genuine),
        (global_, "global_", Global),
    ]
);
py_xodr_enum!(
    PyCRGPurpose,
    CrgPurpose,
    "CRGPurpose",
    crg_purpose_from_any,
    [
        (elevation, "elevation", Elevation),
        (friction, "friction", Friction),
    ]
);
py_xodr_enum!(
    PyDirection,
    Direction,
    "Direction",
    direction_from_any,
    [(same, "same", Same), (opposite, "opposite", Opposite)]
);
py_xodr_enum!(
    PyOrientation,
    Orientation,
    "Orientation",
    orientation_from_any,
    [
        (positive, "positive", Positive),
        (negative, "negative", Negative),
        (none, "none", None),
    ]
);
py_xodr_enum!(
    PyObjectType,
    ObjectType,
    "ObjectType",
    @no_conversion,
    [
        (none, "none", None),
        (obstacle, "obstacle", Obstacle),
        (car, "car", Car),
        (pole, "pole", Pole),
        (tree, "tree", Tree),
        (vegetation, "vegetation", Vegetation),
        (barrier, "barrier", Barrier),
        (building, "building", Building),
        (parking_space, "parkingSpace", ParkingSpace),
        (patch, "patch", Patch),
        (railing, "railing", Railing),
        (traffic_island, "trafficIsland", TrafficIsland),
        (crosswalk, "crosswalk", Crosswalk),
        (street_lamp, "streetLamp", StreetLamp),
        (gantry, "gantry", Gantry),
        (sound_barrier, "soundBarrier", SoundBarrier),
        (van, "van", Van),
        (bus, "bus", Bus),
        (trailer, "trailer", Trailer),
        (bike, "bike", Bike),
        (motorbike, "motorbike", Motorbike),
        (tram, "tram", Tram),
        (train, "train", Train),
        (pedestrian, "pedestrian", Pedestrian),
        (wind, "wind", Wind),
        (road_mark, "roadMark", RoadMark),
        (road_surface, "roadSurface", RoadSurface),
    ]
);
py_xodr_enum!(
    PyTunnelType,
    TunnelType,
    "TunnelType",
    tunnel_type_from_any,
    [
        (standard, "standard", Standard),
        (underpass, "underpass", Underpass),
    ]
);
py_xodr_enum!(
    PyDynamic,
    Dynamic,
    "Dynamic",
    dynamic_from_any,
    [(yes, "yes", Yes), (no, "no", No)]
);
py_xodr_enum!(
    PyRoadSide,
    RoadSide,
    "RoadSide",
    road_side_from_any,
    [
        (both, "both", Both),
        (left, "left", Left),
        (right, "right", Right),
    ]
);
py_xodr_enum!(
    PyJunctionGroupType,
    JunctionGroupType,
    "JunctionGroupType",
    junction_group_type_from_any,
    [
        (roundabout, "roundabout", Roundabout),
        (unknown, "unknown", Unknown),
        (complex_junction, "complexJunction", ComplexJunction),
        (
            highway_interchange,
            "highwayInterchange",
            HighwayInterchange
        ),
    ]
);
py_xodr_enum!(
    PyJunctionType,
    JunctionType,
    "JunctionType",
    junction_type_from_any,
    [
        (default, "default", Default),
        (virtual_, "virtual", Virtual),
        (direct, "direct", Direct),
        (crossing, "crossing", Crossing),
    ]
);
py_xodr_enum!(
    PyFillType,
    FillType,
    "FillType",
    fill_type_from_any,
    [
        (asphalt, "asphalt", Asphalt),
        (cobble, "cobble", Cobble),
        (concrete, "concrete", Concrete),
        (grass, "grass", Grass),
        (gravel, "gravel", Gravel),
        (pavement, "pavement", Pavement),
        (soil, "soil", Soil),
        (paint, "paint", Paint),
    ]
);
py_xodr_enum!(
    PyAccess,
    Access,
    "Access",
    access_from_any,
    [
        (all, "all", All),
        (bus, "bus", Bus),
        (car, "car", Car),
        (electric, "electric", Electric),
        (handicapped, "handicapped", Handicapped),
        (residents, "residents", Residents),
        (truck, "truck", Truck),
        (woman, "woman", Woman),
    ]
);
py_xodr_enum!(
    PyRawDataPostProcessing,
    RawDataPostProcessing,
    "RawDataPostProcessing",
    raw_data_post_processing_from_any,
    [
        (cleaned, "cleaned", Cleaned),
        (fused, "fused", Fused),
        (property, "property", Property),
        (raw, "raw", Raw),
    ]
);
py_xodr_enum!(
    PyRawDataSource,
    RawDataSource,
    "RawDataSource",
    raw_data_source_from_any,
    [
        (cadaster, "cadaster", Cadaster),
        (custom, "custom", Custom),
        (sensor, "sensor", Sensor),
    ]
);
py_xodr_enum!(
    PyAccessRestrictionType,
    AccessRestrictionType,
    "AccessRestrictionType",
    access_restriction_type_from_any,
    [
        (simulator, "simulator", Simulator),
        (autonomous_traffic, "autonomousTraffic", AutonomousTraffic),
        (pedestrian, "pedestrian", Pedestrian),
        (passenger_car, "passengerCar", PassengerCar),
        (bus, "bus", Bus),
        (delivery, "delivery", Delivery),
        (emergency, "emergency", Emergency),
        (taxi, "taxi", Taxi),
        (through_traffic, "throughTraffic", ThroughTraffic),
        (truck, "truck", Truck),
        (bicycle, "bicycle", Bicycle),
        (motorcycle, "motorcycle", Motorcycle),
        (none, "none", None),
        (trucks, "trucks", Trucks),
        (hov, "HOV", Hov),
    ]
);
py_xodr_enum!(
    PyLaneAdvisory,
    LaneAdvisory,
    "LaneAdvisory",
    lane_advisory_from_any,
    [
        (both, "both", Both),
        (inner, "inner", Inner),
        (none, "none", None),
        (outer, "outer", Outer),
    ]
);
py_xodr_enum!(
    PyLaneDirection,
    LaneDirection,
    "LaneDirection",
    lane_direction_from_any,
    [
        (both, "both", Both),
        (reversed, "reversed", Reversed),
        (standard, "standard", Standard),
    ]
);
py_xodr_enum!(
    PyJunctionSegmentType,
    JunctionSegmentType,
    "JunctionSegmentType",
    @no_conversion,
    [(joint, "joint", Joint), (lane, "lane", Lane)]
);
py_xodr_enum!(
    PyBorderType,
    BorderType,
    "BorderType",
    @no_conversion,
    [
        (concrete, "concrete", Concrete),
        (curb, "curb", Curb),
        (paint, "paint", Paint),
    ]
);
py_xodr_enum!(
    PySideType,
    SideType,
    "SideType",
    side_type_from_any,
    [
        (front, "front", Front),
        (left, "left", Left),
        (rear, "rear", Rear),
        (right, "right", Right),
    ]
);

pub(crate) fn register(module: &Bound<'_, PyModule>) -> PyResult<()> {
    module.add_class::<PyTrafficRule>()?;
    module.add_class::<PyMarkRule>()?;
    module.add_class::<PyCrossSectionProfileType>()?;
    module.add_class::<PyStripMode>()?;
    module.add_class::<PyLaneAccessRule>()?;
    module.add_class::<PyPersonCategory>()?;
    module.add_class::<PyVehicleCategory>()?;
    module.add_class::<PySignalLaneSemantic>()?;
    module.add_class::<PySignalRestrictionType>()?;
    module.add_class::<PyLaneLayer>()?;
    module.add_class::<PyLaneType>()?;
    module.add_class::<PyRoadMarkColor>()?;
    module.add_class::<PyRoadMarkWeight>()?;
    module.add_class::<PyRoadMarkType>()?;
    module.add_class::<PyRoadType>()?;
    module.add_class::<PyLaneChange>()?;
    module.add_class::<PyElementType>()?;
    module.add_class::<PyContactPoint>()?;
    module.add_class::<PyCRGMode>()?;
    module.add_class::<PyCRGPurpose>()?;
    module.add_class::<PyDirection>()?;
    module.add_class::<PyOrientation>()?;
    module.add_class::<PyObjectType>()?;
    module.add_class::<PyTunnelType>()?;
    module.add_class::<PyDynamic>()?;
    module.add_class::<PyRoadSide>()?;
    module.add_class::<PyJunctionGroupType>()?;
    module.add_class::<PyJunctionType>()?;
    module.add_class::<PyFillType>()?;
    module.add_class::<PyAccess>()?;
    module.add_class::<PyRawDataPostProcessing>()?;
    module.add_class::<PyRawDataSource>()?;
    module.add_class::<PyAccessRestrictionType>()?;
    module.add_class::<PyLaneAdvisory>()?;
    module.add_class::<PyLaneDirection>()?;
    module.add_class::<PyJunctionSegmentType>()?;
    module.add_class::<PyBorderType>()?;
    module.add_class::<PySideType>()?;
    install_iterable_enum(
        module,
        &CROSS_SECTION_PROFILE_ENUM,
        "CrossSectionProfileType",
        &["constant", "linear", "quadratic", "cubic"],
    )?;
    install_iterable_enum(
        module,
        &SIGNAL_RESTRICTION_ENUM,
        "SignalRestrictionType",
        &[
            "prohibited",
            "supplementaryAllows",
            "supplementaryProhibits",
        ],
    )?;
    Ok(())
}

static CROSS_SECTION_PROFILE_ENUM: PyOnceLock<Py<PyAny>> = PyOnceLock::new();
static SIGNAL_RESTRICTION_ENUM: PyOnceLock<Py<PyAny>> = PyOnceLock::new();

fn install_iterable_enum(
    module: &Bound<'_, PyModule>,
    storage: &PyOnceLock<Py<PyAny>>,
    name: &str,
    variants: &[&str],
) -> PyResult<()> {
    let py = module.py();
    let enum_class = storage.get_or_try_init(py, || {
        let names = PyList::new(py, variants)?;
        let class = py.import("enum")?.getattr("Enum")?.call1((name, names))?;
        class.setattr("__module__", "scenariogeneration.xodr.enumerations")?;
        Ok::<_, PyErr>(class.unbind())
    })?;
    module.add(name, enum_class.bind(py))
}
