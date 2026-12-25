//! Lightweight system queries for multi-monitor work areas.
//! Modeled after !StayAlone's `src/system.rs`.

use std::mem::{size_of, zeroed};

use windows_sys::Win32::Foundation::{BOOL, LPARAM, POINT, RECT};
use windows_sys::Win32::Graphics::Gdi::{
    EnumDisplayMonitors, GetMonitorInfoW, MonitorFromPoint, HDC, HMONITOR, MONITORINFO,
    MONITORINFOEXW, MONITOR_DEFAULTTONEAREST,
};
use windows_sys::Win32::System::SystemInformation::GetLocalTime;
use windows_sys::Win32::UI::Shell::{
    SHQueryUserNotificationState, QUERY_USER_NOTIFICATION_STATE, QUNS_BUSY, QUNS_PRESENTATION_MODE,
    QUNS_RUNNING_D3D_FULL_SCREEN,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    GetCursorPos, GetSystemMetrics, SystemParametersInfoW, SM_CXSCREEN, SM_CYSCREEN,
    SPI_GETCLIENTAREAANIMATION,
};

#[derive(Debug, Clone)]
pub struct Monitor {
    pub device: String,
    pub work: Bounds,
    pub primary: bool,
}

/// Snapshot only: HMONITOR handles never survive a display-change event.
pub unsafe fn monitors() -> Vec<Monitor> {
    unsafe extern "system" fn collect(
        handle: HMONITOR,
        _: HDC,
        _: *mut RECT,
        data: LPARAM,
    ) -> BOOL {
        let mut info: MONITORINFOEXW = zeroed();
        info.monitorInfo.cbSize = size_of::<MONITORINFOEXW>() as u32;
        if GetMonitorInfoW(handle, &mut info.monitorInfo) != 0 {
            let r = info.monitorInfo.rcWork;
            if r.right > r.left && r.bottom > r.top {
                let len = info
                    .szDevice
                    .iter()
                    .position(|&c| c == 0)
                    .unwrap_or(info.szDevice.len());
                (*(data as *mut Vec<Monitor>)).push(Monitor {
                    device: String::from_utf16_lossy(&info.szDevice[..len]),
                    work: Bounds {
                        left: r.left,
                        top: r.top,
                        right: r.right,
                        bottom: r.bottom,
                    },
                    primary: info.monitorInfo.dwFlags & 1 != 0,
                });
            }
        }
        1
    }
    let mut monitors: Vec<Monitor> = Vec::new();
    if EnumDisplayMonitors(
        std::ptr::null_mut(),
        std::ptr::null(),
        Some(collect),
        &mut monitors as *mut Vec<Monitor> as LPARAM,
    ) == 0
    {
        monitors.clear();
    }
    monitors.sort_by(|a, b| b.primary.cmp(&a.primary).then(a.device.cmp(&b.device)));
    monitors
}

/// Clamp to an actual work area, never the bounding box of all monitors.
/// The caller can pass the visible sprite body instead of transparent padding.
pub fn recover_rect(x: i32, y: i32, width: i32, height: i32, areas: &[Bounds]) -> (i32, i32) {
    areas
        .iter()
        .map(|area| area.clamp_rect(x, y, width, height))
        .min_by_key(|&(cx, cy)| {
            let dx = i64::from(cx) - i64::from(x);
            let dy = i64::from(cy) - i64::from(y);
            dx * dx + dy * dy
        })
        .unwrap_or((x, y))
}

pub unsafe fn device_at(point: POINT) -> Option<String> {
    monitors()
        .into_iter()
        .min_by_key(|monitor| {
            let (x, y) = monitor.work.clamp_rect(point.x, point.y, 1, 1);
            (i64::from(x) - i64::from(point.x)).pow(2) + (i64::from(y) - i64::from(point.y)).pow(2)
        })
        .map(|monitor| monitor.device)
}

pub fn recover_residence(
    rect: Bounds,
    preferred: Option<&str>,
    saved: Option<(i32, i32)>,
    monitors: &[Monitor],
) -> (i32, i32) {
    let selected = preferred.and_then(|device| monitors.iter().find(|m| m.device == device));
    let center = (
        (i64::from(rect.left) + i64::from(rect.right)) / 2,
        (i64::from(rect.top) + i64::from(rect.bottom)) / 2,
    );
    let (x, y) = if selected.is_some_and(|m| {
        center.0 < i64::from(m.work.left)
            || center.0 >= i64::from(m.work.right)
            || center.1 < i64::from(m.work.top)
            || center.1 >= i64::from(m.work.bottom)
    }) {
        saved.unwrap_or((rect.left, rect.top))
    } else {
        (rect.left, rect.top)
    };
    let areas: Vec<_> = selected
        .map(|m| vec![m.work])
        .unwrap_or_else(|| monitors.iter().map(|m| m.work).collect());
    recover_rect(x, y, rect.right - rect.left, rect.bottom - rect.top, &areas)
}

/// Monitor work-area rectangle (excludes taskbar/docked bars).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Bounds {
    pub left: i32,
    pub top: i32,
    pub right: i32,
    pub bottom: i32,
}

impl Bounds {
    /// Clamp a `(win_w, win_h)` rectangle so it stays completely inside this work area.
    pub fn clamp_rect(&self, x: i32, y: i32, win_w: i32, win_h: i32) -> (i32, i32) {
        let max_x = (self.right - win_w).max(self.left);
        let max_y = (self.bottom - win_h).max(self.top);
        (x.clamp(self.left, max_x), y.clamp(self.top, max_y))
    }

    /// Default resting corner: bottom-right of the work area with comfortable margin.
    pub fn default_duck_pos(&self, win_w: i32, win_h: i32, margin: i32) -> (i32, i32) {
        self.clamp_rect(
            self.right - win_w - margin,
            self.bottom - win_h - margin,
            win_w,
            win_h,
        )
    }
}

/// "Efeitos de animação" do Windows. Sem resposta, vale o padrão: ligados.
pub fn animations_enabled() -> bool {
    let mut on: BOOL = 1;
    let read = unsafe {
        SystemParametersInfoW(
            SPI_GETCLIENTAREAANIMATION,
            0,
            (&mut on as *mut BOOL).cast(),
            0,
        )
    };
    read == 0 || on != 0
}

/// Hora local: (hora, minuto).
pub fn local_clock() -> (u32, u32) {
    let mut time = unsafe { std::mem::zeroed() };
    unsafe { GetLocalTime(&mut time) };
    (time.wHour.into(), time.wMinute.into())
}

pub unsafe fn cursor() -> POINT {
    let mut p = POINT { x: 0, y: 0 };
    GetCursorPos(&mut p);
    p
}

/// Jogo, vídeo em tela cheia ou apresentação: hora de sair da frente.
pub unsafe fn fullscreen_app_running() -> bool {
    let mut state: QUERY_USER_NOTIFICATION_STATE = 0;
    let status = SHQueryUserNotificationState(&mut state);
    crate::diagnostics::event("notification_state", state as i64, status as i64);
    status >= 0
        && matches!(
            state,
            QUNS_BUSY | QUNS_RUNNING_D3D_FULL_SCREEN | QUNS_PRESENTATION_MODE
        )
}

/// Work area (excluding taskbar) of the monitor nearest to `p`.
pub unsafe fn bounds_at(p: POINT) -> Bounds {
    let mut mi: MONITORINFO = zeroed();
    mi.cbSize = size_of::<MONITORINFO>() as u32;
    if GetMonitorInfoW(MonitorFromPoint(p, MONITOR_DEFAULTTONEAREST), &mut mi) == 0 {
        return Bounds {
            left: 0,
            top: 0,
            right: GetSystemMetrics(SM_CXSCREEN).max(1),
            bottom: GetSystemMetrics(SM_CYSCREEN).max(1),
        };
    }
    let r = mi.rcWork;
    Bounds {
        left: r.left,
        top: r.top,
        right: r.right,
        bottom: r.bottom,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn unavailable_residence_falls_back_and_returns_without_changing_saved_position() {
        let primary = Monitor {
            device: r"\\.\DISPLAY1".into(),
            primary: true,
            work: Bounds {
                left: 0,
                top: 0,
                right: 1920,
                bottom: 1040,
            },
        };
        let secondary = Monitor {
            device: r"\\.\DISPLAY2".into(),
            primary: false,
            work: Bounds {
                left: -1280,
                top: -1024,
                right: 0,
                bottom: 0,
            },
        };
        let original = Bounds {
            left: -900,
            top: -800,
            right: -788,
            bottom: -692,
        };
        let saved = Some((original.left, original.top));
        let fallback = recover_residence(
            original,
            Some(&secondary.device),
            saved,
            std::slice::from_ref(&primary),
        );
        assert_eq!(fallback, (0, 0));
        let temporary = Bounds {
            left: fallback.0,
            top: fallback.1,
            right: fallback.0 + 112,
            bottom: fallback.1 + 108,
        };
        assert_eq!(
            recover_residence(
                temporary,
                Some(&secondary.device),
                saved,
                &[primary, secondary.clone()]
            ),
            (-900, -800)
        );
    }

    #[test]
    fn clamps_inside_monitor_work_area() {
        let b = Bounds {
            left: 0,
            top: 0,
            right: 1920,
            bottom: 1040,
        };
        assert_eq!(b.clamp_rect(5000, -100, 144, 128), (1776, 0));
    }

    #[test]
    fn recovery_handles_l_shaped_gaps_and_negative_coordinates() {
        let main = Bounds {
            left: 0,
            top: 0,
            right: 1920,
            bottom: 1040,
        };
        let above_left = Bounds {
            left: -1280,
            top: -1024,
            right: 0,
            bottom: 0,
        };
        let areas = [main, above_left];
        let (x, y) = recover_rect(-800, 300, 112, 108, &areas);
        assert!(
            areas.iter().any(|a| a.clamp_rect(x, y, 112, 108) == (x, y)),
            "gap recovery must reach a real monitor"
        );
        assert_eq!(recover_rect(-1000, -800, 112, 108, &areas), (-1000, -800));
        assert_eq!(recover_rect(-2500, 100, 112, 108, &[main]), (0, 100));
        assert_eq!(recover_rect(4000, 3000, 112, 108, &[main]), (1808, 932));
        assert_eq!(recover_rect(-20, 40, 112, 108, &[]), (-20, 40));
    }
}
