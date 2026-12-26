#![no_std]
#![no_main]

use core::ffi::c_char;

type Hwnd = isize;

unsafe extern "win64" {
    fn FindWindowExA(parent: Hwnd, after: Hwnd, class: *const c_char, title: *const c_char)
    -> Hwnd;
    fn GetWindow(window: Hwnd, command: u32) -> Hwnd;
    fn GetWindowThreadProcessId(window: Hwnd, pid: *mut u32) -> u32;
    fn OpenProcess(access: u32, inherit: i32, pid: u32) -> isize;
    fn QueryFullProcessImageNameA(handle: isize, flags: u32, path: *mut u8, size: *mut u32) -> i32;
    fn CloseHandle(handle: isize) -> i32;
    fn GetLastActivePopup(window: Hwnd) -> Hwnd;
    fn IsWindowVisible(window: Hwnd) -> i32;
    fn IsIconic(window: Hwnd) -> i32;
    fn ShowWindowAsync(window: Hwnd, command: i32) -> i32;
    fn PostMessageA(window: Hwnd, message: u32, wparam: usize, lparam: isize) -> i32;
    fn SetForegroundWindow(window: Hwnd) -> i32;
    fn Sleep(ms: u32);
    fn ExitProcess(code: u32) -> !;
}

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    unsafe { ExitProcess(2) }
}

fn is_client(window: Hwnd) -> bool {
    const PROCESS_QUERY_LIMITED_INFORMATION: u32 = 0x1000;
    let mut pid = 0;
    let mut path = [0u8; 1024];
    let mut size = path.len() as u32;
    unsafe {
        GetWindowThreadProcessId(window, &mut pid);
        let process = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
        if process == 0 {
            return false;
        }
        let ok = QueryFullProcessImageNameA(process, 0, path.as_mut_ptr(), &mut size);
        CloseHandle(process);
        ok != 0
            && path
                .get(..size as usize)
                .is_some_and(|p| p.ends_with(b"\\LINE.exe"))
    }
}

fn find(title: &core::ffi::CStr) -> Hwnd {
    const GW_OWNER: u32 = 4;
    let mut window = 0;
    unsafe {
        loop {
            window = FindWindowExA(0, window, core::ptr::null(), title.as_ptr());
            if window == 0 || (GetWindow(window, GW_OWNER) == 0 && is_client(window)) {
                return window;
            }
        }
    }
}

#[unsafe(no_mangle)]
pub extern "win64" fn WinMain(_: usize, _: usize, _: usize, _: i32) -> i32 {
    const SW_SHOW: i32 = 5;
    const SW_RESTORE: i32 = 9;
    let mut window = find(c"LINE");
    unsafe {
        if window == 0 {
            // Qt 6.6.3 qwindowssystemtrayicon.cpp: MYWM_NOTIFYICON, icon ID 0.
            const QT_NOTIFY_ICON: u32 = 0x8000 + 101;
            const WM_LBUTTONDBLCLK: isize = 0x203;
            let tray = find(c"QTrayIconMessageWindow");
            if tray == 0 || PostMessageA(tray, QT_NOTIFY_ICON, 0, WM_LBUTTONDBLCLK) == 0 {
                return 2;
            }
            for _ in 0..80 {
                Sleep(25);
                window = find(c"LINE");
                if window != 0 {
                    break;
                }
            }
            if window == 0 {
                return 3;
            }
        }
        let command = if IsIconic(window) != 0 {
            SW_RESTORE
        } else {
            SW_SHOW
        };
        ShowWindowAsync(window, command);
        for _ in 0..50 {
            if IsWindowVisible(window) != 0 && IsIconic(window) == 0 {
                let popup = GetLastActivePopup(window);
                let target = if IsWindowVisible(popup) != 0 {
                    popup
                } else {
                    window
                };
                SetForegroundWindow(target);
                return 0;
            }
            Sleep(25);
        }
    }
    1
}
