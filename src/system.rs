//! Lightweight system queries for multi-monitor work areas.
//! Modeled after !StayAlone's `src/system.rs`.

use std::mem::{size_of, zeroed};

use windows_sys::Win32::Foundation::POINT;
use windows_sys::Win32::Graphics::Gdi::{
    GetMonitorInfoW, MonitorFromPoint, MONITORINFO, MONITOR_DEFAULTTONEAREST,
};
use windows_sys::Win32::System::SystemInformation::GetTickCount;
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{GetLastInputInfo, LASTINPUTINFO};
use windows_sys::Win32::UI::Shell::{
    SHQueryUserNotificationState, QUERY_USER_NOTIFICATION_STATE, QUNS_BUSY, QUNS_PRESENTATION_MODE,
    QUNS_RUNNING_D3D_FULL_SCREEN,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    GetCursorPos, GetSystemMetrics, SM_CXVIRTUALSCREEN, SM_CYVIRTUALSCREEN, SM_XVIRTUALSCREEN,
    SM_YVIRTUALSCREEN,
};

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

pub unsafe fn cursor() -> POINT {
    let mut p = POINT { x: 0, y: 0 };
    GetCursorPos(&mut p);
    p
}

/// Há quanto tempo não há teclado nem mouse (só o "quando", nunca as teclas).
pub unsafe fn idle_ms() -> u32 {
    let mut info = LASTINPUTINFO {
        cbSize: size_of::<LASTINPUTINFO>() as u32,
        dwTime: 0,
    };
    if GetLastInputInfo(&mut info) == 0 {
        return u32::MAX;
    }
    GetTickCount().wrapping_sub(info.dwTime)
}

/// Jogo, vídeo em tela cheia ou apresentação: hora de sair da frente.
pub unsafe fn fullscreen_app_running() -> bool {
    let mut state: QUERY_USER_NOTIFICATION_STATE = 0;
    SHQueryUserNotificationState(&mut state) >= 0
        && matches!(
            state,
            QUNS_BUSY | QUNS_RUNNING_D3D_FULL_SCREEN | QUNS_PRESENTATION_MODE
        )
}

/// Work area (excluding taskbar) of the monitor nearest to `p`.
pub unsafe fn bounds_at(p: POINT) -> Bounds {
    let mut mi: MONITORINFO = zeroed();
    mi.cbSize = size_of::<MONITORINFO>() as u32;
    GetMonitorInfoW(MonitorFromPoint(p, MONITOR_DEFAULTTONEAREST), &mut mi);
    let r = mi.rcWork;
    Bounds {
        left: r.left,
        top: r.top,
        right: r.right,
        bottom: r.bottom,
    }
}

/// Virtual screen bounds across all connected monitors.
pub unsafe fn virtual_bounds() -> Bounds {
    let left = GetSystemMetrics(SM_XVIRTUALSCREEN);
    let top = GetSystemMetrics(SM_YVIRTUALSCREEN);
    let w = GetSystemMetrics(SM_CXVIRTUALSCREEN).max(1);
    let h = GetSystemMetrics(SM_CYVIRTUALSCREEN).max(1);
    Bounds {
        left,
        top,
        right: left + w,
        bottom: top + h,
    }
}

/// Clamp a saved window position into the virtual screen (keeping a grab margin),
/// preventing a lost off-screen duck when a secondary monitor is disconnected.
pub fn clamp_to_virtual(x: i32, y: i32, win_w: i32, win_h: i32, virt: Bounds) -> (i32, i32) {
    let margin = 24;
    let min_x = virt.left - win_w + margin;
    let max_x = virt.right - margin;
    let min_y = virt.top - win_h + margin;
    let max_y = virt.bottom - margin;
    let cx = if min_x <= max_x {
        x.clamp(min_x, max_x)
    } else {
        virt.left
    };
    let cy = if min_y <= max_y {
        y.clamp(min_y, max_y)
    } else {
        virt.top
    };
    (cx, cy)
}

#[cfg(test)]
mod tests {
    use super::*;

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
    fn clamp_to_virtual_supports_negative_secondary_monitor() {
        let virt = Bounds {
            left: -1920,
            top: 0,
            right: 1920,
            bottom: 1080,
        };
        assert_eq!(
            clamp_to_virtual(-2500, 100, 144, 128, virt),
            (-1920 - 144 + 24, 100)
        );
    }
}
