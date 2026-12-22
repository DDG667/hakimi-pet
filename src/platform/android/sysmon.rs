use crate::platform::HwStatus;
use std::fs;
use std::path::Path;

#[derive(Default)]
pub struct AndroidSysMon;

impl AndroidSysMon {
    pub fn new() -> Self {
        Self
    }

    pub fn query(&mut self) -> HwStatus {
        let (gpu_temp, cpu_temp) = read_thermal_temps();
        HwStatus {
            gpu_temp,
            cpu_temp,
            ram_pct: read_ram_pct(),
            dgpu_asleep: false,
        }
    }
}

pub fn read_ram_pct() -> Option<u8> {
    let content = fs::read_to_string("/proc/meminfo").ok()?;
    let mut total: u64 = 0;
    let mut avail: u64 = 0;
    for line in content.lines() {
        if let Some(rest) = line.strip_prefix("MemTotal:") {
            total = rest.split_whitespace().next()?.parse().ok()?;
        } else if let Some(rest) = line.strip_prefix("MemAvailable:") {
            avail = rest.split_whitespace().next()?.parse().ok()?;
        }
        if total > 0 && avail > 0 {
            break;
        }
    }
    if total == 0 {
        return None;
    }
    let used = total.saturating_sub(avail);
    Some(
        ((used as f64 / total as f64) * 100.0)
            .round()
            .clamp(0.0, 100.0) as u8,
    )
}

fn read_temp_celsius(path: &Path) -> Option<i32> {
    let raw = fs::read_to_string(path).ok()?;
    let value: f64 = raw.trim().parse().ok()?;
    let celsius = if value > 500.0 { value / 1000.0 } else { value };
    let rounded = celsius.round() as i32;
    (-20..=150).contains(&rounded).then_some(rounded)
}

fn read_thermal_temps() -> (Option<i32>, Option<i32>) {
    let mut gpu_temp: Option<i32> = None;
    let mut cpu_temp: Option<i32> = None;
    let Ok(entries) = fs::read_dir("/sys/class/thermal") else {
        return (None, None);
    };
    for entry in entries.flatten() {
        let name = entry.file_name();
        let name = name.to_string_lossy();
        if !name.starts_with("thermal_zone") {
            continue;
        }
        let dir = entry.path();
        let zone_type = fs::read_to_string(dir.join("type"))
            .unwrap_or_default()
            .trim()
            .to_ascii_lowercase();
        if zone_type.contains("battery")
            || zone_type.contains("charger")
            || zone_type.contains("skin")
        {
            continue;
        }
        let Some(temp) = read_temp_celsius(&dir.join("temp")) else {
            continue;
        };
        if zone_type.contains("gpu") && (gpu_temp.is_none() || temp > gpu_temp.unwrap_or(temp)) {
            gpu_temp = Some(temp);
        } else if (zone_type.contains("cpu")
            || zone_type.contains("soc")
            || zone_type.contains("cluster")
            || zone_type.contains("tsens")
            || zone_type.contains("core"))
            && (cpu_temp.is_none() || temp > cpu_temp.unwrap_or(temp))
        {
            cpu_temp = Some(temp);
        }
    }
    (gpu_temp, cpu_temp)
}
