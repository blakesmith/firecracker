use serde::{Deserialize, Serialize};

/// Configure remote crucible block storage drives
#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct CrucibleConfig {
    /// List of host:port socket addresses for the downstairs volumes
    pub downstairs_targets: Vec<String>,

    /// Volume generation id. Used each time a block device is moved / reattached
    /// to a virtual machine to prevent concurrent usage.
    pub volume_generation: u64,
}
