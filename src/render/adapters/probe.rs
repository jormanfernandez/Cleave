use super::{Driver, HARDWARE};
use crate::{media, worker::Bounded};
use std::path::Path;

pub(super) fn detect() -> Vec<Driver> {
    #[cfg(windows)]
    if let Ok(drivers) = windows_adapters() {
        return drivers;
    }
    // If DXGI itself fails, permit only encoders that pass a real test.
    HARDWARE.to_vec()
}

#[cfg(windows)]
fn windows_adapters() -> windows::core::Result<Vec<Driver>> {
    use windows::Win32::Graphics::Dxgi::{
        CreateDXGIFactory1, IDXGIAdapter1, IDXGIFactory6, DXGI_ADAPTER_FLAG_SOFTWARE,
        DXGI_ERROR_NOT_FOUND, DXGI_GPU_PREFERENCE_HIGH_PERFORMANCE,
    };
    let factory: IDXGIFactory6 = unsafe { CreateDXGIFactory1()? };
    let mut ids = Vec::new();
    for index in 0..32 {
        let adapter: IDXGIAdapter1 = match unsafe {
            factory.EnumAdapterByGpuPreference(index, DXGI_GPU_PREFERENCE_HIGH_PERFORMANCE)
        } {
            Ok(a) => a,
            Err(e) if e.code() == DXGI_ERROR_NOT_FOUND => break,
            Err(e) => return Err(e),
        };
        let desc = unsafe { adapter.GetDesc1()? };
        if desc.Flags & DXGI_ADAPTER_FLAG_SOFTWARE.0 as u32 == 0 {
            ids.push(desc.VendorId);
        }
    }
    Ok(vendors(ids))
}

#[cfg(any(windows, test))]
pub(super) fn vendors(ids: impl IntoIterator<Item = u32>) -> Vec<Driver> {
    let mut order = Vec::new();
    for id in ids {
        let driver = match id {
            0x1002 => Driver::Amd,
            0x10de => Driver::Nvidia,
            0x8086 => Driver::Intel,
            _ => continue,
        };
        if !order.contains(&driver) {
            order.push(driver);
        }
    }
    order
}

pub(super) fn encode(ffmpeg: &Path, driver: Driver, codec: &str) -> bool {
    let mut cmd = media::command(ffmpeg);
    cmd.args([
        "-nostdin",
        "-hide_banner",
        "-v",
        "error",
        "-xerror",
        "-abort_on",
        "empty_output_stream",
        "-f",
        "lavfi",
        "-i",
        "color=c=black:s=640x360:r=30",
        "-frames:v",
        "2",
        "-an",
    ]);
    driver.encode(&mut cmd, codec, false, false);
    cmd.args([
        "-b:v", "1500000", "-maxrate", "2250000", "-bufsize", "3000000", "-f", "framecrc", "pipe:1",
    ]);
    cmd.bounded(4096, 5).is_ok_and(|output| {
        output.status.success()
            && output
                .stdout
                .split(|&b| b == b'\n')
                .filter(|line| line.starts_with(b"0,"))
                .count()
                == 2
    })
}
