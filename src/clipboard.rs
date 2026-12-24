//! Copia texto para a área de transferência, só quando a pessoa pede. O Jorge
//! nunca a lê.

use std::time::Duration;

use windows_sys::Win32::Foundation::{GlobalFree, HWND};
use windows_sys::Win32::System::DataExchange::{
    CloseClipboard, EmptyClipboard, OpenClipboard, SetClipboardData,
};
use windows_sys::Win32::System::Memory::{GlobalAlloc, GlobalLock, GlobalUnlock, GMEM_MOVEABLE};

const CF_UNICODETEXT: u32 = 13;

/// UTF-16 terminado em zero, com as quebras de linha do Windows.
fn encode(text: &str) -> Vec<u16> {
    text.replace("\r\n", "\n")
        .replace('\n', "\r\n")
        .encode_utf16()
        .filter(|&c| c != 0)
        .chain([0])
        .collect()
}

pub unsafe fn copy(owner: HWND, text: &str) -> Result<(), String> {
    let failed = || "Não foi possível copiar as anotações. Tente de novo.".to_string();
    let data = encode(text);
    let memory = GlobalAlloc(GMEM_MOVEABLE, std::mem::size_of_val(data.as_slice()));
    if memory.is_null() {
        return Err(failed());
    }
    let target = GlobalLock(memory).cast::<u16>();
    if target.is_null() {
        GlobalFree(memory);
        return Err(failed());
    }
    std::ptr::copy_nonoverlapping(data.as_ptr(), target, data.len());
    GlobalUnlock(memory);

    // Outro programa pode estar com ela aberta por um instante.
    let opened = (0..5).any(|attempt| {
        if attempt > 0 {
            std::thread::sleep(Duration::from_millis(10));
        }
        OpenClipboard(owner) != 0
    });
    if !opened {
        GlobalFree(memory);
        return Err(failed());
    }
    let copied = EmptyClipboard() != 0 && !SetClipboardData(CF_UNICODETEXT, memory).is_null();
    CloseClipboard();
    if !copied {
        // Só é nossa se o Windows não ficou com ela.
        GlobalFree(memory);
        return Err(failed());
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Numa estação de janelas própria, com outra área de transferência: a de
    /// quem está testando não é tocada. Troca a estação do processo inteiro,
    /// então roda sozinho: `cargo test isolated_clipboard -- --ignored`.
    #[test]
    #[ignore = "troca a estação de janelas do processo; rode sozinho"]
    fn isolated_clipboard_receives_the_text() {
        use std::ptr::{null, null_mut};
        use windows_sys::Win32::System::DataExchange::GetClipboardData;
        use windows_sys::Win32::System::StationsAndDesktops::{
            CreateDesktopW, CreateWindowStationW, SetProcessWindowStation, SetThreadDesktop,
        };
        use windows_sys::Win32::UI::WindowsAndMessaging::{CreateWindowExW, DestroyWindow};
        const ALL: u32 = 0x1000_0000;
        std::thread::spawn(|| unsafe {
            let station = CreateWindowStationW(null(), 0, ALL, null());
            assert!(!station.is_null() && SetProcessWindowStation(station) != 0);
            let name = crate::win::w("jorge-teste");
            let desktop = CreateDesktopW(name.as_ptr(), null(), null(), 0, ALL, null());
            assert!(!desktop.is_null() && SetThreadDesktop(desktop) != 0);
            let class = crate::win::w("STATIC");
            let owner = CreateWindowExW(
                0,
                class.as_ptr(),
                null(),
                0,
                0,
                0,
                1,
                1,
                null_mut(),
                null_mut(),
                null_mut(),
                null(),
            );
            assert!(!owner.is_null());
            copy(owner, "ação\nlinha 2").unwrap();
            assert!(OpenClipboard(owner) != 0);
            let data = GlobalLock(GetClipboardData(CF_UNICODETEXT)).cast::<u16>();
            assert!(!data.is_null());
            let len = (0..).take_while(|&i| *data.add(i) != 0).count();
            let text = String::from_utf16(std::slice::from_raw_parts(data, len)).unwrap();
            CloseClipboard();
            DestroyWindow(owner);
            assert_eq!(text, "ação\r\nlinha 2");
        })
        .join()
        .unwrap();
    }

    #[test]
    fn text_is_encoded_with_windows_line_breaks_and_one_terminator() {
        let text = String::from_utf16(&encode("ação\nb\r\nc\0d")).unwrap();
        assert_eq!(text, "ação\r\nb\r\ncd\0");
    }
}
