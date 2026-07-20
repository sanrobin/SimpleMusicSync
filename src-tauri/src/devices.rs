use crate::models::{Device, DeviceType};

/// Detect connected removable USB mass storage devices.
pub fn list_devices() -> Vec<Device> {
    #[cfg(target_os = "windows")]
    {
        list_devices_windows()
    }

    #[cfg(target_os = "linux")]
    {
        list_devices_linux()
    }

    #[cfg(not(any(target_os = "windows", target_os = "linux")))]
    {
        Vec::new()
    }
}

// ── Windows Implementation ──────────────────────────────────────────

#[cfg(target_os = "windows")]
fn list_devices_windows() -> Vec<Device> {
    use std::ffi::OsString;
    use std::os::windows::ffi::OsStringExt;
    use windows::Win32::Storage::FileSystem::{
        GetDiskFreeSpaceExW, GetDriveTypeW, GetLogicalDriveStringsW, GetVolumeInformationW,
    };
    use windows::core::PCWSTR;

    let mut devices = Vec::new();
    let mut buffer = vec![0u16; 512];

    let len = unsafe { GetLogicalDriveStringsW(Some(&mut buffer)) };

    if len == 0 {
        return devices;
    }

    // Parse null-separated drive strings
    let mut start = 0;
    for i in 0..len as usize {
        if buffer[i] == 0 {
            if start < i {
                let drive_wide = &buffer[start..=i];
                let drive_str = OsString::from_wide(&buffer[start..i])
                    .to_string_lossy()
                    .to_string();

                let drive_ptr = PCWSTR(drive_wide.as_ptr());

                // Check if it's a removable drive
                let drive_type = unsafe { GetDriveTypeW(drive_ptr) };

                // DRIVE_REMOVABLE = 2
                if drive_type.0 == 2 {
                    // Get volume info
                    let mut vol_name = vec![0u16; 256];
                    let mut fs_name = vec![0u16; 256];
                    let mut serial = 0u32;

                    let has_info = unsafe {
                        GetVolumeInformationW(
                            drive_ptr,
                            Some(&mut vol_name),
                            Some(&mut serial),
                            None,
                            None,
                            Some(&mut fs_name),
                        )
                        .is_ok()
                    };

                    let volume_label = if has_info {
                        let end = vol_name.iter().position(|&c| c == 0).unwrap_or(vol_name.len());
                        OsString::from_wide(&vol_name[..end])
                            .to_string_lossy()
                            .to_string()
                    } else {
                        String::new()
                    };

                    let name = if volume_label.is_empty() {
                        format!("Removable Drive ({})", drive_str.trim_end_matches('\\'))
                    } else {
                        format!("{} ({})", volume_label, drive_str.trim_end_matches('\\'))
                    };

                    // Get free/total space
                    let mut free_bytes = 0u64;
                    let mut total_bytes = 0u64;

                    let _ = unsafe {
                        GetDiskFreeSpaceExW(
                            drive_ptr,
                            None,
                            Some(&mut total_bytes as *mut u64),
                            Some(&mut free_bytes as *mut u64),
                        )
                    };

                    devices.push(Device {
                        id: format!("usb-{}", drive_str.trim_end_matches('\\')),
                        name,
                        device_type: DeviceType::UsbMassStorage,
                        mount_path: Some(drive_str),
                        total_space: total_bytes,
                        free_space: free_bytes,
                        is_writable: true,
                    });
                }
            }
            start = i + 1;
        }
    }

    devices
}

// ── Linux Implementation ────────────────────────────────────────────

#[cfg(target_os = "linux")]
fn list_devices_linux() -> Vec<Device> {
    use std::fs;
    use std::path::Path;

    let mut devices = Vec::new();

    // Read /proc/mounts to find mounted filesystems
    let mounts = match fs::read_to_string("/proc/mounts") {
        Ok(m) => m,
        Err(_) => return devices,
    };

    for line in mounts.lines() {
        let parts: Vec<&str> = line.split_whitespace().collect();
        if parts.len() < 2 {
            continue;
        }

        let device_path = parts[0];
        let mount_point = parts[1];

        // Only check removable media mount points
        let is_removable_path = mount_point.starts_with("/media/")
            || mount_point.starts_with("/mnt/")
            || mount_point.starts_with("/run/media/");

        if !is_removable_path {
            continue;
        }

        // Skip if not a real block device
        if !device_path.starts_with("/dev/") {
            continue;
        }

        // Check if the device is removable
        let dev_name = device_path
            .rsplit('/')
            .next()
            .unwrap_or("")
            .trim_end_matches(|c: char| c.is_ascii_digit());

        let removable_path = format!("/sys/block/{}/removable", dev_name);
        let is_removable = fs::read_to_string(&removable_path)
            .map(|v| v.trim() == "1")
            .unwrap_or(false);

        if !is_removable {
            continue;
        }

        // Get volume label from mount point
        let label = Path::new(mount_point)
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or("Removable Drive")
            .to_string();

        // Get space info using statvfs
        let (total, free) = get_space_info_linux(mount_point);

        devices.push(Device {
            id: format!("usb-{}", device_path.replace('/', "-")),
            name: label,
            device_type: DeviceType::UsbMassStorage,
            mount_path: Some(mount_point.to_string()),
            total_space: total,
            free_space: free,
            is_writable: true,
        });
    }

    devices
}

#[cfg(target_os = "linux")]
fn get_space_info_linux(path: &str) -> (u64, u64) {
    use std::process::Command;

    // Use df to get space info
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
