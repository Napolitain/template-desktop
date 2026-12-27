//! The notification-area app. One hidden window owns the wake timer, the icon
//! and session registrations, and every event is handled on its thread.
#![allow(unsafe_code)]

use crate::flavor::Flavor;
use crate::menu::{self, Command, Entry, Outcome, Request, Updates};
use crate::presence::{Absence, Change};
use crate::session::{self, Registration};
use crate::settings;
use crate::tray::{self, Tray};
use crate::update;
use crate::win::{WindowId, clock_ms};
use crate::window::{MainWindow, Messages};
use app_core::Timer;
use std::cell::RefCell;
use std::marker::PhantomData;
use std::sync::PoisonError;
use std::sync::atomic::{AtomicU32, Ordering};
use std::time::{Duration, Instant};
use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, WPARAM};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::HiDpi::{
    DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2, SetProcessDpiAwarenessContext,
};
use windows::Win32::UI::Shell::NIN_SELECT;
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DestroyWindow, DispatchMessageW, GetMessageW,
    IsDialogMessageW, KillTimer, MSG, MsgWaitForMultipleObjects, PM_REMOVE, PeekMessageW,
    PostQuitMessage, QS_ALLINPUT, RegisterClassW, RegisterWindowMessageW, SetCoalescableTimer,
    SetTimer, TranslateMessage, USER_TIMER_MAXIMUM, WM_APP, WM_CLOSE, WM_CONTEXTMENU, WM_DESTROY,
    WM_DPICHANGED, WM_POWERBROADCAST, WM_QUIT, WM_SETTINGCHANGE, WM_TIMER, WM_WTSSESSION_CHANGE,
    WNDCLASSW, WS_EX_TOOLWINDOW, WS_POPUP,
};
use windows::core::{HSTRING, PCWSTR, w};

/// Posted by a second launch to show the window of the first.
pub const WM_SHOW: u32 = WM_APP + 1;
const WM_TRAY: u32 = WM_APP + 2;
const WM_TOGGLE: u32 = WM_APP + 3;
const WM_RESCALE: u32 = WM_APP + 4;
const WM_UPDATED: u32 = WM_APP + 5;
const WM_EVENT: u32 = WM_APP + 6;
/// `NIN_SELECT | NINF_KEY`: the icon was chosen with the keyboard.
const NIN_KEYSELECT: u32 = NIN_SELECT | 1;

const TIMER_WAKE: usize = 1;
const TIMER_DAILY: usize = 2;
const DAY_MS: u32 = 86_400_000;
const DAY_TOLERANCE_MS: u32 = 300_000;
static TASKBAR_CREATED: AtomicU32 = AtomicU32::new(0);

thread_local! {
    static APP: RefCell<Option<App>> = const { RefCell::new(None) };
}

/// Something the app window was told, decoded from its Win32 message.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Event {
    Wake,
    Daily,
    Change(Change),
    Theme,
    Rescale,
    TaskbarCreated,
    Show,
    Toggle,
    Menu { x: i16, y: i16 },
    Updated(Outcome),
    Command(Command),
    Quit,
}

impl Event {
    /// Encode as `WM_EVENT` parameters, to handle later.
    fn pack(self) -> (usize, isize) {
        match self {
            Self::Wake => (0, 0),
            Self::Daily => (1, 0),
            Self::Change(change) => (
                2,
                Change::ALL
                    .iter()
                    .position(|c| *c == change)
                    .map_or(0, usize::cast_signed),
            ),
            Self::Theme => (3, 0),
            Self::Rescale => (4, 0),
            Self::TaskbarCreated => (5, 0),
            Self::Show => (6, 0),
            Self::Toggle => (7, 0),
            Self::Menu { x, y } => {
                let anchor =
                    (usize::from(x.cast_unsigned()) << 16) | usize::from(y.cast_unsigned());
                (8, anchor.cast_signed())
            }
            Self::Updated(outcome) => (9, (outcome as usize).cast_signed()),
            Self::Command(command) => (10, command as isize),
            Self::Quit => (11, 0),
        }
    }

    fn unpack(tag: usize, data: isize) -> Option<Self> {
        let low = |shift: u32| {
            u16::try_from((data >> shift) & 0xFFFF)
                .unwrap_or(0)
                .cast_signed()
        };
        Some(match tag {
            0 => Self::Wake,
            1 => Self::Daily,
            2 => Self::Change(*Change::ALL.get(usize::try_from(data).ok()?)?),
            3 => Self::Theme,
            4 => Self::Rescale,
            5 => Self::TaskbarCreated,
            6 => Self::Show,
            7 => Self::Toggle,
            8 => Self::Menu {
                x: low(16),
                y: low(0),
            },
            9 => Self::Updated(Outcome::from_code(usize::try_from(data).ok()?)),
            10 => Self::Command(Command::from_id(u32::try_from(data).ok()?)?),
            11 => Self::Quit,
            _ => return None,
        })
    }
}

/// Decode a message sent to the app window.
///
/// # Safety
///
/// `lparam` must be the parameter Windows sent with `message`.
unsafe fn decode(message: u32, wparam: WPARAM, lparam: LPARAM) -> Option<Event> {
    let word = |value: usize, shift: u32| u16::try_from((value >> shift) & 0xFFFF).unwrap_or(0);
    Some(match message {
        WM_TIMER if wparam.0 == TIMER_WAKE => Event::Wake,
        WM_TIMER if wparam.0 == TIMER_DAILY => Event::Daily,
        WM_WTSSESSION_CHANGE => {
            Event::Change(session::session_change(u32::try_from(wparam.0).ok()?)?)
        }
        WM_POWERBROADCAST => {
            let event = u32::try_from(wparam.0).ok()?;
            // SAFETY: forwarded from the caller.
            Event::Change(unsafe { session::power_change(event, lparam) }?)
        }
        WM_SETTINGCHANGE | WM_DPICHANGED => Event::Theme,
        WM_SHOW => Event::Show,
        WM_TOGGLE => Event::Toggle,
        WM_RESCALE => Event::Rescale,
        WM_TRAY => match u32::from(word(lparam.0.cast_unsigned(), 0)) {
            WM_CONTEXTMENU | NIN_SELECT | NIN_KEYSELECT => Event::Menu {
                x: word(wparam.0, 0).cast_signed(),
                y: word(wparam.0, 16).cast_signed(),
            },
            _ => return None,
        },
        WM_UPDATED => Event::Updated(Outcome::from_code(wparam.0)),
        WM_EVENT => Event::unpack(wparam.0, lparam.0)?,
        WM_CLOSE => Event::Quit,
        _ if message != 0 && message == TASKBAR_CREATED.load(Ordering::Relaxed) => {
            Event::TaskbarCreated
        }
        _ => return None,
    })
}

/// Work that must run after the app is no longer borrowed.
enum After {
    Nothing,
    Menu { x: i16, y: i16, entries: Vec<Entry> },
    Quit,
}

/// How the app presents itself.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Options {
    /// Add the notification-area icon.
    pub tray: bool,
    /// Show the window. Without it, the window stays hidden, so tests never
    /// disturb the desktop.
    pub present: bool,
}

impl Options {
    /// The real app.
    pub const INTERACTIVE: Self = Self {
        tray: true,
        present: true,
    };
    /// No icon and a hidden window.
    pub const HIDDEN: Self = Self {
        tray: false,
        present: false,
    };
}

/// The running app, owned by the thread that called [`start`].
pub struct App {
    flavor: Flavor,
    window: WindowId,
    main: MainWindow,
    present: bool,
    timer: Timer,
    absence: Absence,
    updates: Option<Updates>,
    restarting: bool,
    clock_offset: u64,
    tray: Option<Tray>,
    _session: Registration,
}

impl App {
    /// Milliseconds on the timer's clock.
    #[must_use]
    pub fn now(&self) -> u64 {
        clock_ms().saturating_add(self.clock_offset)
    }

    /// The menu as it would open now.
    #[must_use]
    pub fn menu(&self) -> Vec<Entry> {
        menu::entries(
            self.flavor.name,
            &self.timer.status(self.now()),
            self.timer.action(),
            self.updates,
        )
    }

    /// Tell the core what is happening now, show the result, then wake again
    /// when the text changes.
    fn update(&mut self) {
        let now = self.now();
        self.timer.set_present(now, self.absence.is_empty());
        self.main
            .set_text(&self.timer.status(now), self.timer.action());
        self.schedule(self.timer.next_change(now));
    }

    fn toggle(&mut self) {
        self.timer.toggle(self.now());
        self.update();
    }

    fn open(&self) {
        if self.present {
            self.main.open();
        }
    }

    fn schedule(&self, wake: Option<u64>) {
        let hwnd = Some(self.window.hwnd());
        // SAFETY: the timer belongs to the app window on this thread.
        unsafe {
            let _ = KillTimer(hwnd, TIMER_WAKE);
            if let Some(ms) = wake {
                let ms = u32::try_from(ms)
                    .unwrap_or(USER_TIMER_MAXIMUM)
                    .clamp(1, USER_TIMER_MAXIMUM);
                SetTimer(hwnd, TIMER_WAKE, ms, None);
            }
        }
    }

    fn refresh_icon(&mut self) {
        if let Some(tray) = &mut self.tray {
            tray.refresh();
        }
    }

    fn schedule_updates(&mut self) {
        let Some(updates) = self.updates else {
            return;
        };
        let hwnd = Some(self.window.hwnd());
        // SAFETY: this thread owns both the live app window and its daily timer.
        unsafe {
            if !updates.settings.automatic_updates() || updates.installed() {
                let _ = KillTimer(hwnd, TIMER_DAILY);
                return;
            }
            SetCoalescableTimer(hwnd, TIMER_DAILY, DAY_MS, None, DAY_TOLERANCE_MS);
        }
        self.request_updates(false);
    }

    fn toggle_automatic(&mut self) {
        let Some(updates) = &mut self.updates else {
            return;
        };
        let enabled = !updates.settings.automatic_updates();
        updates.save_failed = !settings::save_automatic_updates(self.flavor, enabled);
        if !updates.save_failed {
            updates.settings.set_automatic_updates(enabled);
            self.schedule_updates();
        }
    }

    fn request_updates(&mut self, manual: bool) {
        let Some(updates) = &mut self.updates else {
            return;
        };
        match updates.request(manual) {
            Request::Check => self.check_for_updates(),
            Request::Restart => self.restart_into_update(),
            Request::Ignore => {}
        }
    }

    fn check_for_updates(&self) {
        let window = self.window;
        let version = self.flavor.release.unwrap_or_default();
        std::thread::spawn(move || {
            let outcome = std::env::current_exe().map_or(Outcome::Failed, |exe| {
                update::install_latest(&update::Install::running(&exe, version), &update::Curl)
            });
            window.post(WM_UPDATED, outcome as usize);
        });
    }

    fn restart_into_update(&mut self) {
        if self.restarting {
            return;
        }
        match std::env::current_exe().and_then(|exe| update::relaunch(&exe)) {
            Ok(()) => {
                self.restarting = true;
                self.window.post(WM_CLOSE, 0);
            }
            Err(error) => eprintln!("Template restart: {error}"),
        }
    }

    fn handle(&mut self, event: Event) -> After {
        match event {
            Event::Wake => self.update(),
            Event::Daily => self.request_updates(false),
            Event::Change(change) => {
                self.absence.apply(change);
                self.update();
            }
            Event::Theme => self.refresh_icon(),
            Event::Rescale => self.main.layout(),
            Event::TaskbarCreated => {
                if let Some(tray) = &self.tray {
                    tray.readd();
                }
            }
            Event::Show | Event::Command(Command::Open) => self.open(),
            Event::Toggle | Event::Command(Command::Toggle) => self.toggle(),
            Event::Command(Command::Reset) => {
                self.timer.reset();
                self.update();
            }
            Event::Updated(outcome) => {
                if let Some(updates) = &mut self.updates {
                    updates.finish(outcome);
                    if updates.installed() {
                        self.schedule_updates();
                    }
                }
            }
            Event::Menu { x, y } => {
                return After::Menu {
                    x,
                    y,
                    entries: self.menu(),
                };
            }
            Event::Command(Command::Updates) => self.request_updates(true),
            Event::Command(Command::ToggleAutomatic) => self.toggle_automatic(),
            Event::Command(Command::Quit) | Event::Quit => return After::Quit,
        }
        After::Nothing
    }
}

/// The app running on this thread. Dropping it removes the icon and closes
/// every window.
pub struct Handle {
    window: WindowId,
    main: WindowId,
    _thread: PhantomData<*const ()>,
}

impl Handle {
    /// The hidden app window.
    #[must_use]
    pub const fn window(&self) -> HWND {
        self.window.hwnd()
    }

    /// Use the app, unless it is busy handling an event.
    pub fn with<R>(&self, f: impl FnOnce(&mut App) -> R) -> Option<R> {
        APP.with(|cell| {
            let mut app = cell.try_borrow_mut().ok()?;
            app.as_mut().map(f)
        })
    }

    /// Send a menu command through the message loop.
    pub fn post_command(&self, command: Command) {
        let (tag, data) = Event::Command(command).pack();
        post_event(self.window, tag, data);
    }

    /// Dispatch one message, with Tab, Enter and Escape working as in a dialog.
    fn deliver(&self, message: &MSG) {
        // SAFETY: a message just taken from this thread's queue.
        unsafe {
            if !IsDialogMessageW(self.main.hwnd(), message).as_bool() {
                let _ = TranslateMessage(message);
                DispatchMessageW(message);
            }
        }
    }

    /// Handle messages for `duration`. Returns false once the app quits.
    #[must_use]
    pub fn pump(&self, duration: Duration) -> bool {
        let deadline = Instant::now() + duration;
        let mut message = MSG::default();
        loop {
            // SAFETY: a message loop on the thread that owns the windows.
            unsafe {
                while PeekMessageW(&raw mut message, None, 0, 0, PM_REMOVE).as_bool() {
                    if message.message == WM_QUIT {
                        return false;
                    }
                    self.deliver(&message);
                }
            }
            let left = deadline.saturating_duration_since(Instant::now());
            if left.is_zero() {
                return true;
            }
            let ms = u32::try_from(left.as_millis()).unwrap_or(u32::MAX);
            // SAFETY: waits for input to this thread or the timeout.
            unsafe { MsgWaitForMultipleObjects(None, false, ms, QS_ALLINPUT) };
        }
    }

    /// Run until the app quits.
    #[must_use]
    pub fn run(self) -> u8 {
        let mut message = MSG::default();
        // SAFETY: the standard message loop on the thread that owns the windows.
        unsafe {
            while GetMessageW(&raw mut message, None, 0, 0).as_bool() {
                self.deliver(&message);
            }
        }
        0
    }
}

impl Drop for Handle {
    fn drop(&mut self) {
        let app = APP.with(|cell| cell.borrow_mut().take());
        drop(app);
        // SAFETY: destroys the app window created by this thread, if it remains.
        let _ = unsafe { DestroyWindow(self.window.hwnd()) };
        // Never exit halfway through replacing the executable.
        drop(
            update::EXCHANGE
                .lock()
                .unwrap_or_else(PoisonError::into_inner),
        );
    }
}

/// Start the app on this thread.
///
/// # Errors
///
/// The app window could not be created.
pub fn start(flavor: Flavor, options: Options) -> windows::core::Result<Handle> {
    // SAFETY: setting the process DPI awareness more than once fails harmlessly.
    unsafe {
        let _ = SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
        TASKBAR_CREATED.store(
            RegisterWindowMessageW(w!("TaskbarCreated")),
            Ordering::Relaxed,
        );
    }
    let hwnd = create_window(flavor)?;
    let window = WindowId::of(hwnd);
    let messages = Messages {
        toggle: WM_TOGGLE,
        rescale: WM_RESCALE,
    };
    let main = MainWindow::new(window, flavor.name, messages)?;
    let handle = Handle {
        window,
        main: WindowId::of(main.hwnd()),
        _thread: PhantomData,
    };
    let app = App {
        flavor,
        window,
        main,
        present: options.present,
        timer: Timer::new(),
        absence: session::initial(),
        updates: flavor.release.map(|_| Updates::new(settings::load(flavor))),
        restarting: false,
        clock_offset: 0,
        tray: options.tray.then(|| Tray::add(hwnd, WM_TRAY, flavor.name)),
        _session: Registration::register(hwnd),
    };
    APP.with(|cell| cell.replace(Some(app)));
    handle.with(|app| {
        app.update();
        app.open();
        app.schedule_updates();
    });
    Ok(handle)
}

/// Run the app until it quits. Returns the process exit code.
#[must_use]
pub fn run(flavor: Flavor) -> u8 {
    match start(flavor, Options::INTERACTIVE) {
        Ok(handle) => handle.run(),
        Err(error) => {
            eprintln!("Template: {error}");
            1
        }
    }
}

fn create_window(flavor: Flavor) -> windows::core::Result<HWND> {
    let class = HSTRING::from(flavor.identifier);
    // SAFETY: registers a class whose name is copied, then creates a hidden
    // tool window of it. Registering an existing class fails harmlessly.
    unsafe {
        let instance = GetModuleHandleW(None)?.into();
        let class_info = WNDCLASSW {
            lpfnWndProc: Some(procedure),
            hInstance: instance,
            lpszClassName: PCWSTR(class.as_ptr()),
            ..Default::default()
        };
        RegisterClassW(&raw const class_info);
        CreateWindowExW(
            WS_EX_TOOLWINDOW,
            &class,
            &HSTRING::from(flavor.name),
            WS_POPUP,
            0,
            0,
            0,
            0,
            None,
            None,
            Some(instance),
            None,
        )
    }
}

fn post_event(window: WindowId, tag: usize, data: isize) {
    window.post_with(WM_EVENT, tag, data);
}

fn dispatch(window: WindowId, event: Event) {
    let after = APP.with(|cell| {
        cell.try_borrow_mut().map_or_else(
            |_| {
                // A Win32 call made while handling an event delivered this
                // one re-entrantly. Handle it from the queue afterwards.
                let (tag, data) = event.pack();
                post_event(window, tag, data);
                None
            },
            |mut app| app.as_mut().map(|app| app.handle(event)),
        )
    });
    match after {
        Some(After::Menu { x, y, entries }) => {
            let chosen = tray::show_menu(window.hwnd(), &entries, x.into(), y.into());
            if let Some(command) = Command::from_id(chosen) {
                dispatch(window, Event::Command(command));
            }
        }
        // SAFETY: ends this thread's message loop.
        Some(After::Quit) => unsafe { PostQuitMessage(0) },
        Some(After::Nothing) | None => {}
    }
}

unsafe extern "system" fn procedure(
    hwnd: HWND,
    message: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    if message == WM_DESTROY {
        // SAFETY: ends this thread's message loop.
        unsafe { PostQuitMessage(0) };
        return LRESULT(0);
    }
    // SAFETY: Windows sent `lparam` with `message`.
    let Some(event) = (unsafe { decode(message, wparam, lparam) }) else {
        // SAFETY: default handling for messages the app ignores.
        return unsafe { DefWindowProcW(hwnd, message, wparam, lparam) };
    };
    dispatch(WindowId::of(hwnd), event);
    LRESULT(isize::from(message == WM_POWERBROADCAST))
}

#[cfg(test)]
mod tests {
    use super::*;
    use windows::Win32::UI::WindowsAndMessaging::{
        GetWindowTextW, IsWindowVisible, PBT_APMRESUMEAUTOMATIC, PBT_APMSUSPEND, SendMessageW,
        WM_COMMAND, WTS_SESSION_LOCK, WTS_SESSION_UNLOCK,
    };

    const TEST: Flavor = Flavor {
        name: "TemplateTest",
        identifier: "io.github.napolitain.template.test",
        release: None,
    };
    const MINUTE: u64 = 60_000;

    /// The app with a user present, whatever this session's real state is.
    fn started(options: Options) -> Handle {
        started_as(TEST, options)
    }

    fn started_as(flavor: Flavor, options: Options) -> Handle {
        let handle = start(flavor, options).unwrap_or_else(|error| panic!("{error}"));
        handle.with(|app| {
            app.absence = Absence::default();
            app.update();
        });
        handle
    }

    fn send(hwnd: HWND, message: u32, wparam: usize, lparam: isize) {
        // SAFETY: delivers a message synchronously to a window on this thread.
        unsafe { SendMessageW(hwnd, message, Some(WPARAM(wparam)), Some(LPARAM(lparam))) };
    }

    fn pump(handle: &Handle) {
        assert!(handle.pump(Duration::from_millis(50)));
    }

    /// The text in the window, after checking that the menu agrees.
    fn shown(handle: &Handle) -> String {
        use windows::Win32::UI::WindowsAndMessaging::{GW_CHILD, GetWindow};
        let mut buffer = [0u16; 128];
        // SAFETY: reads the first control of a live window into a local.
        let len = unsafe {
            let label = GetWindow(handle.main.hwnd(), GW_CHILD).unwrap_or_default();
            GetWindowTextW(label, &mut buffer)
        };
        let text = String::from_utf16_lossy(&buffer[..usize::try_from(len).unwrap_or(0)]);
        let menu = handle.with(|app| app.menu()).unwrap_or_default();
        assert_eq!(menu.first(), Some(&Entry::Label(text.clone())));
        text
    }

    fn advance(handle: &Handle, minutes: u64) {
        handle.with(|app| {
            app.clock_offset += minutes * MINUTE;
            app.update();
        });
    }

    #[test]
    fn the_button_and_the_menu_drive_the_shared_timer() {
        let handle = started(Options::HIDDEN);
        assert_eq!(shown(&handle), "Ready");
        send(handle.main.hwnd(), WM_COMMAND, 1, 0);
        pump(&handle);
        assert_eq!(shown(&handle), "Running · 0 min");
        advance(&handle, 5);
        assert_eq!(shown(&handle), "Running · 5 min");
        handle.post_command(Command::Toggle);
        pump(&handle);
        assert_eq!(shown(&handle), "Paused · 5 min");
        handle.post_command(Command::Reset);
        handle.post_command(Command::Updates);
        pump(&handle);
        assert_eq!(shown(&handle), "Ready");
        handle.post_command(Command::Quit);
        assert!(!handle.pump(Duration::from_secs(1)));
    }

    #[test]
    fn the_text_changes_by_itself() {
        let handle = started(Options::HIDDEN);
        handle.with(|app| {
            app.toggle();
            app.clock_offset += MINUTE - 200;
            app.update();
        });
        assert_eq!(shown(&handle), "Running · 0 min");
        assert!(handle.pump(Duration::from_millis(600)));
        assert_eq!(shown(&handle), "Running · 1 min");
    }

    #[test]
    fn session_and_power_changes_hold_the_timer() {
        let handle = started(Options::HIDDEN);
        let app = handle.window();
        handle.with(App::toggle);
        advance(&handle, 2);
        let away = [
            (WM_WTSSESSION_CHANGE, WTS_SESSION_LOCK, WTS_SESSION_UNLOCK),
            (WM_POWERBROADCAST, PBT_APMSUSPEND, PBT_APMRESUMEAUTOMATIC),
        ];
        for (message, leave, back) in away {
            send(app, message, leave as usize, 0);
            advance(&handle, 60);
            assert_eq!(shown(&handle), "Waiting for your return · 2 min");
            send(app, message, back as usize, 0);
            assert_eq!(shown(&handle), "Running · 2 min");
        }
        send(app, WM_WTSSESSION_CHANGE, 0, 0);
        assert_eq!(shown(&handle), "Running · 2 min");
    }

    #[test]
    fn closing_hides_the_window_and_a_second_launch_shows_it() {
        // Launches find the window by this name, and tests run in parallel.
        let flavor = Flavor {
            identifier: "io.github.napolitain.template.test-launch",
            ..TEST
        };
        let options = Options {
            tray: false,
            present: true,
        };
        let handle = started_as(flavor, options);
        let main = handle.main.hwnd();
        // SAFETY: queries a window owned by this thread.
        let visible = || unsafe { IsWindowVisible(main) }.as_bool();
        assert!(visible(), "launch opens the window");
        for hide in [(WM_CLOSE, 0), (WM_COMMAND, 2)] {
            send(main, hide.0, hide.1, 0);
            assert!(!visible());
            crate::instance::show_running(flavor.identifier);
            pump(&handle);
            assert!(visible());
        }
        let area = windows::Win32::Foundation::RECT {
            right: 700,
            bottom: 400,
            ..Default::default()
        };
        send(main, WM_DPICHANGED, 0, (&raw const area) as isize);
        pump(&handle);
    }

    #[test]
    fn saved_opt_out_skips_launch_and_daily_checks() {
        let flavor = Flavor {
            identifier: "io.github.napolitain.template.test.automatic",
            release: Some("9999.12.31"),
            ..TEST
        };
        // Use the documented command before first launch. Neither a wrong
        // registry type nor an invalid DWORD should turn on background checks.
        let key = format!(r"HKCU\{}", flavor.settings_key());
        for (kind, value) in [("REG_SZ", "1"), ("REG_DWORD", "2"), ("REG_DWORD", "0")] {
            let result = std::process::Command::new("reg.exe")
                .args(["add", &key, "/v", "AutomaticUpdates"])
                .args(["/t", kind, "/d", value, "/f"])
                .output();
            assert!(result.is_ok_and(|output| output.status.success()));
            assert!(!settings::load(flavor).automatic_updates());
        }
        let saved = settings::load(flavor);
        let handle = started_as(flavor, Options::HIDDEN);
        let updates = || handle.with(|app| app.updates).flatten();
        assert_eq!(updates(), Some(Updates::new(saved)));
        send(handle.window(), WM_TIMER, TIMER_DAILY, 0);
        assert_eq!(updates(), Some(Updates::new(saved)));
        // Simulate an in-flight manual request so enabling checks stays local.
        handle.with(|app| {
            let mut active = Updates::new(saved);
            assert_eq!(active.request(true), Request::Check);
            app.updates = Some(active);
        });
        for enabled in [true, false] {
            handle.post_command(Command::ToggleAutomatic);
            pump(&handle);
            assert_eq!(
                updates().map(|u| u.settings.automatic_updates()),
                Some(enabled)
            );
            assert_eq!(settings::load(flavor).automatic_updates(), enabled);
        }
        let status = std::process::Command::new("reg.exe")
            .args(["delete", &key, "/f"])
            .output();
        assert!(status.is_ok_and(|output| output.status.success()));
        assert!(settings::load(flavor).automatic_updates());
    }

    #[test]
    fn system_notices_and_update_results_are_handled() {
        let handle = started(Options {
            tray: true,
            present: false,
        });
        let app = handle.window();
        send(app, WM_SETTINGCHANGE, 0, 0);
        send(app, TASKBAR_CREATED.load(Ordering::Relaxed), 0, 0);
        send(app, WM_TRAY, 0, 0x200);
        send(app, WM_TIMER, TIMER_DAILY, 0);
        pump(&handle);
        handle.with(|app| {
            let mut active = Updates::default();
            assert_eq!(active.request(false), Request::Check);
            app.updates = Some(active);
        });
        send(app, WM_UPDATED, Outcome::Current as usize, 0);
        let label = handle.with(|app| app.updates.map(Updates::label)).flatten();
        assert_eq!(label, Some("Up to Date · Check Again"));
        handle.with(|app| app.updates = None);
        send(app, WM_CLOSE, 0, 0);
        assert!(!handle.pump(Duration::from_secs(1)));
    }

    #[test]
    fn busy_apps_defer_events_through_the_queue() {
        let handle = started(Options::HIDDEN);
        APP.with(|cell| {
            let _busy = cell.borrow_mut();
            send(handle.window(), WM_TOGGLE, 0, 0);
        });
        assert_eq!(shown(&handle), "Ready", "deferred");
        pump(&handle);
        assert_eq!(shown(&handle), "Running · 0 min");
    }

    #[test]
    fn events_survive_deferral_and_messages_decode() {
        let events = [
            Event::Wake,
            Event::Daily,
            Event::Theme,
            Event::Rescale,
            Event::TaskbarCreated,
            Event::Show,
            Event::Toggle,
            Event::Menu { x: -5, y: 1200 },
            Event::Updated(Outcome::Installed),
            Event::Command(Command::Quit),
            Event::Command(Command::ToggleAutomatic),
            Event::Quit,
        ];
        for event in events.into_iter().chain(Change::ALL.map(Event::Change)) {
            let (tag, data) = event.pack();
            assert_eq!(Event::unpack(tag, data), Some(event));
        }
        assert_eq!(Event::unpack(99, 0), None);
        assert_eq!(Event::unpack(2, 99), None);
        assert_eq!(Event::unpack(10, 0), None);
        // SAFETY: none of these messages carry pointers.
        unsafe {
            let anchor = WPARAM(0xFFFB_0010);
            let menu = Some(Event::Menu { x: 16, y: -5 });
            for code in [NIN_SELECT, NIN_KEYSELECT, WM_CONTEXTMENU] {
                assert_eq!(
                    decode(WM_TRAY, anchor, LPARAM(isize::try_from(code).unwrap_or(0))),
                    menu
                );
            }
            assert_eq!(decode(WM_TRAY, anchor, LPARAM(0x200)), None);
            assert_eq!(
                decode(WM_TIMER, WPARAM(TIMER_WAKE), LPARAM(0)),
                Some(Event::Wake)
            );
            assert_eq!(decode(WM_TIMER, WPARAM(9), LPARAM(0)), None);
            assert_eq!(decode(0, WPARAM(0), LPARAM(0)), None);
        }
    }
}
