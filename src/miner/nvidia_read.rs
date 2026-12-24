//! Read-only NVIDIA interfaces. No device settings are changed.
//! The optional NVAPI rail status ABI is documented in LACT's MIT-licensed
//! nvapi.rs (commit caffe2075); see docs/LICENSE.LACT.
use libloading::Library;
use serde_json::{json, Value};
use std::ffi::{c_char, c_void, CStr, CString};

type Handle = *mut c_void;
type Status = i32;

pub(super) struct Nvml(Library);
impl Nvml {
    pub(super) fn open() -> Option<Self> {
        let lib = unsafe {
            Library::new(if cfg!(windows) {
                "nvml.dll"
            } else {
                "libnvidia-ml.so.1"
            })
        }
        .ok()?;
        let init = unsafe { lib.get::<unsafe extern "C" fn() -> Status>(b"nvmlInit_v2") }.ok()?;
        if unsafe { init() } == 0 {
            Some(Self(lib))
        } else {
            None
        }
    }
    fn handle(&self, pci: &str) -> Option<Handle> {
        let pci = CString::new(pci).ok()?;
        let mut h = std::ptr::null_mut();
        let f = unsafe {
            self.0
                .get::<unsafe extern "C" fn(*const c_char, *mut Handle) -> Status>(
                    b"nvmlDeviceGetHandleByPciBusId_v2",
                )
        }
        .ok()?;
        (unsafe { f(pci.as_ptr(), &mut h) } == 0 && !h.is_null()).then_some(h)
    }
    fn query<T: Default>(&self, h: Handle, name: &[u8]) -> Option<T> {
        let f = unsafe {
            self.0
                .get::<unsafe extern "C" fn(Handle, *mut T) -> Status>(name)
        }
        .ok()?;
        let mut result = T::default();
        (unsafe { f(h, &mut result) } == 0).then_some(result)
    }
    fn vbios(&self, h: Handle) -> Option<String> {
        let f = unsafe {
            self.0
                .get::<unsafe extern "C" fn(Handle, *mut c_char, u32) -> Status>(
                    b"nvmlDeviceGetVbiosVersion",
                )
        }
        .ok()?;
        let mut buf = [0u8; 96];
        if unsafe { f(h, buf.as_mut_ptr().cast(), buf.len() as u32) } != 0 {
            return None;
        }
        CStr::from_bytes_until_nul(&buf)
            .ok()?
            .to_str()
            .ok()
            .map(str::to_owned)
    }
    fn memory_temp(&self, h: Handle) -> Option<u32> {
        #[repr(C)]
        struct Field {
            id: u32,
            scope: u32,
            timestamp: i64,
            latency: i64,
            kind: i32,
            status: i32,
            value: u64,
        }
        let mut field = Field {
            id: 82,
            scope: 0,
            timestamp: 0,
            latency: 0,
            kind: -1,
            status: -1,
            value: 0,
        };
        let f = unsafe {
            self.0
                .get::<unsafe extern "C" fn(Handle, i32, *mut Field) -> Status>(
                    b"nvmlDeviceGetFieldValues",
                )
        }
        .ok()?;
        (unsafe { f(h, 1, &mut field) } == 0
            && field.status == 0
            && field.kind == 1
            && field.value <= 150)
            .then_some(field.value as u32)
    }
}
impl Drop for Nvml {
    fn drop(&mut self) {
        if let Ok(f) = unsafe {
            self.0
                .get::<unsafe extern "C" fn() -> Status>(b"nvmlShutdown")
        } {
            unsafe {
                f();
            }
        }
    }
}
fn cuda_attributes(pci: &str) -> Option<(i32, i32, i32)> {
    let lib = unsafe {
        Library::new(if cfg!(windows) {
            "nvcuda.dll"
        } else {
            "libcuda.so.1"
        })
    }
    .ok()?;
    let init = unsafe { lib.get::<unsafe extern "C" fn(u32) -> Status>(b"cuInit") }.ok()?;
    if unsafe { init(0) } != 0 {
        return None;
    }
    let find = unsafe {
        lib.get::<unsafe extern "C" fn(*mut i32, *const c_char) -> Status>(b"cuDeviceGetByPCIBusId")
    }
    .ok()?;
    let query = unsafe {
        lib.get::<unsafe extern "C" fn(*mut i32, i32, i32) -> Status>(b"cuDeviceGetAttribute")
    }
    .ok()?;
    let pci = CString::new(pci).ok()?;
    let mut d = 0;
    if unsafe { find(&mut d, pci.as_ptr()) } != 0 {
        return None;
    }
    let attr = |id| {
        let mut v = 0;
        (unsafe { query(&mut v, id, d) } == 0).then_some(v)
    };
    Some((attr(16)?, attr(75)?, attr(76)?))
}
fn architecture(a: u32) -> Option<&'static str> {
    Some(match a {
        2 => "Kepler",
        3 => "Maxwell",
        4 => "Pascal",
        5 => "Volta",
        6 => "Turing",
        7 => "Ampere",
        8 => "Ada",
        9 => "Hopper",
        10 => "Blackwell",
        _ => return None,
    })
}
fn tensor_cores(sm: i32, major: i32, minor: i32) -> Option<i32> {
    // NVIDIA CUDA Programming Guide: SM counts for the detected architecture.
    let count = match (major, minor) {
        (7, 0 | 5) => 8,
        (8, 0 | 6 | 7 | 9) | (9, 0) | (12, 0 | 1) => 4,
        _ => return None,
    };
    (sm > 0).then_some(sm * count)
}
fn pci_vendor(pci: &str, field: &str) -> Option<String> {
    let (domain, rest) = pci.split_once(':')?;
    let domain = u32::from_str_radix(domain, 16).ok()?;
    let path = format!(
        "/sys/bus/pci/devices/{domain:04x}:{}/{field}",
        rest.to_ascii_lowercase()
    );
    let id = std::fs::read_to_string(path).ok()?;
    let id = id.trim();
    if id == "0x10de" {
        Some("NVIDIA".into())
    } else if id == "0x0000" || id == "0xffff" {
        None
    } else {
        Some(format!("PCI vendor {id}"))
    }
}

// Read-only thermal channel ABI, adapted from LACT's MIT-licensed NVAPI
// bindings. The channel records are opaque 84-byte records: only the driver
// mask and primary channel indices are needed. Version fields include size.
#[cfg(target_os = "linux")]
#[repr(C)]
struct ThermalInfo {
    version: u32,
    mask: u32,
    reserved: [u8; 32],
    channels: [[u32; 21]; 32],
    primary: [u8; 5],
}
#[cfg(target_os = "linux")]
#[repr(C)]
struct ThermalStatus {
    version: u32,
    mask: u32,
    reserved: [u8; 32],
    temperatures: [i32; 32],
}
#[cfg(target_os = "linux")]
fn channel_temperature(info: &ThermalInfo, status: &ThermalStatus, kind: usize) -> Option<f64> {
    let channel = usize::from(*info.primary.get(kind)?);
    if channel >= 32 || info.mask & status.mask & (1 << channel) == 0 {
        return None;
    }
    let value = f64::from(status.temperatures[channel]) / 256.;
    (value > 0. && value < 255.).then_some(value)
}

#[cfg(target_os = "linux")]
fn nvapi_sensors(rows: &mut [Value]) -> Option<()> {
    // LACT MIT-licensed ABI: client voltage rail status V1 and thermal
    // channel info/status V2. Only read calls, unambiguous bus mapping.
    let lib = unsafe { Library::new("libnvidia-api.so.1") }.ok()?;
    let q =
        unsafe { lib.get::<unsafe extern "C" fn(u32) -> *const c_void>(b"nvapi_QueryInterface") }
            .ok()?;
    macro_rules! query {
        ($id:expr, $ty:ty) => {{
            let p = unsafe { q($id) };
            if p.is_null() {
                None
            } else {
                Some(unsafe { std::mem::transmute::<*const c_void, $ty>(p) })
            }
        }};
    }
    let init = query!(0x0150e828, unsafe extern "C" fn() -> Status)?;
    let unload = query!(0xd22bdd7e, unsafe extern "C" fn() -> Status)?;
    let enumerate = query!(
        0xe5ac921f,
        unsafe extern "C" fn(*mut Handle, *mut u32) -> Status
    )?;
    let bus_id = query!(0x1be0b8e5, unsafe extern "C" fn(Handle, *mut u32) -> Status)?;
    let voltage = query!(0x465f9bcf, unsafe extern "C" fn(Handle, *mut u32) -> Status);
    let thermal_info = query!(
        0x0bc8163d,
        unsafe extern "C" fn(Handle, *mut ThermalInfo) -> Status
    );
    let thermal_status = query!(
        0x65fe3aad,
        unsafe extern "C" fn(Handle, *mut ThermalStatus) -> Status
    );
    if unsafe { init() } != 0 {
        return None;
    }
    let mut handles = [std::ptr::null_mut(); 64];
    let mut count = 0;
    if unsafe { enumerate(handles.as_mut_ptr(), &mut count) } == 0
        && count <= 64
        && count as usize == rows.len()
    {
        let mapped: Vec<_> = handles
            .into_iter()
            .take(count as usize)
            .filter(|h| !h.is_null())
            .filter_map(|h| {
                let mut bus = 0;
                (unsafe { bus_id(h, &mut bus) } == 0).then_some((bus, h))
            })
            .collect();
        let buses: Vec<_> = rows.iter().map(|r| r["bus"].as_u64()).collect();
        for row in rows {
            let Some(bus) = row["bus"].as_u64() else {
                continue;
            };
            if buses.iter().filter(|b| **b == Some(bus)).count() != 1 {
                continue;
            }
            let mut matches = mapped.iter().filter(|m| u64::from(m.0) == bus);
            let Some(&(_, h)) = matches.next() else {
                continue;
            };
            if matches.next().is_some() {
                continue;
            }
            if let Some(voltage) = voltage {
                let mut data = [0u32; 19];
                data[0] = 76 | (1 << 16);
                if unsafe { voltage(h, data.as_mut_ptr()) } == 0
                    && data[9] == 0
                    && (100_000..=2_000_000).contains(&data[10])
                {
                    row["voltage"] = json!(f64::from(data[10]) / 1000.);
                    row["voltage_source"] = json!("NVAPI NVVDD rail");
                }
            }
            if let (Some(info_fn), Some(status_fn)) = (thermal_info, thermal_status) {
                let mut info = ThermalInfo {
                    version: std::mem::size_of::<ThermalInfo>() as u32 | (2 << 16),
                    mask: 0,
                    reserved: [0; 32],
                    channels: [[0; 21]; 32],
                    primary: [255; 5],
                };
                if unsafe { info_fn(h, &mut info) } != 0 || info.mask == 0 {
                    continue;
                }
                let mut status = ThermalStatus {
                    version: std::mem::size_of::<ThermalStatus>() as u32 | (2 << 16),
                    mask: info.mask,
                    reserved: [0; 32],
                    temperatures: [0; 32],
                };
                if unsafe { status_fn(h, &mut status) } != 0 {
                    continue;
                }
                if let Some(temp) = channel_temperature(&info, &status, 1) {
                    row["hotspot_temperature"] = json!(temp);
                    row["hotspot_temperature_source"] = json!("NVAPI primary hotspot channel");
                }
                if row["memory_temperature"].is_null() {
                    if let Some(temp) = channel_temperature(&info, &status, 3) {
                        row["memory_temperature"] = json!(temp);
                        row["memory_temperature_source"] = json!("NVAPI primary memory channel");
                    }
                }
            }
        }
    }
    unsafe {
        unload();
    }
    Some(())
}

pub(super) fn attach(nvml: Option<&Nvml>, rows: &mut [Value], cached: &[Value]) {
    if let Some(nvml) = nvml {
        for row in rows.iter_mut() {
            let Some(pci) = row["pci"].as_str().map(str::to_owned) else {
                continue;
            };
            let Some(h) = nvml.handle(&pci) else {
                continue;
            };
            if let Some(old) = cached.iter().find(|r| r["pci"] == pci) {
                for key in [
                    "architecture",
                    "cuda_cores",
                    "tensor_cores",
                    "sm_count",
                    "compute_capability",
                    "vbios",
                    "memory_bus",
                    "gpu_manufacturer",
                    "board_manufacturer",
                ] {
                    row[key] = old[key].clone();
                }
            } else {
                row["architecture"] = json!(nvml
                    .query::<u32>(h, b"nvmlDeviceGetArchitecture")
                    .and_then(architecture));
                row["cuda_cores"] = json!(nvml.query::<u32>(h, b"nvmlDeviceGetNumGpuCores"));
                row["memory_bus"] = json!(nvml.query::<u32>(h, b"nvmlDeviceGetMemoryBusWidth"));
                row["vbios"] = json!(nvml.vbios(h));
                row["gpu_manufacturer"] =
                    json!(pci_vendor(&pci, "vendor").or(Some("NVIDIA".into())));
                row["board_manufacturer"] = json!(pci_vendor(&pci, "subsystem_vendor"));
                if let Some((sm, major, minor)) = cuda_attributes(&pci) {
                    row["sm_count"] = json!(sm);
                    row["compute_capability"] = json!(format!("{major}.{minor}"));
                    row["tensor_cores"] = json!(tensor_cores(sm, major, minor));
                }
            }
            row["pcie_retries"] = json!(nvml.query::<u32>(h, b"nvmlDeviceGetPcieReplayCounter"));
            // Read-only global clock-offset queries. Successful zero is a real value.
            row["actual_core_offset"] = json!(nvml.query::<i32>(h, b"nvmlDeviceGetGpcClkVfOffset"));
            row["actual_memory_offset"] =
                json!(nvml.query::<i32>(h, b"nvmlDeviceGetMemClkVfOffset"));
            if let Some([gpu, mem]) = nvml.query::<[u32; 2]>(h, b"nvmlDeviceGetUtilizationRates") {
                row["gpu_utilization"] = json!(gpu);
                row["memory_utilization"] = json!(mem);
            }
            if let Some(reason) = nvml
                .query::<u64>(h, b"nvmlDeviceGetCurrentClocksEventReasons")
                .or_else(|| nvml.query::<u64>(h, b"nvmlDeviceGetCurrentClocksThrottleReasons"))
            {
                row["thermal_throttling"] = json!(reason & 0x60 != 0);
                row["power_throttling"] = json!(reason & 0x84 != 0);
            }
            row["memory_temperature"] = json!(nvml.memory_temp(h));
            if !row["memory_temperature"].is_null() {
                row["memory_temperature_source"] = json!("NVML memory temperature field");
            }
        }
    }
    #[cfg(target_os = "linux")]
    let _ = nvapi_sensors(rows);
}

#[cfg(all(test, target_os = "linux"))]
#[test]
fn nvapi_thermal_channels_require_driver_primary_mapping_and_valid_mask() {
    assert_eq!(std::mem::size_of::<ThermalInfo>(), 2736);
    assert_eq!(std::mem::size_of::<ThermalStatus>(), 168);
    let mut info = ThermalInfo {
        version: 0,
        mask: 3,
        reserved: [0; 32],
        channels: [[0; 21]; 32],
        primary: [0, 1, 255, 255, 255],
    };
    let mut status = ThermalStatus {
        version: 0,
        mask: 3,
        reserved: [0; 32],
        temperatures: [0; 32],
    };
    status.temperatures[1] = 256 * 63 + 128;
    assert_eq!(channel_temperature(&info, &status, 1), Some(63.5));
    assert_eq!(channel_temperature(&info, &status, 3), None);
    info.primary[3] = 1;
    status.mask = 1;
    assert_eq!(channel_temperature(&info, &status, 3), None);
}
