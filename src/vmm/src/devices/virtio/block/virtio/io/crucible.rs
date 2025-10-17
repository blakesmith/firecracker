use crate::logger::{debug, error, info, warn};
use crate::vstate::memory::{GuestAddress, GuestMemoryMmap};

use crucible::{BlockIO, CrucibleOpts, InMemoryBlockIO, Volume, VolumeBuilder};
use crucible_client_types::RegionExtentInfo;
use repair_client::Client as repair_client;
use std::net::SocketAddr;
use std::sync::Arc;
use thiserror::Error;
use tokio::runtime::Runtime;
use uuid::Uuid;
use vm_memory::{GuestMemory, ReadVolatile, WriteVolatile};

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

    #[error("cannot lookup region extent information from repair port")]
    MissingRegionExtentInfo,

    #[error("Timed out waiting for upstairs to become active")]
    UpstairsTimeout,
}

impl CrucibleEngine {
    pub fn with_in_memory_volume(
        rt: Arc<Runtime>,
        block_size: u64,
        disk_size: usize,
    ) -> Result<Self, anyhow::Error> {
        let volume = rt.block_on(async { Self::in_memory_volume(block_size, disk_size).await })?;
        let mut buf = crucible::Buffer::new(1, block_size as usize);
        Ok(Self {
            volume,
            rt,
            block_size,
            buf,
        })
    }

    pub async fn in_memory_volume(
        block_size: u64,
        disk_size: usize,
    ) -> Result<Volume, anyhow::Error> {
        let volume_logger = crucible_common::build_logger_with_level(slog::Level::Debug);
        let mut builder = VolumeBuilder::new(block_size, volume_logger);
        let disk = Arc::new(InMemoryBlockIO::new(Uuid::new_v4(), block_size, disk_size));
        builder.add_subvolume(disk).await?;
        Ok(Volume::from(builder))
    }

    pub fn with_network_volume(
        rt: Arc<Runtime>,
        options: CrucibleOpts,
        extent_info: RegionExtentInfo,
        volume_generation: u64,
    ) -> Result<Self, anyhow::Error> {
        let block_size = extent_info.block_size;
        let volume = rt.block_on(async {
            Self::network_attached_downstairs_volume(options, extent_info, volume_generation).await
        })?;
        let mut buf = crucible::Buffer::new(1, block_size as usize);
        Ok(Self {
            volume,
            rt,
            block_size,
            buf,
        })
    }

    async fn network_attached_downstairs_volume(
        options: CrucibleOpts,
        extent_info: RegionExtentInfo,
        volume_generation: u64,
    ) -> Result<Volume, anyhow::Error> {
        let volume_logger = crucible_common::build_logger_with_level(slog::Level::Info);
        let mut builder = VolumeBuilder::new(extent_info.block_size, volume_logger);
        builder
            .add_subvolume_create_guest(options.clone(), extent_info, volume_generation, None)
            .await?;
        let volume = Volume::from(builder);
        info!(
            "Successfully added volume from downstairs targets: {:?}",
            options.target
        );

        // Before we use the volume, we must activate it, and ensure it's active
        info!("Activating crucible volume");
        volume.activate_with_gen(volume_generation).await?;
        info!("Waiting to query the work queue before sending I/O");
        volume.query_work_queue().await?;

        let _ = Self::wait_for_active_upstairs(&volume).await?;

        info!("Upstairs is active. Volume built and ready for I/O");
        Ok(volume)
    }

    async fn wait_for_active_upstairs(volume: &Volume) -> Result<(), anyhow::Error> {
        for i in (0..10) {
            match volume.query_is_active().await {
                Ok(true) => {
                    return Ok(());
                }
                _ => {
                    tokio::time::sleep(tokio::time::Duration::from_secs(2)).await;
                    println!("Waiting for upstairs to be active");
                }
            }
        }

        error!("Timed out waiting for upstairs to become active");
        return Err(Error::UpstairsTimeout.into());
    }

    /// Before we build a volume (and its sub-volumes), we must already know the volume's
    /// block_size, blocks_per_extent, and extent_size. We can look this up with a separate
    /// call to the downstairs server before we build the volume.
    pub(crate) async fn lookup_extent_info(
        targets: &[SocketAddr],
    ) -> Result<RegionExtentInfo, anyhow::Error> {
        for target in targets {
            let port = target.port() + crucible_common::REPAIR_PORT_OFFSET;
            let addr = SocketAddr::new(target.ip(), port);
            let repair_url = format!("http://{addr}");
            let repair_client = repair_client::new(&repair_url);
            debug!("Looking up region extent information from: {repair_url}");
            match repair_client.get_region_info().await {
                Ok(ri) => {
                    info!("Remote region extent info from {} is: {:?}", repair_url, ri);
                    return Ok(RegionExtentInfo {
                        block_size: ri.block_size(),
                        blocks_per_extent: ri.extent_size().value,
                        extent_count: ri.extent_count(),
                    });
                }
                Err(e) => {
                    warn!(
                        "Extent lookup failed from: {:?}, error: {:?}",
                        repair_url, e
                    );
                }
            }
        }

        // None of our downstairs targets responded with any extent information. Abort!
        error!(
            "Could not lookup extent information from targets: {:?}",
            targets
        );
        Err(Error::MissingRegionExtentInfo.into())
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
        debug!(
            "Crucible read. offset: {}, addr: {:?}, count: {}",
            offset, addr, count
        );
        // Ensure we can fetch the region of memory before we attempt any crucible reads.
        let mut slice = mem.get_slice(addr, count as usize)?;
        let (off_blocks, len_blocks) =
            Self::block_offset_count(offset as usize, count as usize, self.block_size as usize)?;

        self.buf.reset(len_blocks, self.block_size as usize);

        // Because firecracker doesn't have an async runtime, we must explicitly
        // block waiting for a crucible read call.
        let _ = self
            .rt
            .block_on(async { self.volume.read(off_blocks, &mut self.buf).await })?;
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
        debug!(
            "Crucible write. offset: {}, addr: {:?}, count: {}",
            offset, addr, count
        );
        let slice = mem.get_slice(addr, count as usize)?;
        let (off_blocks, len_blocks) =
            Self::block_offset_count(offset as usize, count as usize, self.block_size as usize)?;
        let mut data = Vec::with_capacity(count as usize);
        data.write_all_volatile(&slice)?;
        let mut buf: crucible::BytesMut = crucible::Bytes::from(data).into();

        let _ = self
            .rt
            .block_on(async { self.volume.write(off_blocks, buf).await })?;
        Ok(count)
    }

    pub fn flush(&mut self) -> Result<(), anyhow::Error> {
        debug!("Crucible flush.");
        Ok(self.rt.block_on(async { self.volume.flush(None).await })?)
    }
}
