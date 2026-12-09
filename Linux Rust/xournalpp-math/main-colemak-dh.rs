use std::error::Error;
use std::fs::{self, OpenOptions};
use std::os::unix::io::AsRawFd;
use std::path::PathBuf;
use std::process::Command;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::thread;
use std::time::Duration;
use x11rb::connection::Connection;
use x11rb::protocol::xproto::*;
use x11rb::protocol::xtest::ConnectionExt as XTestExt;
use x11rb::rust_connection::RustConnection;

// === X11 KEYCODE REIKŠMĖS (COLEMAK-DH ORTHO) ===
const KEY_1: u8 = 10;
const KEY_2: u8 = 11;
const KEY_3: u8 = 12;
const KEY_4: u8 = 13;
const KEY_5: u8 = 14;
const KEY_6: u8 = 15;
const KEY_7: u8 = 16;
const KEY_MINUS: u8 = 20;
const KEY_EQUAL: u8 = 21;

const KEY_E: u8 = 45;
const KEY_R: u8 = 39;
const KEY_T: u8 = 41;
const KEY_Y: u8 = 32;
const KEY_O: u8 = 47;
const KEY_P: u8 = 27;
const KEY_A: u8 = 38;
const KEY_S: u8 = 40;
const KEY_D: u8 = 55;
const KEY_L: u8 = 30;
const KEY_Z: u8 = 52;
const KEY_C: u8 = 54;
const KEY_V: u8 = 56;

const KEY_CTRL_L: u8 = 37;
const KEY_SHIFT_L: u8 = 50;
const KEY_ALT_L: u8 = 64;

const KEY_F3: u8 = 69;
const KEY_F4: u8 = 70;
const KEY_F5: u8 = 71;
const KEY_F6: u8 = 72;
const KEY_F8: u8 = 74;
const KEY_F9: u8 = 75;
const KEY_F10: u8 = 76;
const KEY_F11: u8 = 95;
const KEY_F12: u8 = 96;

const KEY_SCROLL: u8 = 78;
const KEY_PAUSE: u8 = 127;
const KEY_HOME: u8 = 110;
const KEY_UP: u8 = 111;
const KEY_PGUP: u8 = 112;
const KEY_LEFT: u8 = 113;
const KEY_RIGHT: u8 = 114;
const KEY_END: u8 = 115;
const KEY_DOWN: u8 = 116;
const KEY_PGDN: u8 = 117;
const KEY_INS: u8 = 118;
const KEY_DEL: u8 = 119;

struct Atoms {
    net_active_window: Atom,
    wm_class: Atom,
}

/// Automatinis sargas: užtikrina, kad bet kokiu atveju (net ir įvykus klaidai)
/// klaviatūra ir Wacom būtų atstatyti į pradinę būseną.
struct CleanupGuard<'a> {
    conn: &'a RustConnection,
}

impl<'a> Drop for CleanupGuard<'a> {
    fn drop(&mut self) {
        release_all_modifiers(self.conn);
        reset_wacom_to_desktop();
    }
}

fn read_wacom_device_from_plugin_lua() -> Option<String> {
    let home = std::env::var("HOME").ok()?;
    let mut path = PathBuf::from(home);
    path.push(".config/xournalpp/plugins/XournalppMath/main.lua");

    let content = fs::read_to_string(path).ok()?;
    let mut device: Option<String> = None;
    let mut area: Option<String> = None;

    for raw_line in content.lines() {
        let line = raw_line.trim();
        if line.starts_with("--") {
            continue;
        }
        let line = line.split("--").next().unwrap_or("").trim();
        let line = line.strip_prefix("local ").unwrap_or(line).trim();

        if let Some((key, val)) = line.split_once('=') {
            let cleaned = val.trim().trim_matches('"').trim_matches('\'').trim();
            match key.trim() {
                "WACOM_DEVICE" if !cleaned.is_empty() => device = Some(cleaned.to_string()),
                "WACOM_AREA" if !cleaned.is_empty() => area = Some(cleaned.to_string()),
                _ => {}
            }
        }
    }

    area?;
    device
}

fn reset_wacom_to_desktop() {
    if let Some(device) = read_wacom_device_from_plugin_lua() {
        let _ = Command::new("xsetwacom")
            .args(["--set", &device, "MapToOutput", "desktop"])
            .status();
    }
}

fn release_all_modifiers(conn: &RustConnection) {
    let mods = [KEY_CTRL_L, KEY_SHIFT_L, KEY_ALT_L];
    for &m in &mods {
        let _ = conn.xtest_fake_input(KEY_RELEASE_EVENT, m, 0, x11rb::NONE, 0, 0, 0);
    }
    let _ = conn.flush();
}

fn connect_x11() -> Result<(RustConnection, usize), Box<dyn Error>> {
    if let Ok(res) = RustConnection::connect(None) {
        return Ok(res);
    }
    if let Ok(res) = RustConnection::connect(Some(":0")) {
        return Ok(res);
    }
    if let Ok(res) = RustConnection::connect(Some(":1")) {
        return Ok(res);
    }
    Err(format!(
        "Nepavyko prisijungti prie X11 serverio (DISPLAY={:?}).",
        std::env::var("DISPLAY").ok()
    )
    .into())
}

/// Išsiunčia fiktyvų įvykį į X11 serverį, kad pažadintų blokuojantį `wait_for_event()` ciklą.
fn wake_x11_loop(root: Window) {
    if let Ok((conn, _)) = connect_x11() {
        let event = ClientMessageEvent::new(32, root, AtomEnum::NONE, [0, 0, 0, 0, 0]);
        let _ = conn.send_event(false, root, EventMask::PROPERTY_CHANGE, event);
        let _ = conn.flush();
    }
}

fn main() -> Result<(), Box<dyn Error>> {
    let lock_path = match std::env::var("XDG_RUNTIME_DIR") {
        Ok(runtime_dir) => format!("{}/xournalpp-math.lock", runtime_dir),
        Err(_) => "/tmp/xournalpp-math.lock".to_string(),
    };

    let lock_file = OpenOptions::new()
        .create(true)
        .truncate(false)
        .write(true)
        .open(&lock_path)
        .or_else(|_| {
            OpenOptions::new()
                .create(true)
                .truncate(false)
                .write(true)
                .open("/tmp/xournalpp-math.lock")
        })
        .map_err(|e| format!("Nepavyko atidaryti lock failo: {}", e))?;

    let lock_result = unsafe { libc::flock(lock_file.as_raw_fd(), libc::LOCK_EX | libc::LOCK_NB) };

    if lock_result != 0 {
        eprintln!("xournalpp-math jau veikia.");
        return Ok(());
    }

    let (conn, screen_num) = connect_x11()?;
    let _guard = CleanupGuard { conn: &conn };

    let screen = &conn.setup().roots[screen_num];
    let root = screen.root;

    // Gijų sinchronizacijos vėliavėlės
    let is_sending = Arc::new(AtomicBool::new(false));
    let should_exit = Arc::new(AtomicBool::new(false));

    // 1. Ctrl+C (SIGINT) ir killall/pkill (SIGTERM) apdorojimas
    let should_exit_ctrlc = Arc::clone(&should_exit);
    let is_sending_ctrlc = Arc::clone(&is_sending);
    ctrlc::set_handler(move || {
        while is_sending_ctrlc.load(Ordering::SeqCst) {
            thread::sleep(Duration::from_millis(10));
        }
        should_exit_ctrlc.store(true, Ordering::SeqCst);
        wake_x11_loop(root);
    })?;

    // 2. Foninė gija tikrina, ar dar veikia xournalpp
    let is_sending_clone = Arc::clone(&is_sending);
    let should_exit_clone = Arc::clone(&should_exit);
    thread::spawn(move || {
        thread::sleep(Duration::from_secs(3));
        loop {
            thread::sleep(Duration::from_secs(1));

            if let Ok(output) = Command::new("pgrep").args(["-x", "xournalpp"]).output() {
                if output.stdout.is_empty() {
                    while is_sending_clone.load(Ordering::SeqCst) {
                        thread::sleep(Duration::from_millis(10));
                    }

                    should_exit_clone.store(true, Ordering::SeqCst);
                    wake_x11_loop(root);
                    break;
                }
            }
        }
    });

    let atoms = Atoms {
        net_active_window: conn
            .intern_atom(false, b"_NET_ACTIVE_WINDOW")?
            .reply()
            .map_err(|e| format!("intern_atom _NET_ACTIVE_WINDOW: {}", e))?
            .atom,
        wm_class: conn
            .intern_atom(false, b"WM_CLASS")?
            .reply()
            .map_err(|e| format!("intern_atom WM_CLASS: {}", e))?
            .atom,
    };

    conn.change_window_attributes(
        root,
        &ChangeWindowAttributesAux::new().event_mask(EventMask::PROPERTY_CHANGE),
    )?;

    let mut is_grabbed = false;
    update_grab_state(&conn, root, &atoms, &mut is_grabbed)?;
    conn.flush()?;

    loop {
        if should_exit.load(Ordering::SeqCst) {
            break;
        }

        let event = conn.wait_for_event()?;

        if should_exit.load(Ordering::SeqCst) {
            break;
        }

        match event {
            x11rb::protocol::Event::PropertyNotify(ev) if ev.atom == atoms.net_active_window => {
                update_grab_state(&conn, root, &atoms, &mut is_grabbed)?;
                conn.flush()?;
            }

            x11rb::protocol::Event::KeyRelease(ev) => {
                let is_ctrl = ev.state.contains(KeyButMask::CONTROL);
                let is_shift = ev.state.contains(KeyButMask::SHIFT);

                // Pažymime, kad pradedamas siuntimas
                is_sending.store(true, Ordering::SeqCst);

                let res = match (ev.detail, is_ctrl, is_shift) {
                    (KEY_F3, false, false) => send_combo(&conn, &[KEY_CTRL_L], KEY_MINUS),
                    (KEY_F4, false, false) => send_combo(&conn, &[KEY_CTRL_L], KEY_EQUAL),
                    (KEY_F5, false, false) => send_combo(&conn, &[KEY_CTRL_L], KEY_L),
                    (KEY_F6, false, false) => send_combo(&conn, &[KEY_CTRL_L, KEY_SHIFT_L], KEY_L),
                    (KEY_F8, false, false) => send_combo(&conn, &[KEY_ALT_L], KEY_A),
                    (KEY_F9, false, false) => send_combo(&conn, &[KEY_ALT_L], KEY_S),
                    (KEY_F10, false, false) => send_combo(&conn, &[KEY_CTRL_L, KEY_SHIFT_L], KEY_O),
                    (KEY_F11, false, false) => send_combo(&conn, &[KEY_CTRL_L], KEY_V),
                    (KEY_F12, false, false) => send_combo(&conn, &[KEY_ALT_L], KEY_C),

                    (KEY_SCROLL, false, false) => {
                        send_combo(&conn, &[KEY_CTRL_L, KEY_SHIFT_L], KEY_P)
                    }
                    (KEY_PAUSE, false, false) => {
                        send_combo(&conn, &[KEY_CTRL_L, KEY_SHIFT_L], KEY_E)
                    }
                    (KEY_INS, false, false) => {
                        send_combo(&conn, &[KEY_CTRL_L, KEY_SHIFT_L], KEY_T)
                    }
                    (KEY_HOME, false, false) => send_combo(&conn, &[KEY_CTRL_L], KEY_7),
                    (KEY_END, false, false) => {
                        send_combo(&conn, &[KEY_CTRL_L, KEY_SHIFT_L], KEY_R)
                    }
                    (KEY_PGUP, false, false) => send_combo(&conn, &[KEY_CTRL_L], KEY_D),
                    (KEY_PGDN, false, false) => {
                        send_combo(&conn, &[KEY_CTRL_L, KEY_SHIFT_L], KEY_DEL)
                    }

                    (KEY_UP, false, false) => send_combo(&conn, &[KEY_CTRL_L], KEY_2),
                    (KEY_DOWN, false, false) => send_combo(&conn, &[KEY_CTRL_L], KEY_3),
                    (KEY_LEFT, false, false) => send_combo(&conn, &[KEY_CTRL_L], KEY_Z),
                    (KEY_RIGHT, false, false) => send_combo(&conn, &[KEY_CTRL_L], KEY_Y),

                    (KEY_HOME, false, true) => send_combo_no_shift(&conn, &[KEY_CTRL_L], KEY_1),
                    (KEY_LEFT, false, true) => {
                        send_combo_no_shift(&conn, &[KEY_CTRL_L, KEY_SHIFT_L], KEY_4)
                    }
                    (KEY_RIGHT, false, true) => send_combo_no_shift(&conn, &[KEY_CTRL_L], KEY_5),
                    (KEY_UP, false, true) => send_combo_no_shift(&conn, &[KEY_CTRL_L], KEY_6),
                    (KEY_LEFT, true, false) => send_arrow_passthrough(
                        &conn,
                        root,
                        ModMask::CONTROL,
                        KEY_LEFT,
                        &[KEY_CTRL_L],
                    ),
                    (KEY_RIGHT, true, false) => send_arrow_passthrough(
                        &conn,
                        root,
                        ModMask::CONTROL,
                        KEY_RIGHT,
                        &[KEY_CTRL_L],
                    ),
                    _ => Ok(()),
                };

                is_sending.store(false, Ordering::SeqCst);
                res?;
            }
            _ => {}
        }
    }

    // Tvarkingai atlaisviname perimtus klavišus prieš išjungiant programą
    if is_grabbed {
        ungrab_all(&conn, root);
        conn.flush()?;
    }

    Ok(())
}

fn send_arrow_passthrough(
    conn: &RustConnection,
    root: Window,
    grab_mod: ModMask,
    key: u8,
    send_mods: &[u8],
) -> Result<(), Box<dyn Error>> {
    let lock_masks = [
        ModMask::from(0u16),
        ModMask::M2,
        ModMask::LOCK,
        ModMask::M2 | ModMask::LOCK,
    ];

    for &mask in &lock_masks {
        let _ = conn.ungrab_key(key, root, grab_mod | mask);
    }
    conn.flush()?;

    let combo_res = send_combo(conn, send_mods, key);

    for &mask in &lock_masks {
        let _ = conn.grab_key(
            false,
            root,
            grab_mod | mask,
            key,
            GrabMode::ASYNC,
            GrabMode::ASYNC,
        );
    }
    conn.flush()?;

    combo_res
}

fn get_grab_keys() -> ([u8; 20], [u8; 4], [ModMask; 4]) {
    let lock_masks = [
        ModMask::from(0u16),
        ModMask::M2,
        ModMask::LOCK,
        ModMask::M2 | ModMask::LOCK,
    ];

    let simple_keys = [
        KEY_F3, KEY_F4, KEY_F5, KEY_F6, KEY_F8, KEY_F9, KEY_F10, KEY_F11, KEY_F12, KEY_SCROLL,
        KEY_PAUSE, KEY_INS, KEY_HOME, KEY_END, KEY_PGUP, KEY_PGDN, KEY_UP, KEY_DOWN, KEY_LEFT,
        KEY_RIGHT,
    ];

    let shift_keys = [KEY_HOME, KEY_LEFT, KEY_RIGHT, KEY_UP];

    (simple_keys, shift_keys, lock_masks)
}

fn ungrab_all(conn: &RustConnection, root: Window) {
    let (simple_keys, shift_keys, lock_masks) = get_grab_keys();

    for &mask in &lock_masks {
        for &key in &simple_keys {
            let _ = conn.ungrab_key(key, root, mask);
        }
        for &key in &shift_keys {
            let _ = conn.ungrab_key(key, root, ModMask::SHIFT | mask);
        }
        let _ = conn.ungrab_key(KEY_LEFT, root, ModMask::CONTROL | mask);
        let _ = conn.ungrab_key(KEY_RIGHT, root, ModMask::CONTROL | mask);
    }
}

fn update_grab_state(
    conn: &RustConnection,
    root: Window,
    atoms: &Atoms,
    is_grabbed: &mut bool,
) -> Result<(), Box<dyn Error>> {
    let (simple_keys, shift_keys, lock_masks) = get_grab_keys();
    let xpp_active = is_xournal_active(conn, root, atoms).unwrap_or(false);

    if xpp_active {
        if !*is_grabbed {
            for &mask in &lock_masks {
                for &key in &simple_keys {
                    conn.grab_key(false, root, mask, key, GrabMode::ASYNC, GrabMode::ASYNC)?;
                }
                for &key in &shift_keys {
                    conn.grab_key(
                        false,
                        root,
                        ModMask::SHIFT | mask,
                        key,
                        GrabMode::ASYNC,
                        GrabMode::ASYNC,
                    )?;
                }
                conn.grab_key(
                    false,
                    root,
                    ModMask::CONTROL | mask,
                    KEY_LEFT,
                    GrabMode::ASYNC,
                    GrabMode::ASYNC,
                )?;
                conn.grab_key(
                    false,
                    root,
                    ModMask::CONTROL | mask,
                    KEY_RIGHT,
                    GrabMode::ASYNC,
                    GrabMode::ASYNC,
                )?;
            }
            *is_grabbed = true;
        }
    } else if *is_grabbed {
        ungrab_all(conn, root);
        release_all_modifiers(conn);
        *is_grabbed = false;
    }

    Ok(())
}

fn is_xournal_active(
    conn: &RustConnection,
    root: Window,
    atoms: &Atoms,
) -> Result<bool, Box<dyn Error>> {
    let reply = conn
        .get_property(false, root, atoms.net_active_window, AtomEnum::WINDOW, 0, 1)?
        .reply()?;

    if let Some(active_win) = reply.value32().and_then(|mut iter| iter.next()) {
        if active_win == 0 {
            return Ok(false);
        }

        let class_reply = conn
            .get_property(false, active_win, atoms.wm_class, AtomEnum::STRING, 0, 64)?
            .reply()?;

        let class_str = String::from_utf8_lossy(&class_reply.value);
        return Ok(class_str.to_lowercase().contains("xournalpp"));
    }

    Ok(false)
}

fn send_combo(conn: &RustConnection, modifiers: &[u8], keycode: u8) -> Result<(), Box<dyn Error>> {
    let delay = Duration::from_millis(12);

    for &m in modifiers {
        conn.xtest_fake_input(KEY_PRESS_EVENT, m, 0, x11rb::NONE, 0, 0, 0)?;
    }
    conn.flush()?;
    thread::sleep(delay);

    conn.xtest_fake_input(KEY_PRESS_EVENT, keycode, 0, x11rb::NONE, 0, 0, 0)?;
    conn.flush()?;
    thread::sleep(delay);

    conn.xtest_fake_input(KEY_RELEASE_EVENT, keycode, 0, x11rb::NONE, 0, 0, 0)?;
    conn.flush()?;
    thread::sleep(delay);

    for &m in modifiers.iter().rev() {
        conn.xtest_fake_input(KEY_RELEASE_EVENT, m, 0, x11rb::NONE, 0, 0, 0)?;
    }
    conn.flush()?;
    Ok(())
}

fn send_combo_no_shift(
    conn: &RustConnection,
    modifiers: &[u8],
    keycode: u8,
) -> Result<(), Box<dyn Error>> {
    // 1. Laikinai nuimame Shift, kad kombinacija išsiųstų švariai
    conn.xtest_fake_input(KEY_RELEASE_EVENT, KEY_SHIFT_L, 0, x11rb::NONE, 0, 0, 0)?;
    conn.flush()?;
    thread::sleep(Duration::from_millis(12));

    // 2. Išsiunčiame reikiamą kombinaciją (Ctrl+1, Ctrl+Shift+4, Ctrl+5 arba Ctrl+6)
    let res = send_combo(conn, modifiers, keycode);

    // 3. Grąžiname Shift būseną atgal, kad laikant Shift veiktų ir kiti paspaudimai
    conn.xtest_fake_input(KEY_PRESS_EVENT, KEY_SHIFT_L, 0, x11rb::NONE, 0, 0, 0)?;
    conn.flush()?;

    res
}
