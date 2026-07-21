use crate::models::{Device, DeviceType};

/// Detect MTP (Media Transfer Protocol) devices.
/// Uses platform-specific approaches:
/// - Windows: WPD (Windows Portable Devices) COM interface
/// - Linux: gio/gvfs mount paths
pub fn list_mtp_devices() -> Vec<Device> {
    #[cfg(target_os = "windows")]
    {
        list_mtp_windows()
    }

    #[cfg(target_os = "linux")]
    {
        list_mtp_linux()
    }

    #[cfg(not(any(target_os = "windows", target_os = "linux")))]
    {
        Vec::new()
    }
}

// ── Windows MTP via WPD COM ─────────────────────────────────────────

#[cfg(target_os = "windows")]
fn list_mtp_windows() -> Vec<Device> {
    use std::ffi::OsString;
    use std::os::windows::ffi::OsStringExt;
    use windows::core::{PCWSTR, PWSTR, HSTRING};
    use windows::Win32::Devices::PortableDevices::*;
    use windows::Win32::System::Com::*;

    let mut devices = Vec::new();

    // Initialize COM
    unsafe {
        let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
    }

    // Create the portable device manager
    let manager: Result<IPortableDeviceManager, _> = unsafe {
        CoCreateInstance(
            &PortableDeviceManager,
            None,
            CLSCTX_ALL,
        )
    };

    let manager = match manager {
        Ok(m) => m,
        Err(e) => {
            log::warn!("Failed to create WPD manager: {}", e);
            return devices;
        }
    };

    // Get device count
    let mut count = 0u32;
    let result = unsafe { manager.GetDevices(std::ptr::null_mut(), &mut count) };
    if result.is_err() || count == 0 {
        return devices;
    }

    // Get device IDs
    let mut device_ids: Vec<PWSTR> = vec![PWSTR::null(); count as usize];
    let result = unsafe { manager.GetDevices(device_ids.as_mut_ptr(), &mut count) };
    if result.is_err() {
        return devices;
    }

    for i in 0..count as usize {
        let device_id_pwstr = device_ids[i];
        if device_id_pwstr.is_null() {
            continue;
        }

        // Get device friendly name
        let name = get_wpd_device_name(&manager, device_id_pwstr);
        let device_id_str = unsafe {
            device_id_pwstr.to_string().unwrap_or_else(|_| format!("mtp-device-{}", i))
        };

        // Try to get storage info
        let (total_space, free_space) = get_wpd_storage_info(device_id_pwstr);

        devices.push(Device {
            id: format!("mtp-{}", i),
            name: name.unwrap_or_else(|| format!("MTP Device {}", i + 1)),
            device_type: DeviceType::Mtp,
            mount_path: Some(device_id_str),
            total_space,
            free_space,
            is_writable: true,
        });

        // Free the device ID string
        unsafe {
            CoTaskMemFree(Some(device_id_pwstr.0 as *const _));
        }
    }

    devices
}

#[cfg(target_os = "windows")]
fn get_wpd_device_name(
    manager: &windows::Win32::Devices::PortableDevices::IPortableDeviceManager,
    device_id: windows::core::PWSTR,
) -> Option<String> {
    use std::ffi::OsString;
    use std::os::windows::ffi::OsStringExt;

    let mut name_len = 0u32;
    let _ = unsafe {
        manager.GetDeviceFriendlyName(
            windows::core::PCWSTR(device_id.0),
            windows::core::PWSTR(std::ptr::null_mut()),
            &mut name_len,
        )
    };

    if name_len == 0 {
        return None;
    }

    let mut name_buf = vec![0u16; name_len as usize];
    let result = unsafe {
        manager.GetDeviceFriendlyName(
            windows::core::PCWSTR(device_id.0),
            windows::core::PWSTR(name_buf.as_mut_ptr()),
            &mut name_len,
        )
    };

    if result.is_ok() {
        let end = name_buf.iter().position(|&c| c == 0).unwrap_or(name_buf.len());
        Some(
            OsString::from_wide(&name_buf[..end])
                .to_string_lossy()
                .to_string(),
        )
    } else {
        None
    }
}

#[cfg(target_os = "windows")]
fn get_wpd_storage_info(
    _device_id: windows::core::PWSTR,
) -> (u64, u64) {
    // Getting storage info requires opening the device and querying storage objects.
    // This is a simplified version - full implementation would enumerate storage objects
    // via IPortableDeviceContent and read WPD_STORAGE_CAPACITY / WPD_STORAGE_FREE_SPACE_IN_BYTES.
    // For now, return 0 and let the sync engine check available space per-transfer.
    (0, 0)
}

/// Copy a file to an MTP device (Windows).
#[cfg(target_os = "windows")]
pub fn mtp_copy_file(
    _device_id: &str,
    _source_path: &str,
    _dest_folder: &str,
) -> Result<(), String> {
    // Full WPD file transfer implementation:
    // 1. Open device with IPortableDevice
    // 2. Navigate to destination folder via IPortableDeviceContent
    // 3. Create new file object with IPortableDeviceContent::CreateObjectWithPropertiesAndData
    // 4. Write file data via the stream
    //
    // This is complex COM code. For V1, we provide the detection infrastructure
    // and delegate actual file transfer to the mounted path when available.
    Err("MTP file transfer via WPD is not yet fully implemented. Please use a device that appears as a mounted drive.".to_string())
}

// ── Linux MTP via gvfs ──────────────────────────────────────────────

#[cfg(target_os = "linux")]
fn list_mtp_linux() -> Vec<Device> {
    let mut devices = Vec::new();

    // Method 1: Check gvfs mount points
    if let Some(gvfs_devices) = detect_gvfs_mtp() {
        devices.extend(gvfs_devices);
    }

    // Method 2: Use gio mount -li to discover MTP devices
    if devices.is_empty() {
        if let Some(gio_devices) = detect_gio_mtp() {
            devices.extend(gio_devices);
        }
    }

    devices
}

#[cfg(target_os = "linux")]
fn detect_gvfs_mtp() -> Option<Vec<Device>> {
    use std::fs;
    use std::path::Path;

    let uid = unsafe { libc::getuid() };
    let gvfs_path = format!("/run/user/{}/gvfs", uid);

    let gvfs_dir = Path::new(&gvfs_path);
    if !gvfs_dir.exists() {
        return None;
    }

    let mut devices = Vec::new();

    if let Ok(entries) = fs::read_dir(gvfs_dir) {
        for entry in entries.flatten() {
            let name = entry.file_name().to_string_lossy().to_string();

            if name.starts_with("mtp:") {
                let mount_path = entry.path().to_string_lossy().to_string();

                // Extract device name from the path
                let device_name = name
                    .strip_prefix("mtp:host=")
                    .unwrap_or(&name)
                    .replace('_', " ")
                    .replace("%20", " ");

                // Get space info
                let (total, free) = get_space_info_linux_mtp(&mount_path);

                devices.push(Device {
                    id: format!("mtp-gvfs-{}", name),
                    name: if device_name.is_empty() {
                        "MTP Device".to_string()
                    } else {
                        device_name
                    },
                    device_type: DeviceType::Mtp,
                    mount_path: Some(mount_path),
                    total_space: total,
                    free_space: free,
                    is_writable: true,
                });
            }
        }
    }

    if devices.is_empty() {
        None
    } else {
        Some(devices)
    }
}

#[cfg(target_os = "linux")]
fn detect_gio_mtp() -> Option<Vec<Device>> {
    use std::process::Command;

    let output = Command::new("gio").args(["mount", "-li"]).output().ok()?;

    let stdout = String::from_utf8_lossy(&output.stdout);
    let mut devices = Vec::new();
    let mut current_name = String::new();
    let mut current_is_mtp = false;

    for line in stdout.lines() {
        let trimmed = line.trim();

        if trimmed.starts_with("Mount(") {
            current_is_mtp = false;
            current_name.clear();
        }

        if let Some(name) = trimmed.strip_prefix("Name: ") {
            current_name = name.to_string();
        }

        if trimmed.contains("mtp://") {
            current_is_mtp = true;
        }

        if trimmed.starts_with("Mount(") || trimmed.is_empty() {
            if current_is_mtp && !current_name.is_empty() {
                devices.push(Device {
                    id: format!("mtp-gio-{}", current_name.replace(' ', "-")),
                    name: current_name.clone(),
                    device_type: DeviceType::Mtp,
                    mount_path: None, // Will be set after mounting
                    total_space: 0,
                    free_space: 0,
                    is_writable: true,
                });
            }
        }
    }

    // Catch the last device
    if current_is_mtp && !current_name.is_empty() {
        devices.push(Device {
            id: format!("mtp-gio-{}", current_name.replace(' ', "-")),
            name: current_name,
            device_type: DeviceType::Mtp,
            mount_path: None,
            total_space: 0,
            free_space: 0,
            is_writable: true,
        });
    }

    if devices.is_empty() {
        None
    } else {
        Some(devices)
    }
}

#[cfg(target_os = "linux")]
fn get_space_info_linux_mtp(path: &str) -> (u64, u64) {
    use std::process::Command;

    let output = Command::new("df")
        .args(["-B1", "--output=size,avail", path])
        .output();

    match output {
        Ok(out) => {
            let stdout = String::from_utf8_lossy(&out.stdout);
            let lines: Vec<&str> = stdout.lines().collect();
            if lines.len() >= 2 {
                let parts: Vec<&str> = lines[1].split_whitespace().collect();
                if parts.len() >= 2 {
                    let total = parts[0].parse::<u64>().unwrap_or(0);
                    let free = parts[1].parse::<u64>().unwrap_or(0);
                    return (total, free);
                }
            }
            (0, 0)
        }
        Err(_) => (0, 0),
    }
}

/// Copy a file to an MTP device (Linux via gvfs mount path).
#[cfg(target_os = "linux")]
pub fn mtp_copy_file(
    _device_id: &str,
    source_path: &str,
    dest_path: &str,
) -> Result<(), String> {
    // On Linux with gvfs, MTP devices are mounted as regular filesystem paths.
    // We can use standard file copy operations.
    std::fs::copy(source_path, dest_path)
        .map(|_| ())
        .map_err(|e| format!("MTP file copy failed: {}", e))
}

/// Get all devices (USB + MTP combined).
pub fn list_all_devices() -> Vec<Device> {
    let mut all = crate::devices::list_devices();
    all.extend(list_mtp_devices());
    all
}
