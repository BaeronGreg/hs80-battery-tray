//! Corsair HS80 RGB Wireless - battery level in the Windows tray (no iCUE).
//! Talks to the USB dongle (1B1C:0A6B) over HID using Corsair's "Bragi" protocol.
#![windows_subsystem = "windows"]

use std::sync::atomic::{AtomicU32, Ordering};
use std::{mem::zeroed, ptr::null, ptr::null_mut};

use windows_sys::core::GUID;
use windows_sys::Win32::Devices::DeviceAndDriverInstallation::*;
use windows_sys::Win32::Devices::HumanInterfaceDevice::HidD_GetHidGuid;
use windows_sys::Win32::Foundation::*;
use windows_sys::Win32::Graphics::Gdi::*;
use windows_sys::Win32::Storage::FileSystem::*;
use windows_sys::Win32::System::IO::*;
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::System::Threading::*;
use windows_sys::Win32::UI::Shell::*;
use windows_sys::Win32::UI::WindowsAndMessaging::*;

const FULL_TENTHS: u32 = 990; // raw value shown as 100 %
const LOW_PERCENT: i32 = 20; // warning balloon at or below this level
const INTERVAL_MS: u32 = 60_000; // polling interval

const WM_TRAY: u32 = WM_APP + 1;
const ID_REFRESH: usize = 1;
const ID_EXIT: usize = 2;

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

fn copy_wide(dst: &mut [u16], s: &str) {
    let w: Vec<u16> = s.encode_utf16().take(dst.len() - 1).collect();
    dst[..w.len()].copy_from_slice(&w);
    dst[w.len()] = 0;
}

// ---------------------------------------------------------------------------
// HID / Bragi
// ---------------------------------------------------------------------------

/// Device path of the vendor collection: usage page 0xFF42 / usage 0x01 (MI_03, COL04), 64-byte reports.
fn find_path() -> Option<Vec<u16>> {
    unsafe {
        let mut guid: GUID = zeroed();
        HidD_GetHidGuid(&mut guid);
        let set = SetupDiGetClassDevsW(&guid, null(), null_mut(), DIGCF_PRESENT | DIGCF_DEVICEINTERFACE);
        if set as isize == -1 {
            return None;
        }
        let mut found = None;
        let mut idata: SP_DEVICE_INTERFACE_DATA = zeroed();
        idata.cbSize = std::mem::size_of::<SP_DEVICE_INTERFACE_DATA>() as u32;
        let mut i = 0;
        while found.is_none() && SetupDiEnumDeviceInterfaces(set, null(), &guid, i, &mut idata) != 0 {
            i += 1;
            let mut req = 0u32;
            SetupDiGetDeviceInterfaceDetailW(set, &idata, null_mut(), 0, &mut req, null_mut());
            if req == 0 {
                continue;
            }
            let mut buf = vec![0u64; (req as usize + 7) / 8]; // 8-byte aligned
            let detail = buf.as_mut_ptr() as *mut SP_DEVICE_INTERFACE_DETAIL_DATA_W;
            (*detail).cbSize = std::mem::size_of::<SP_DEVICE_INTERFACE_DETAIL_DATA_W>() as u32;
            if SetupDiGetDeviceInterfaceDetailW(set, &idata, detail, req, null_mut(), null_mut()) != 0 {
                let p = (*detail).DevicePath.as_ptr();
                let mut len = 0;
                while *p.add(len) != 0 {
                    len += 1;
                }
                let path = std::slice::from_raw_parts(p, len);
                if String::from_utf16_lossy(path).to_lowercase().contains("vid_1b1c&pid_0a6b&mi_03&col04") {
                    let mut v = path.to_vec();
                    v.push(0);
                    found = Some(v);
                }
            }
        }
        SetupDiDestroyDeviceInfoList(set);
        found
    }
}

/// Overlapped write+read with a timeout; returns the 64-byte reply.
unsafe fn transact(h: HANDLE, req: &[u8; 64]) -> Option<[u8; 64]> {
    let ev = CreateEventW(null(), 1, 0, null());
    if ev.is_null() {
        return None;
    }
    let mut ov: OVERLAPPED = zeroed();
    ov.hEvent = ev;
    let mut n = 0u32;
    let mut ok = WriteFile(h, req.as_ptr(), 64, null_mut(), &mut ov) != 0
        || (GetLastError() == ERROR_IO_PENDING && GetOverlappedResult(h, &ov, &mut n, 1) != 0);
    let mut resp = [0u8; 64];
    if ok {
        let mut ov2: OVERLAPPED = zeroed();
        ResetEvent(ev);
        ov2.hEvent = ev;
        let started = ReadFile(h, resp.as_mut_ptr(), 64, null_mut(), &mut ov2) != 0 || GetLastError() == ERROR_IO_PENDING;
        ok = started && WaitForSingleObject(ev, 1500) == WAIT_OBJECT_0 && GetOverlappedResult(h, &ov2, &mut n, 0) != 0;
        if !ok {
            CancelIo(h);
            GetOverlappedResult(h, &ov2, &mut n, 1); // wait for the cancel before ov2 goes out of scope
        }
    }
    CloseHandle(ev);
    if ok { Some(resp) } else { None }
}

/// Bragi GET: OUT [02 09 02 prop], IN [01 src cmd status lo hi ...]. Returns the 16-bit value.
unsafe fn get_prop(h: HANDLE, prop: u8) -> Option<u32> {
    let mut req = [0u8; 64];
    req[..4].copy_from_slice(&[0x02, 0x09, 0x02, prop]);
    let r = transact(h, &req)?;
    if r[0] != 0x01 || r[3] != 0 {
        return None;
    }
    Some(r[4] as u32 | (r[5] as u32) << 8)
}

enum Reading {
    NoDongle,
    HeadsetOff,
    Level { tenths: u32, state: Option<u32> }, // state: 1 charging, 2 discharging, 3 full
}

fn read_battery() -> Reading {
    let Some(path) = find_path() else { return Reading::NoDongle };
    unsafe {
        let h = CreateFileW(
            path.as_ptr(),
            GENERIC_READ | GENERIC_WRITE,
            FILE_SHARE_READ | FILE_SHARE_WRITE,
            null(),
            OPEN_EXISTING,
            FILE_FLAG_OVERLAPPED,
            null_mut(),
        );
        if h == INVALID_HANDLE_VALUE {
            return Reading::NoDongle;
        }
        let mut lvl = None;
        for _ in 0..3 {
            lvl = get_prop(h, 0x0F).filter(|v| (1..=1000).contains(v));
            if lvl.is_some() {
                break;
            }
        }
        let result = match lvl {
            None => Reading::HeadsetOff,
            // replies reach every open handle, so a concurrent reader can steal one: retry
            Some(tenths) => {
                let state = (0..3).find_map(|_| get_prop(h, 0x10).filter(|v| (1..=3).contains(v)));
                Reading::Level { tenths, state }
            }
        };
        CloseHandle(h);
        result
    }
}

// ---------------------------------------------------------------------------
// Tray icon drawing: coloured number on a transparent 32x32 icon
// ---------------------------------------------------------------------------

unsafe fn make_icon(text: &str, rgb: (u8, u8, u8)) -> HICON {
    const S: i32 = 32;
    let dc = CreateCompatibleDC(null_mut());
    let mut bmi: BITMAPINFO = zeroed();
    bmi.bmiHeader.biSize = std::mem::size_of::<BITMAPINFOHEADER>() as u32;
    bmi.bmiHeader.biWidth = S;
    bmi.bmiHeader.biHeight = -S; // top-down
    bmi.bmiHeader.biPlanes = 1;
    bmi.bmiHeader.biBitCount = 32;
    bmi.bmiHeader.biCompression = BI_RGB as _;
    let mut bits: *mut core::ffi::c_void = null_mut();
    let color = CreateDIBSection(dc, &bmi, DIB_RGB_COLORS, &mut bits, null_mut(), 0);
    let old = SelectObject(dc, color);

    // draw the text white-on-black, then use its brightness as alpha
    let face = wide("Segoe UI");
    let height = if text.chars().count() >= 3 { 15 } else { 21 };
    let font = CreateFontW(-height, 0, 0, 0, FW_BOLD as _, 0, 0, 0, DEFAULT_CHARSET as _, OUT_DEFAULT_PRECIS as _,
        CLIP_DEFAULT_PRECIS as _, ANTIALIASED_QUALITY as _, DEFAULT_PITCH as _, face.as_ptr());
    let old_font = SelectObject(dc, font);
    SetTextColor(dc, 0x00FF_FFFF);
    SetBkMode(dc, TRANSPARENT as _);
    let mut rc = RECT { left: 0, top: 1, right: S, bottom: S + 1 };
    let t = wide(text);
    DrawTextW(dc, t.as_ptr(), -1, &mut rc, DT_CENTER | DT_VCENTER | DT_SINGLELINE);
    GdiFlush();

    let px = std::slice::from_raw_parts_mut(bits as *mut u8, (S * S * 4) as usize);
    for p in px.chunks_exact_mut(4) {
        let a = p[0].max(p[1]).max(p[2]);
        p[0] = rgb.2;
        p[1] = rgb.1;
        p[2] = rgb.0;
        p[3] = a;
    }

    SelectObject(dc, old_font);
    DeleteObject(font);
    SelectObject(dc, old);
    let mask = CreateBitmap(S, S, 1, 1, null());
    let ii = ICONINFO { fIcon: 1, xHotspot: 0, yHotspot: 0, hbmMask: mask, hbmColor: color };
    let icon = CreateIconIndirect(&ii);
    DeleteObject(mask);
    DeleteObject(color);
    DeleteDC(dc);
    icon
}

// ---------------------------------------------------------------------------
// Tray app
// ---------------------------------------------------------------------------

struct App {
    hwnd: HWND,
    icon: HICON,
    tip: String,
    warned: bool,
}

// Only touched from the UI thread (window procedure / main).
static mut APP: Option<App> = None;
static TASKBAR_CREATED: AtomicU32 = AtomicU32::new(0);

#[allow(static_mut_refs)]
fn app() -> &'static mut App {
    unsafe { APP.as_mut().unwrap() }
}

unsafe fn notify(msg: u32, balloon: Option<&str>) {
    let a = app();
    let mut nid: NOTIFYICONDATAW = zeroed();
    nid.cbSize = std::mem::size_of::<NOTIFYICONDATAW>() as u32;
    nid.hWnd = a.hwnd;
    nid.uID = 1;
    nid.uFlags = NIF_ICON | NIF_TIP | NIF_MESSAGE;
    nid.uCallbackMessage = WM_TRAY;
    nid.hIcon = a.icon;
    copy_wide(&mut nid.szTip, &a.tip);
    if let Some(text) = balloon {
        nid.uFlags |= NIF_INFO;
        copy_wide(&mut nid.szInfo, text);
        copy_wide(&mut nid.szInfoTitle, "HS80");
        nid.dwInfoFlags = NIIF_WARNING;
    }
    if Shell_NotifyIconW(msg, &nid) == 0 && msg == NIM_MODIFY {
        Shell_NotifyIconW(NIM_ADD, &nid); // icon was lost (e.g. Explorer not ready yet)
    }
}

/// Percent to display. The raw value tops out at 99 %, so 99 % counts as full,
/// and so does the "fully charged" state.
fn shown_percent(tenths: u32, state: Option<u32>) -> i32 {
    if state == Some(3) || tenths >= FULL_TENTHS { 100 } else { ((tenths + 5) / 10) as i32 }
}

unsafe fn update() {
    let (text, rgb, tip, low) = match read_battery() {
        Reading::NoDongle => ("?".to_string(), (128, 128, 128), "HS80: dongle not found".to_string(), None),
        Reading::HeadsetOff => ("--".to_string(), (128, 128, 128), "HS80: headset off".to_string(), None),
        Reading::Level { tenths, state } => {
            let pct = shown_percent(tenths, state);
            let charging = state == Some(1);
            let s = match state {
                Some(1) => "  charging",
                Some(2) => "  discharging",
                Some(3) => "  fully charged",
                _ => "",
            };
            let rgb = if charging {
                (0, 191, 255)
            } else if pct > 50 {
                (50, 205, 50)
            } else if pct > LOW_PERCENT {
                (255, 215, 0)
            } else {
                (255, 0, 0)
            };
            (pct.to_string(), rgb, format!("HS80: {pct} %{s}"), Some((pct, charging)))
        }
    };

    let a = app();
    let old = a.icon;
    a.icon = make_icon(&text, rgb);
    a.tip = tip;

    let mut balloon = None;
    if let Some((pct, charging)) = low {
        if pct <= LOW_PERCENT && !charging && !a.warned {
            balloon = Some(format!("Low battery: {pct} %"));
            a.warned = true;
        }
        if pct > LOW_PERCENT + 5 || charging {
            a.warned = false;
        }
    }
    notify(NIM_MODIFY, balloon.as_deref());
    if !old.is_null() {
        DestroyIcon(old);
    }
}

unsafe fn show_menu(hwnd: HWND) {
    let menu = CreatePopupMenu();
    let refresh = wide("Refresh");
    let exit = wide("Exit");
    AppendMenuW(menu, MF_STRING, ID_REFRESH, refresh.as_ptr());
    AppendMenuW(menu, MF_STRING, ID_EXIT, exit.as_ptr());
    let mut pt: POINT = zeroed();
    GetCursorPos(&mut pt);
    SetForegroundWindow(hwnd);
    let cmd = TrackPopupMenu(menu, TPM_RETURNCMD | TPM_RIGHTBUTTON, pt.x, pt.y, 0, hwnd, null()) as usize;
    PostMessageW(hwnd, WM_NULL, 0, 0);
    DestroyMenu(menu);
    match cmd {
        ID_REFRESH => update(),
        ID_EXIT => {
            DestroyWindow(hwnd);
        }
        _ => {}
    }
}

unsafe extern "system" fn wndproc(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    match msg {
        WM_TIMER => {
            update();
            0
        }
        WM_TRAY => {
            match lp as u32 & 0xFFFF {
                WM_LBUTTONUP => update(),
                WM_RBUTTONUP | WM_CONTEXTMENU => show_menu(hwnd),
                _ => {}
            }
            0
        }
        WM_DESTROY => {
            notify(NIM_DELETE, None);
            PostQuitMessage(0);
            0
        }
        _ if msg != 0 && msg == TASKBAR_CREATED.load(Ordering::Relaxed) => {
            notify(NIM_ADD, None); // Explorer restarted: put the icon back
            0
        }
        _ => DefWindowProcW(hwnd, msg, wp, lp),
    }
}

/// `HS80BatteryTray.exe --check` prints the reading to the calling console and exits.
fn check() {
    use windows_sys::Win32::System::Console::*;
    // output redirected (pipe/file) -> inherited stdout works; plain console -> attach to it
    let redirected = unsafe {
        let h = GetStdHandle(STD_OUTPUT_HANDLE);
        !h.is_null() && h != INVALID_HANDLE_VALUE
    };
    let line = match read_battery() {
        Reading::NoDongle => "HS80 dongle (1B1C:0A6B) not found".to_string(),
        Reading::HeadsetOff => "Headset off or not connected to the dongle".to_string(),
        Reading::Level { tenths, state } => {
            let s = match state {
                Some(1) => "charging",
                Some(2) => "discharging",
                Some(3) => "fully charged",
                _ => "unknown",
            };
            format!("HS80 battery: {}.{} %  ({s}, raw {tenths}, state {})", tenths / 10, tenths % 10,
                state.map_or("-".to_string(), |v| v.to_string()))
        }
    };
    use std::io::Write;
    if redirected {
        let _ = writeln!(std::io::stdout(), "{line}");
    } else if unsafe { AttachConsole(ATTACH_PARENT_PROCESS) } != 0 {
        if let Ok(mut f) = std::fs::OpenOptions::new().write(true).open("CONOUT$") {
            let _ = writeln!(f, "\n{line}");
        }
    }
}

fn main() {
    if std::env::args().any(|a| a == "--check") {
        return check();
    }
    unsafe {
        // single instance
        let mutex_name = wide("Local\\HS80BatteryTray");
        let _mutex = CreateMutexW(null(), 1, mutex_name.as_ptr());
        if GetLastError() == ERROR_ALREADY_EXISTS {
            return;
        }

        let hinst = GetModuleHandleW(null());
        let class = wide("HS80BatteryTrayWnd");
        let mut wc: WNDCLASSW = zeroed();
        wc.lpfnWndProc = Some(wndproc);
        wc.hInstance = hinst;
        wc.lpszClassName = class.as_ptr();
        RegisterClassW(&wc);

        let title = wide("HS80 Battery Tray");
        // a hidden top-level window (not message-only) so it receives the TaskbarCreated broadcast
        let hwnd = CreateWindowExW(0, class.as_ptr(), title.as_ptr(), 0, 0, 0, 0, 0, null_mut(), null_mut(), hinst, null());
        let tc = wide("TaskbarCreated");
        TASKBAR_CREATED.store(RegisterWindowMessageW(tc.as_ptr()), Ordering::Relaxed);
        APP = Some(App { hwnd, icon: null_mut(), tip: "HS80".into(), warned: false });

        update();
        SetTimer(hwnd, 1, INTERVAL_MS, None);

        let mut msg: MSG = zeroed();
        while GetMessageW(&mut msg, null_mut(), 0, 0) > 0 {
            TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::shown_percent;

    #[test]
    fn percent() {
        assert_eq!(shown_percent(1000, Some(2)), 100);
        assert_eq!(shown_percent(990, Some(2)), 100);
        assert_eq!(shown_percent(990, None), 100);
        assert_eq!(shown_percent(980, Some(2)), 98);
        assert_eq!(shown_percent(200, Some(2)), 20);
        assert_eq!(shown_percent(950, Some(3)), 100);
    }
}
