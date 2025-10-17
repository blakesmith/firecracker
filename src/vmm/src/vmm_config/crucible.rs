use serde::{Deserialize, Serialize};

/// Configure remote crucible block storage drives
#[derive(Clone, Debug, PartialEq, Eq, Deserialize, Serialize)]
#[serde(tag = "type")]
pub enum CrucibleConfig {
    /// Attach a crucible volume over the network to downstairs
    /// targets.
    Network {
        /// List of host:port socket addresses for the downstairs volumes
        downstairs_targets: Vec<String>,

        /// Volume generation id. Used each time a block device is moved / reattached
        /// to a virtual machine to prevent concurrent usage.
        volume_generation: u64,
    },
    /// Attach a crucible volume with in-memory state
    InMemory {
        /// Size for each block.
        block_size: u64,

        /// Overall volume / disk size.
        disk_size: usize,
    },
}
