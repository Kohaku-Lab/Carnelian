// Made by Carnelian from main.crn. Change that file, not this one.

pub fn main() {
    let std = __crn_std::version::parts::Version::new(1, 2);
    println!("{} {}", __crn_std::version::label::label(&std), __crn_std::version::label::label(&__crn_std::version::parts::Version::new(3, 4)));
}

#[allow(dead_code, unused_imports)]
pub(crate) mod __crn_std {
pub mod version {
pub mod label {
// Made by Carnelian from std/version/label.crn. Change that file, not this one.

//! The version number as text.

pub fn label(version: &__crn_std::version::parts::Version) -> String {
    format!("{}.{}", version.major, version.minor)
}
use super::super::super::__crn_std;
}
pub mod parts {
// Made by Carnelian from std/version/parts.crn. Change that file, not this one.

//! The parts of a version number.

#[derive(Clone, Debug, PartialEq)]
pub struct Version {
    pub major: i64,
    pub minor: i64,
}

impl Version {
    pub fn new(major: i64, minor: i64) -> Self {
        Self { major, minor }
    }
}
use super::super::super::__crn_std;
}
}
}
