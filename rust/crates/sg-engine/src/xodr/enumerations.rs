use std::fmt;

use crate::error::Error;

macro_rules! xodr_enum {
    ($name:ident { $($variant:ident => $wire:literal),+ $(,)? }) => {
        #[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
        pub enum $name {
            $($variant),+
        }

        impl $name {
            pub const ALL: &'static [Self] = &[$(Self::$variant),+];

            pub const fn as_str(self) -> &'static str {
                match self {
                    $(Self::$variant => $wire),+
                }
            }

            pub fn parse(value: &str) -> Result<Self, Error> {
                match value {
                    $($wire => Ok(Self::$variant),)+
                    _ => Err(Error::validation(format!(
                        "{} is not a valid string input for Enumeration type {}",
                        value,
                        stringify!($name)
                    ))),
                }
            }
        }

        impl fmt::Display for $name {
            fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
                formatter.write_str(self.as_str())
            }
        }
    };
}

xodr_enum!(TrafficRule { Rht => "RHT", Lht => "LHT", None => "none" });
xodr_enum!(MarkRule { NoPassing => "no passing", Caution => "caution", None => "none" });
xodr_enum!(CrossSectionProfileType { Constant => "constant", Linear => "linear", Quadratic => "quadratic", Cubic => "cubic" });
xodr_enum!(StripMode { Independent => "independent", Relative => "relative" });
xodr_enum!(LaneAccessRule { Allow => "allow", Deny => "deny" });
xodr_enum!(PersonCategory { Pedestrian => "pedestrian" });
xodr_enum!(VehicleCategory {
    Bicycle => "bicycle", Car => "car", SemiTrailer => "semiTrailer", Trailer => "trailer",
    Train => "train", Tram => "tram", Van => "van", Bus => "bus", HeavyTruck => "heavyTruck",
    MicroMobilityDevice => "microMobilityDevice", Motorcycle => "motorcycle", Other => "other",
    LandVehicle => "landVehicle", SemiTractor => "semiTractor", StandupScooter => "standupScooter",
    WorkMachine => "workMachine"
});
xodr_enum!(SignalLaneSemantic {
    NoOvertakeCars => "noOvertakeCars", NoOvertakeCarsEnd => "noOvertakeCarsEnd",
    NoOvertakeTrucks => "noOvertakeTrucks", NoOvertakeTrucksEnd => "noOvertakeTrucksEnd",
    PriorityOverOncoming => "priorityOverOncoming", Roundabout => "roundabout",
    YieldForOncoming => "yieldForOncoming", Other => "other"
});
xodr_enum!(SignalRestrictionType {
    Prohibited => "prohibited", SupplementaryAllows => "supplementaryAllows",
    SupplementaryProhibits => "supplementaryProhibits"
});
xodr_enum!(LaneLayer { Permanent => "permanent", Temporary => "temporary" });
xodr_enum!(LaneType {
    None => "none", Driving => "driving", Stop => "stop", Shoulder => "shoulder",
    Biking => "biking", Walking => "walking", Sidewalk => "sidewalk", Curb => "curb",
    Border => "border", Restricted => "restricted", Parking => "parking",
    Bidirectional => "bidirectional", Median => "median", Special1 => "special1",
    Special2 => "special2", Special3 => "special3", RoadWorks => "roadWorks", Tram => "tram",
    Rail => "rail", Entry => "entry", Exit => "exit", OffRamp => "offRamp",
    OnRamp => "onRamp", ConnectingRamp => "connectingRamp", Bus => "bus", Taxi => "taxi",
    Hov => "HOV", MwyEntry => "mwyEntry", MwyExit => "mwyExit", Shared => "shared",
    SlipLane => "slipLane"
});
xodr_enum!(RoadMarkColor {
    Standard => "standard", Blue => "blue", Green => "green", Red => "red",
    White => "white", Yellow => "yellow", Orange => "orange", Black => "black"
});
xodr_enum!(RoadMarkWeight { Standard => "standard", Bold => "bold" });
xodr_enum!(RoadMarkType {
    None => "none", Solid => "solid", Broken => "broken", SolidSolid => "solid solid",
    SolidBroken => "solid broken", BrokenSolid => "broken solid",
    BrokenBroken => "broken broken", BottsDots => "botts dots", Grass => "grass",
    Curb => "curb", Custom => "custom", Edge => "edge"
});
xodr_enum!(RoadType {
    Unknown => "unknown", Rural => "rural", Motorway => "motorway", Town => "town",
    LowSpeed => "lowSpeed", Pedestrian => "pedestrian", Bicycle => "bicycle",
    TownExpressway => "townExpressway", TownCollector => "townCollector",
    TownArterial => "townArterial", TownPrivate => "townPrivate", TownLocal => "townLocal",
    TownPlayStreet => "townPlayStreet"
});
xodr_enum!(LaneChange { Increase => "increase", Decrease => "decrease", Both => "both", None => "none" });
xodr_enum!(ElementType { Road => "road", Junction => "junction" });
xodr_enum!(ContactPoint { Start => "start", End => "end" });
xodr_enum!(CrgMode { Attached => "attached", Attached0 => "attached0", Genuine => "genuine", Global => "global" });
xodr_enum!(CrgPurpose { Elevation => "elevation", Friction => "friction" });
xodr_enum!(Direction { Same => "same", Opposite => "opposite" });
xodr_enum!(Orientation { Positive => "positive", Negative => "negative", None => "none" });
xodr_enum!(ObjectType {
    None => "none", Obstacle => "obstacle", Car => "car", Pole => "pole", Tree => "tree",
    Vegetation => "vegetation", Barrier => "barrier", Building => "building",
    ParkingSpace => "parkingSpace", Patch => "patch", Railing => "railing",
    TrafficIsland => "trafficIsland", Crosswalk => "crosswalk", StreetLamp => "streetLamp",
    Gantry => "gantry", SoundBarrier => "soundBarrier", Van => "van", Bus => "bus",
    Trailer => "trailer", Bike => "bike", Motorbike => "motorbike", Tram => "tram",
    Train => "train", Pedestrian => "pedestrian", Wind => "wind", RoadMark => "roadMark",
    RoadSurface => "roadSurface"
});
xodr_enum!(TunnelType { Standard => "standard", Underpass => "underpass" });
xodr_enum!(Dynamic { Yes => "yes", No => "no" });
xodr_enum!(RoadSide { Both => "both", Left => "left", Right => "right" });
xodr_enum!(JunctionGroupType {
    Roundabout => "roundabout", Unknown => "unknown", ComplexJunction => "complexJunction",
    HighwayInterchange => "highwayInterchange"
});
xodr_enum!(JunctionType {
    Default => "default", Virtual => "virtual", Direct => "direct", Crossing => "crossing"
});
xodr_enum!(FillType {
    Asphalt => "asphalt", Cobble => "cobble", Concrete => "concrete", Grass => "grass",
    Gravel => "gravel", Pavement => "pavement", Soil => "soil", Paint => "paint"
});
xodr_enum!(Access {
    All => "all", Bus => "bus", Car => "car", Electric => "electric",
    Handicapped => "handicapped", Residents => "residents", Truck => "truck", Woman => "woman"
});
xodr_enum!(RawDataPostProcessing {
    Cleaned => "cleaned", Fused => "fused", Property => "property", Raw => "raw"
});
xodr_enum!(RawDataSource {
    Cadaster => "cadaster", Custom => "custom", Sensor => "sensor"
});
xodr_enum!(AccessRestrictionType {
    Simulator => "simulator", AutonomousTraffic => "autonomousTraffic",
    Pedestrian => "pedestrian", PassengerCar => "passengerCar", Bus => "bus",
    Delivery => "delivery", Emergency => "emergency", Taxi => "taxi",
    ThroughTraffic => "throughTraffic", Truck => "truck", Bicycle => "bicycle",
    Motorcycle => "motorcycle", None => "none", Trucks => "trucks", Hov => "HOV"
});
xodr_enum!(LaneAdvisory { Both => "both", Inner => "inner", None => "none", Outer => "outer" });
xodr_enum!(LaneDirection { Both => "both", Reversed => "reversed", Standard => "standard" });
xodr_enum!(JunctionSegmentType { Joint => "joint", Lane => "lane" });
xodr_enum!(BorderType { Concrete => "concrete", Curb => "curb", Paint => "paint" });
xodr_enum!(SideType { Front => "front", Left => "left", Rear => "rear", Right => "right" });
