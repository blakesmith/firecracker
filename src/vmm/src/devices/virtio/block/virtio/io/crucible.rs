use crate::logger::debug;
use crate::vstate::memory::{GuestAddress, GuestMemoryMmap};

use crucible::{BlockIO, Volume, VolumeBuilder, InMemoryBlockIO};
use uuid::Uuid;
use std::sync::Arc;
use tokio::runtime::Runtime;
use thiserror::Error;
use vm_memory::{GuestMemory, ReadVolatile, WriteVolatile};

#[derive(Debug, displaydoc::Display)]
pub enum CrucibleError {
}

#[derive(Debug)]
pub struct CrucibleEngine {
    volume: Volume,
    block_size: u64,
    rt: Arc<Runtime>,
    buf: crucible::Buffer,
}

#[derive(Debug, Error)]
pub enum Error {
    #[error("offset or length not multiple of blocksize")]
    BlocksizeMismatch,
}

impl CrucibleEngine {
    pub fn with_in_memory_volume(rt: Arc<Runtime>, block_size: u64, disk_size: usize) -> Result<Self, anyhow::Error> {
        let volume = rt.block_on(async {
            Self::in_memory_volume(block_size, disk_size).await
        })?;
        let mut buf = crucible::Buffer::new(1, block_size as usize);
        Ok(Self { volume, rt, block_size, buf })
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

    /// Calculate offset (in crucible::Block form) and length in blocksize
    fn block_offset_count(
        off_bytes: usize,
        len_bytes: usize,
        block_size: usize,
    ) -> Result<(crucible::BlockIndex, usize), Error> {
        if off_bytes % block_size == 0 && len_bytes % block_size == 0 {
            Ok((
                crucible::BlockIndex((off_bytes / block_size) as u64),
                len_bytes / block_size,
            ))
        } else {
            Err(Error::BlocksizeMismatch)
        }
    }

    pub fn read(
        &mut self,
        offset: u64,
        mem: &GuestMemoryMmap,
        addr: GuestAddress,
        count: u32,
    ) -> Result<u32, anyhow::Error> {
        debug!("Crucible read. offset: {}, addr: {:?}, count: {}", offset, addr, count);
        // Ensure we can fetch the region of memory before we attempt any crucible reads.
        let mut slice = mem.get_slice(addr, count as usize)?;
        let (off_blocks, len_blocks) =
            Self::block_offset_count(offset as usize, count as usize, self.block_size as usize)?;

        self.buf.reset(len_blocks, self.block_size as usize);
        
        // Because firecracker doesn't have an async runtime, we must explicitly
        // block waiting for a crucible read call.
        let _ = self.rt.block_on(async {
            self.volume.read(off_blocks, &mut self.buf).await
        })?;
        let mut buf: &[u8] = &self.buf;

        // Now, map the read crucible blocks into VM memory
        buf.read_exact_volatile(&mut slice)?;
        Ok(count)
    }

    pub fn write(
        &mut self,
        offset: u64,
        mem: &GuestMemoryMmap,
        addr: GuestAddress,
        count: u32,
    ) -> Result<u32, anyhow::Error> {
        debug!("Crucible write. offset: {}, addr: {:?}, count: {}", offset, addr, count);
        let slice = mem.get_slice(addr, count as usize)?;
        let (off_blocks, len_blocks) =
            Self::block_offset_count(offset as usize, count as usize, self.block_size as usize)?;
        let mut data = Vec::with_capacity(count as usize);
        data.write_all_volatile(&slice)?;
        let mut buf: crucible::BytesMut = crucible::Bytes::from(data).into();

        let _ = self.rt.block_on(async {
            self.volume.write(off_blocks, buf).await
        })?;
        Ok(count)
    }

    pub fn flush(&mut self) -> Result<(), anyhow::Error> {
        debug!("Crucible flush.");
        Ok(self.rt.block_on(async {
            self.volume.flush(None).await
        })?)
    }
}
