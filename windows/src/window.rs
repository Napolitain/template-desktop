//! The main window: the status line and one button.
#![allow(unsafe_code)]

use crate::tray::create_icon;
use crate::win::WindowId;
use windows::Win32::Foundation::{HINSTANCE, HWND, LPARAM, LRESULT, RECT, WPARAM};
use windows::Win32::Graphics::Gdi::{
    CLEARTYPE_QUALITY, CLIP_DEFAULT_PRECIS, COLOR_3DFACE, CreateFontW, DEFAULT_CHARSET, HBRUSH,
    HFONT, OUT_DEFAULT_PRECIS,
};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::HiDpi::{AdjustWindowRectExForDpi, GetDpiForSystem, GetDpiForWindow};
use windows::Win32::UI::WindowsAndMessaging::{
    BS_DEFPUSHBUTTON, CW_USEDEFAULT, CreateWindowExW, DefWindowProcW, DestroyWindow, GWLP_USERDATA,
    GetClientRect, GetWindowLongPtrW, HICON, HMENU, ICON_BIG, ICON_SMALL, IDC_ARROW, LoadCursorW,
    RegisterClassW, SW_HIDE, SW_SHOWNORMAL, SWP_NOACTIVATE, SWP_NOZORDER, SendMessageW,
    SetForegroundWindow, SetWindowLongPtrW, SetWindowPos, SetWindowTextW, ShowWindow,
    WINDOW_EX_STYLE, WINDOW_STYLE, WM_CLOSE, WM_COMMAND, WM_DPICHANGED, WM_SETFONT, WM_SETICON,
    WNDCLASSW, WS_CAPTION, WS_CHILD, WS_SYSMENU, WS_TABSTOP, WS_VISIBLE,
};
use windows::core::{HSTRING, Owned, PCWSTR, Result, w};

const CLASS: PCWSTR = w!("io.github.napolitain.template.window");
const STYLE: WINDOW_STYLE = WINDOW_STYLE(WS_CAPTION.0 | WS_SYSMENU.0);
const WIDTH: i32 = 360;
const HEIGHT: i32 = 180;
/// Centres static text horizontally.
const SS_CENTER: u32 = 1;
/// `IDOK`, which Enter chooses in [`IsDialogMessageW`] windows.
///
/// [`IsDialogMessageW`]: windows::Win32::UI::WindowsAndMessaging::IsDialogMessageW
const BUTTON: usize = 1;
/// `IDCANCEL`, which Escape chooses.
const CANCEL: usize = 2;

/// Messages the window posts to the app.
#[derive(Debug, Clone, Copy)]
pub struct Messages {
    /// The button was chosen.
    pub toggle: u32,
    /// The window moved to a display with another scale.
    pub rescale: u32,
}

/// The window. Closing it only hides it.
pub struct MainWindow {
    hwnd: HWND,
    label: HWND,
    button: HWND,
    fonts: Option<(Owned<HFONT>, Owned<HFONT>)>,
    icon: Option<Owned<HICON>>,
    // The window procedure reads these through the window's user data.
    link: Box<Link>,
}

struct Link {
    app: WindowId,
    messages: Messages,
}

impl MainWindow {
    /// Create the hidden window. It posts `messages` to `app`.
    pub fn new(app: WindowId, name: &str, messages: Messages) -> Result<Self> {
        // SAFETY: the class procedure is static, the children belong to the
        // new window, and `link` lives until the window is destroyed.
        unsafe {
            let instance: HINSTANCE = GetModuleHandleW(None)?.into();
            let class = WNDCLASSW {
                lpfnWndProc: Some(procedure),
                hInstance: instance,
                hCursor: LoadCursorW(None, IDC_ARROW)?,
                hbrBackground: HBRUSH((COLOR_3DFACE.0 + 1) as usize as *mut _),
                lpszClassName: CLASS,
                ..Default::default()
            };
            // Registering the class again fails harmlessly.
            RegisterClassW(&raw const class);
            let size = outer_size(GetDpiForSystem())?;
            let hwnd = CreateWindowExW(
                WINDOW_EX_STYLE::default(),
                CLASS,
                &HSTRING::from(name),
                STYLE,
                CW_USEDEFAULT,
                CW_USEDEFAULT,
                size.0,
                size.1,
                None,
                None,
                Some(instance),
                None,
            )?;
            let mut window = Self {
                hwnd,
                label: HWND::default(),
                button: HWND::default(),
                fonts: None,
                icon: create_icon(32, true),
                link: Box::new(Link { app, messages }),
            };
            window.label = window.child(w!("STATIC"), WINDOW_STYLE(SS_CENTER), 0)?;
            let button = WINDOW_STYLE(BS_DEFPUSHBUTTON.cast_unsigned()) | WS_TABSTOP;
            window.button = window.child(w!("BUTTON"), button, BUTTON)?;
            SetWindowLongPtrW(hwnd, GWLP_USERDATA, (&raw const *window.link) as isize);
            if let Some(icon) = &window.icon {
                for kind in [ICON_SMALL, ICON_BIG] {
                    let icon = LPARAM(icon.0 as isize);
                    SendMessageW(hwnd, WM_SETICON, Some(WPARAM(kind as usize)), Some(icon));
                }
            }
            window.layout();
            Ok(window)
        }
    }

    /// # Safety
    ///
    /// `self.hwnd` must be live.
    unsafe fn child(&self, class: PCWSTR, style: WINDOW_STYLE, id: usize) -> Result<HWND> {
        // SAFETY: the parent is live; both system classes copy their text.
        unsafe {
            CreateWindowExW(
                WINDOW_EX_STYLE::default(),
                class,
                PCWSTR::null(),
                WS_CHILD | WS_VISIBLE | style,
                0,
                0,
                0,
                0,
                Some(self.hwnd),
                Some(HMENU(id as *mut _)),
                None,
                None,
            )
        }
    }

    /// The window handle.
    #[must_use]
    pub const fn hwnd(&self) -> HWND {
        self.hwnd
    }

    /// Show the status line and the button's text.
    pub fn set_text(&self, status: &str, action: &str) {
        // SAFETY: live child windows, which copy the text.
        unsafe {
            let _ = SetWindowTextW(self.label, &HSTRING::from(status));
            let _ = SetWindowTextW(self.button, &HSTRING::from(action));
        }
    }

    /// Bring the window to the front.
    pub fn open(&self) {
        // SAFETY: a live window. Windows may refuse the foreground, which
        // leaves the window visible.
        unsafe {
            let _ = ShowWindow(self.hwnd, SW_SHOWNORMAL);
            let _ = SetForegroundWindow(self.hwnd);
        }
    }

    /// Place the controls for the window's current scale.
    pub fn layout(&mut self) {
        let mut area = RECT::default();
        // SAFETY: live windows owned by this thread. The old fonts are freed
        // only after both controls have switched to the new ones.
        unsafe {
            let dpi = i32::try_from(GetDpiForWindow(self.hwnd)).unwrap_or(96);
            let scale = |length: i32| length * dpi / 96;
            let _ = GetClientRect(self.hwnd, &raw mut area);
            let fonts = (
                font(scale(28), w!("Segoe UI Variable Display")),
                font(scale(14), w!("Segoe UI Variable Text")),
            );
            let button_width = scale(120);
            for (control, font, x, y, width, height) in [
                (self.label, fonts.0.0, 0, scale(44), area.right, scale(40)),
                (
                    self.button,
                    fonts.1.0,
                    (area.right - button_width) / 2,
                    scale(104),
                    button_width,
                    scale(32),
                ),
            ] {
                SendMessageW(
                    control,
                    WM_SETFONT,
                    Some(WPARAM(font as usize)),
                    Some(LPARAM(1)),
                );
                let flags = SWP_NOZORDER | SWP_NOACTIVATE;
                let _ = SetWindowPos(control, None, x, y, width, height, flags);
            }
            self.fonts = Some(fonts);
        }
    }
}

impl Drop for MainWindow {
    fn drop(&mut self) {
        // SAFETY: destroys the window created by this thread, before `link`.
        unsafe {
            SetWindowLongPtrW(self.hwnd, GWLP_USERDATA, 0);
            let _ = DestroyWindow(self.hwnd);
        }
    }
}

fn outer_size(dpi: u32) -> Result<(i32, i32)> {
    let scale = |length: i32| length * i32::try_from(dpi).unwrap_or(96) / 96;
    let mut frame = RECT {
        right: scale(WIDTH),
        bottom: scale(HEIGHT),
        ..Default::default()
    };
    // SAFETY: writes the outer frame into a local.
    unsafe {
        AdjustWindowRectExForDpi(
            &raw mut frame,
            STYLE,
            false,
            WINDOW_EX_STYLE::default(),
            dpi,
        )?;
    };
    Ok((frame.right - frame.left, frame.bottom - frame.top))
}

fn font(height: i32, face: PCWSTR) -> Owned<HFONT> {
    // SAFETY: creates a font object owned by the returned value.
    unsafe {
        Owned::new(CreateFontW(
            -height,
            0,
            0,
            0,
            400,
            0,
            0,
            0,
            DEFAULT_CHARSET,
            OUT_DEFAULT_PRECIS,
            CLIP_DEFAULT_PRECIS,
            CLEARTYPE_QUALITY,
            0,
            face,
        ))
    }
}

unsafe extern "system" fn procedure(
    hwnd: HWND,
    message: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    // SAFETY: Windows calls this on the window's thread. The user data is null
    // or the `Link` that outlives the window.
    unsafe {
        let link = (GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *const Link).as_ref();
        match (message, link) {
            (WM_COMMAND, Some(link)) if wparam.0 == BUTTON => {
                link.app.post(link.messages.toggle, 0);
            }
            (WM_COMMAND, _) if wparam.0 == CANCEL => {
                let _ = ShowWindow(hwnd, SW_HIDE);
            }
            (WM_CLOSE, _) => {
                let _ = ShowWindow(hwnd, SW_HIDE);
            }
            (WM_DPICHANGED, Some(link)) => {
                // Windows suggests a rectangle that keeps the apparent size.
                let area = *(lparam.0 as *const RECT);
                let _ = SetWindowPos(
                    hwnd,
                    None,
                    area.left,
                    area.top,
                    area.right - area.left,
                    area.bottom - area.top,
                    SWP_NOZORDER | SWP_NOACTIVATE,
                );
                link.app.post(link.messages.rescale, 0);
            }
            _ => return DefWindowProcW(hwnd, message, wparam, lparam),
        }
    }
    LRESULT(0)
}
