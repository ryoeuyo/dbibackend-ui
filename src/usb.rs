use dbi3d::Transport;
use rusb::{DeviceHandle, Direction, GlobalContext, TransferType, UsbContext};
use std::{
    io,
    path::Path,
    sync::{
        atomic::{AtomicBool, Ordering},
        Arc,
    },
    time::Duration,
};

struct Usb {
    handle: DeviceHandle<GlobalContext>,
    input: u8,
    output: u8,
    stop: Arc<AtomicBool>,
}
impl Transport for Usb {
    fn receive(&mut self, buf: &mut [u8]) -> io::Result<()> {
        while !self.stop.load(Ordering::Relaxed) {
            match self
                .handle
                .read_bulk(self.input, buf, Duration::from_millis(500))
            {
                Err(rusb::Error::Timeout) => continue,
                Ok(n) if n == buf.len() => return Ok(()),
                Ok(_) => return Err(io::Error::other("Incomplete USB packet")),
                Err(e) => return Err(io::Error::other(e)),
            }
        }
        Err(io::Error::other("Stopped"))
    }
    fn send(&mut self, buf: &[u8]) -> io::Result<()> {
        if self.stop.load(Ordering::Relaxed) {
            return Err(io::Error::other("Stopped"));
        }
        let n = self
            .handle
            .write_bulk(self.output, buf, Duration::from_secs(10))
            .map_err(io::Error::other)?;
        if n != buf.len() {
            return Err(io::Error::other("Incomplete USB write"));
        }
        Ok(())
    }
}
pub fn run(
    dir: &Path,
    stop: Arc<AtomicBool>,
    mut report: impl FnMut(String),
) -> Result<(), Box<dyn std::error::Error>> {
    report("Waiting for Switch…".into());
    while !stop.load(Ordering::Relaxed) {
        for dev in GlobalContext::default().devices()?.iter() {
            let desc = dev.device_descriptor()?;
            if (desc.vendor_id(), desc.product_id()) != (0x057e, 0x3000) {
                continue;
            }
            let handle = dev.open()?;
            handle.reset()?;
            let cfg = dev.config_descriptor(0)?;
            if handle.active_configuration()? != cfg.number() {
                handle.set_active_configuration(cfg.number())?
            }
            handle.claim_interface(0)?;
            let iface = cfg
                .interfaces()
                .find(|i| i.number() == 0)
                .ok_or("USB interface 0 not found")?;
            let alt = iface
                .descriptors()
                .find(|a| a.setting_number() == 0)
                .ok_or("USB alternate setting 0 not found")?;
            let endpoint = |dir| {
                alt.endpoint_descriptors()
                    .find(|e| e.direction() == dir && e.transfer_type() == TransferType::Bulk)
                    .map(|e| e.address())
                    .ok_or("USB bulk endpoint not found")
            };
            let mut usb = Usb {
                handle,
                input: endpoint(Direction::In)?,
                output: endpoint(Direction::Out)?,
                stop,
            };
            report("Switch connected".into());
            dbi3d::serve(&mut usb, dir, report)?;
            return Ok(());
        }
        std::thread::sleep(Duration::from_millis(500));
    }
    Ok(())
}
