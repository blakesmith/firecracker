use crate::logger::debug;
use crate::vstate::memory::{GuestAddress, GuestMemoryMmap};

use crucible::{Volume, VolumeBuilder, InMemoryBlockIO};
use uuid::Uuid;
use std::sync::Arc;
use tokio::runtime::Runtime;

#[derive(Debug, displaydoc::Display)]
pub enum CrucibleError {
}

#[derive(Debug)]
pub struct CrucibleEngine {
    volume: Volume,
    rt: Arc<Runtime>,
}

impl CrucibleEngine {
    pub fn with_in_memory_volume(rt: Arc<Runtime>, block_size: u64, disk_size: usize) -> Result<Self, anyhow::Error> {
        let volume = rt.block_on(async {
            Self::in_memory_volume(block_size, disk_size).await
        })?;
        Ok(Self { volume, rt })
    }

    pub async fn in_memory_volume(block_size: u64, disk_size: usize) -> Result<Volume, anyhow::Error> {
        let volume_logger = crucible_common::build_logger_with_level(slog::Level::Debug);
        let mut builder = VolumeBuilder::new(block_size, volume_logger);
        let disk = Arc::new(InMemoryBlockIO::new(
            Uuid::new_v4(),
            block_size,
            disk_size,
        ));
        builder.add_subvolume(disk).await?;
        Ok(Volume::from(builder))
    }

    pub fn read(
        &mut self,
        offset: u64,
        mem: &GuestMemoryMmap,
        addr: GuestAddress,
        count: u32,
    ) -> Result<u32, anyhow::Error> {
        debug!("Crucible read. offset: {}, addr: {:?}, count: {}", offset, addr, count);
        Ok(0)
    }

    pub fn write(
        &mut self,
        offset: u64,
        mem: &GuestMemoryMmap,
        addr: GuestAddress,
        count: u32,
    ) -> Result<u32, anyhow::Error> {
        debug!("Crucible write. offset: {}, addr: {:?}, count: {}", offset, addr, count);
        Ok(0)
    }

    pub fn flush(&mut self) -> Result<(), anyhow::Error> {
        debug!("Crucible flush.");
        Ok(())
    }
}
