use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, Default, Serialize, Deserialize, PartialEq)]
pub struct AudioRegion {
    /// Integer CD frames; shared boundaries map to the same PCM frame.
    pub start_cd: u64,
    pub end_cd: Option<u64>,
    pub pregap_cd: u64,
    pub postgap_cd: u64,
}
impl AudioRegion {
    pub fn start(self, rate: u32) -> u64 {
        self.start_cd * u64::from(rate) / 75
    }
    pub fn end(self, rate: u32) -> Option<u64> {
        self.end_cd.map(|v| v * u64::from(rate) / 75)
    }
}
