//! Graphics card load (PDH GPU Engine) and temperature (D3DKMT), with no admin rights.
use std::collections::HashMap;
use std::time::{Duration, Instant};
use windows::core::{w, PCWSTR};
use windows::core::BOOL;
use windows::Win32::Foundation::LUID;
use windows::Win32::System::Performance::{
    PdhAddEnglishCounterW, PdhCloseQuery, PdhCollectQueryData, PdhGetFormattedCounterArrayW, PdhOpenQueryW,
    PDH_FMT_COUNTERVALUE_ITEM_W, PDH_FMT_DOUBLE, PDH_HCOUNTER, PDH_HQUERY,
};

const PDH_MORE_DATA: u32 = 0x8000_07D2;
const KMTQAITYPE_ADAPTERPERFDATA: u32 = 62;
const TEMP_INTERVAL: Duration = Duration::from_secs(2);

#[repr(C)]
struct AdapterInfo {
    h_adapter: u32,
    adapter_luid: LUID,
    num_of_sources: u32,
    present_move_regions_preferred: BOOL,
}
#[repr(C)]
struct EnumAdapters2 {
    num_adapters: u32,
    p_adapters: *mut AdapterInfo,
}
#[repr(C)]
struct QueryAdapterInfo {
    h_adapter: u32,
    type_: u32,
    private_driver_data: *mut u8,
    private_driver_data_size: u32,
}
#[repr(C)]
struct CloseAdapter {
    h_adapter: u32,
}

#[link(name = "gdi32")]
extern "system" {
    fn D3DKMTEnumAdapters2(p: *mut EnumAdapters2) -> i32;
    fn D3DKMTQueryAdapterInfo(p: *const QueryAdapterInfo) -> i32;
    fn D3DKMTCloseAdapter(p: *const CloseAdapter) -> i32;
}

pub struct Gpu {
    pdh: Option<(PDH_HQUERY, PDH_HCOUNTER)>,
    has_baseline: bool,
    last_temp: Option<f32>,
    temp_at: Option<Instant>,
}

impl Gpu {
    pub fn new() -> Self {
        let pdh = unsafe { open_pdh() };
        Self { pdh, has_baseline: false, last_temp: None, temp_at: None }
    }

    /// Returns `(load 0..1, temp_c)`. The first call only establishes the PDH baseline.
    pub fn read(&mut self) -> (Option<f32>, Option<f32>) {
        let load = self.read_load();
        let now = Instant::now();
        if self.temp_at.is_none_or(|t| now.saturating_duration_since(t) >= TEMP_INTERVAL) {
            self.last_temp = read_temperature();
            self.temp_at = Some(now);
        }
        (load, self.last_temp)
    }

    fn read_load(&mut self) -> Option<f32> {
        let (query, counter) = self.pdh?;
        unsafe {
            if PdhCollectQueryData(query) != 0 {
                return None;
            }
            if !self.has_baseline {
                self.has_baseline = true;
                return None;
            }
            let mut bytes = 0u32;
            let mut count = 0u32;
            let status = PdhGetFormattedCounterArrayW(counter, PDH_FMT_DOUBLE, &mut bytes, &mut count, None);
            if status == 0 && count == 0 {
                return Some(0.0);
            }
            if status != PDH_MORE_DATA || bytes == 0 {
                return None;
            }
            let len = (bytes as usize).div_ceil(size_of::<PDH_FMT_COUNTERVALUE_ITEM_W>());
            let mut buf: Vec<PDH_FMT_COUNTERVALUE_ITEM_W> = vec![std::mem::zeroed(); len];
            if PdhGetFormattedCounterArrayW(counter, PDH_FMT_DOUBLE, &mut bytes, &mut count, Some(buf.as_mut_ptr())) != 0 {
                return None;
            }
            let items = buf[..count as usize].iter().filter_map(|item| {
                if (item.FmtValue.CStatus != 0 && item.FmtValue.CStatus != 1) || item.szName.is_null() {
                    return None;
                }
                let name = item.szName.to_string().ok()?;
                let val = item.FmtValue.Anonymous.doubleValue;
                val.is_finite().then_some((name, val))
            });
            Some(max_engine_load(items))
        }
    }
}

impl Drop for Gpu {
    fn drop(&mut self) {
        if let Some((query, _)) = self.pdh.take() {
            unsafe {
                PdhCloseQuery(query);
            }
        }
    }
}

unsafe fn open_pdh() -> Option<(PDH_HQUERY, PDH_HCOUNTER)> {
    let mut query: PDH_HQUERY = std::mem::zeroed();
    if PdhOpenQueryW(PCWSTR::null(), 0, &mut query) != 0 {
        return None;
    }
    let mut counter: PDH_HCOUNTER = std::mem::zeroed();
    if PdhAddEnglishCounterW(query, w!(r"\GPU Engine(*)\Utilization Percentage"), 0, &mut counter) != 0 {
        PdhCloseQuery(query);
        return None;
    }
    Some((query, counter))
}

/// Group instances by the text starting at `"luid_"`, sum within each group, and return the max in `0.0..=1.0`.
fn max_engine_load(items: impl Iterator<Item = (String, f64)>) -> f32 {
    let mut groups: HashMap<String, f64> = HashMap::new();
    for (name, val) in items {
        let key = match name.find("luid_") {
            Some(i) => &name[i..],
            None => name.as_str(),
        };
        *groups.entry(key.to_owned()).or_insert(0.0) += val;
    }
    let peak = groups.into_values().fold(0.0f64, f64::max);
    (peak.clamp(0.0, 100.0) / 100.0) as f32
}

fn read_temperature() -> Option<f32> {
    unsafe {
        let mut req = EnumAdapters2 { num_adapters: 0, p_adapters: std::ptr::null_mut() };
        if D3DKMTEnumAdapters2(&mut req) != 0 || req.num_adapters == 0 {
            return None;
        }
        let mut adapters: Vec<AdapterInfo> = (0..req.num_adapters).map(|_| std::mem::zeroed()).collect();
        req.p_adapters = adapters.as_mut_ptr();
        if D3DKMTEnumAdapters2(&mut req) != 0 {
            return None;
        }
        let mut best: Option<f32> = None;
        for a in &adapters[..req.num_adapters as usize] {
            let mut buf = [0u8; 64];
            let q = QueryAdapterInfo {
                h_adapter: a.h_adapter,
                type_: KMTQAITYPE_ADAPTERPERFDATA,
                private_driver_data: buf.as_mut_ptr(),
                private_driver_data_size: buf.len() as u32,
            };
            if D3DKMTQueryAdapterInfo(&q) == 0 {
                let raw = u32::from_le_bytes(buf[56..60].try_into().unwrap());
                if let Some(c) = valid_temp(raw) {
                    best = Some(best.map_or(c, |b| b.max(c)));
                }
            }
            D3DKMTCloseAdapter(&CloseAdapter { h_adapter: a.h_adapter });
        }
        best
    }
}

fn valid_temp(tenths_c: u32) -> Option<f32> {
    let c = tenths_c as f32 / 10.0;
    (1.0..=150.0).contains(&c).then_some(c)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn groups_by_luid_and_clamps() {
        let data = [
            ("pid_100_luid_0x0_0x1_phys_0_eng_0_engtype_3D".to_owned(), 25.0),
            ("pid_200_luid_0x0_0x1_phys_0_eng_0_engtype_3D".to_owned(), 30.0),
            ("pid_100_luid_0x0_0x1_phys_0_eng_1_engtype_Copy".to_owned(), 10.0),
            ("pid_300_luid_0x0_0x2_phys_0_eng_0_engtype_3D".to_owned(), 120.0),
        ];
        assert!((max_engine_load(data.into_iter()) - 1.0).abs() < 1e-6);

        let normal = [
            ("pid_100_luid_0x0_0x1_phys_0_eng_0_engtype_3D".to_owned(), 18.0),
            ("pid_200_luid_0x0_0x1_phys_0_eng_0_engtype_3D".to_owned(), 24.0),
            ("pid_100_luid_0x0_0x1_phys_0_eng_1_engtype_Copy".to_owned(), 15.0),
        ];
        assert!((max_engine_load(normal.into_iter()) - 0.42).abs() < 1e-6);
    }

    #[test]
    fn temperature_range_is_1_to_150_c() {
        assert_eq!(valid_temp(0), None);
        assert_eq!(valid_temp(9), None);
        assert_eq!(valid_temp(10), Some(1.0));
        assert_eq!(valid_temp(520), Some(52.0));
        assert_eq!(valid_temp(1500), Some(150.0));
        assert_eq!(valid_temp(1501), None);
    }
}
