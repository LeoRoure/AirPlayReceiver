//! L'iPhone de la scène décolle et devient la fenêtre vidéo.
//!
//! La vidéo vit dans une fenêtre d'UxPlay, un autre programme. Un calque transparent posé sur l'écran joue
//! l'envol ; pendant ce temps la fenêtre vidéo attend hors de l'écran. À l'atterrissage, elle est placée
//! exactement sous l'iPhone, puis le calque s'efface. Au débranchement, le trajet se fait en sens inverse.

use serde::{Deserialize, Serialize};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::{Duration, Instant};
use tauri::{AppHandle, Emitter, Manager, PhysicalPosition, PhysicalSize};

/// Écran d'un iPhone récent, et la part de la hauteur de travail que prend la vidéo.
const PHONE_ASPECT: f64 = 1179.0 / 2556.0;
const FILL: f64 = 0.86;
/// Au-delà, la vidéo est montrée quoi qu'il arrive : un envol raté ne doit pas la laisser hors de l'écran.
const PATIENCE: Duration = Duration::from_secs(4);

#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Rect {
    pub x: f64,
    pub y: f64,
    pub w: f64,
    pub h: f64,
}

#[derive(Default)]
struct Inner {
    /// Change à chaque connexion : une surveillance dépassée s'arrête d'elle-même.
    session: u64,
    watching: bool,
    flying: bool,
    landed: bool,
    /// Finition claire, pour la barre de titre de la vidéo.
    light: bool,
    /// Fenêtre vidéo de la session, et son rectangle utile la dernière fois qu'on l'a vue.
    video: Option<isize>,
    last: Option<Rect>,
    /// Format (largeur / hauteur) de la vidéo reçue, quand UxPlay l'a annoncé.
    aspect: Option<f64>,
}

#[derive(Clone, Default)]
pub struct Envol(Arc<Mutex<Inner>>);

#[derive(Clone, Serialize)]
struct Flight {
    from: Rect,
    to: Rect,
    light: bool,
    back: bool,
}

/// La vidéo a pivoté : même grand côté, même centre, sans sortir de la zone de travail.
fn turn(current: Rect, aspect: f64, area: Rect) -> Rect {
    let long = current.w.max(current.h);
    let (w, h) = if aspect >= 1.0 { (long, long / aspect) } else { (long * aspect, long) };
    // Une marge pour la barre de titre et les bords de la fenêtre.
    let shrink = (area.w * 0.96 / w).min(area.h * 0.92 / h).min(1.0);
    let (w, h) = (w * shrink, h * shrink);
    let x = (current.x + (current.w - w) / 2.0).min(area.x + area.w * 0.98 - w).max(area.x + area.w * 0.02);
    let y = (current.y + (current.h - h) / 2.0).min(area.y + area.h * 0.98 - h).max(area.y + area.h * 0.06);
    Rect { x: x.round(), y: y.round(), w: w.round(), h: h.round() }
}

/// Place un rectangle au format `aspect` au centre de la zone de travail.
fn fit(area: Rect, aspect: f64) -> Rect {
    let h = (area.h * FILL).min(area.w * FILL / aspect);
    let w = h * aspect;
    Rect { x: (area.x + (area.w - w) / 2.0).round(), y: (area.y + (area.h - h) / 2.0).round(), w: w.round(), h: h.round() }
}

impl Envol {
    fn lock(&self) -> MutexGuard<'_, Inner> {
        self.0.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// À appeler dès que la recopie démarre : guette la fenêtre d'UxPlay jusqu'à la fin de la session.
    pub fn watch_once(&self, app: &AppHandle, pid: u32, title: String) {
        let session = {
            let mut inner = self.lock();
            if inner.watching {
                return;
            }
            // L'app demande le vol au même moment : garder ce qu'elle a déjà posé.
            inner.watching = true;
            inner.last = None;
            inner.aspect = None;
            inner.session
        };
        let (this, app) = (self.clone(), app.clone());
        std::thread::spawn(move || this.follow(&app, pid, session, &title));
    }

    /// Taille de la vidéo annoncée par UxPlay.
    pub fn reshape(&self, (w, h): (u32, u32)) {
        self.lock().aspect = Some(f64::from(w) / f64::from(h.max(1)));
    }

    /// Fin de la recopie : arrête la surveillance.
    pub fn release(&self, app: &AppHandle) {
        let mut inner = self.lock();
        if inner.flying {
            let _ = app.emit_to("envol", "abort", ());
        }
        inner.session += 1;
        inner.watching = false;
        inner.video = None;
        inner.flying = false;
    }

    /// L'iPhone est en l'air : la vidéo doit attendre son atterrissage.
    fn holding(&self) -> bool {
        let inner = self.lock();
        inner.flying && !inner.landed
    }

    fn follow(&self, app: &AppHandle, pid: u32, session: u64, title: &str) {
        // Windows prévient dès la création de la fenêtre : elle est mise de côté avant d'être vue.
        let this = self.clone();
        let _hook = win::Hook::new(pid, move || this.holding());
        let video = loop {
            if self.lock().session != session {
                return;
            }
            if let Some(found) = win::video_window(pid) {
                break found;
            }
            win::pump(8);
        };
        let aspect = win::client(video).map_or(PHONE_ASPECT, |r| r.w / r.h.max(1.0));
        {
            let mut inner = self.lock();
            if inner.session != session {
                return;
            }
            inner.video = Some(video);
        }
        if self.holding() {
            win::park(video);
        }
        win::dress(video, title, self.lock().light);
        let found = Instant::now();
        // Attendre l'atterrissage, sinon placer tout de suite.
        loop {
            let inner = self.lock();
            if inner.session != session {
                return;
            }
            if !inner.flying || inner.landed || found.elapsed() > PATIENCE {
                break;
            }
            drop(inner);
            win::pump(4);
        }
        self.lock().landed = true;
        let mut applied = self.lock().aspect.unwrap_or(aspect);
        if let Some(area) = work_area(app) {
            win::place(video, fit(area, applied));
        }
        let flying = self.lock().flying;
        if flying {
            win::next_frames();
            let _ = app.emit_to("envol", "reveal", ());
        }
        // Suivre la rotation de l'iPhone, et se souvenir de la place de la fenêtre pour le retour.
        while self.lock().session == session {
            let wanted = self.lock().aspect;
            if let Some(rect) = win::client(video) {
                // Agrandie ou en plein écran : la taille est celle choisie par l'utilisateur.
                match wanted {
                    Some(aspect) if (aspect - applied).abs() > 0.01 && win::is_floating(video) => {
                        applied = aspect;
                        if let Some(area) = work_area_around(app, rect) {
                            win::resize(video, turn(rect, aspect, area));
                        }
                    }
                    _ => self.lock().last = Some(rect),
                }
            }
            win::pump(100);
        }
    }
}

/// Zone de travail de l'écran où se trouve l'application, en pixels physiques.
fn work_area(app: &AppHandle) -> Option<Rect> {
    let monitor = app.get_webview_window("main")?.current_monitor().ok()??;
    let area = monitor.work_area();
    Some(Rect {
        x: area.position.x as f64,
        y: area.position.y as f64,
        w: area.size.width as f64,
        h: area.size.height as f64,
    })
}

/// Zone de travail de l'écran qui contient le centre de `rect`.
fn work_area_around(app: &AppHandle, rect: Rect) -> Option<Rect> {
    let monitor = app.monitor_from_point(rect.x + rect.w / 2.0, rect.y + rect.h / 2.0).ok().flatten();
    let Some(monitor) = monitor else { return work_area(app) };
    let area = monitor.work_area();
    Some(Rect {
        x: area.position.x as f64,
        y: area.position.y as f64,
        w: area.size.width as f64,
        h: area.size.height as f64,
    })
}

/// Lance un vol. `phone` : place de l'iPhone dans la page, en pixels CSS. Faux si le vol n'a pas lieu.
#[tauri::command(async)]
pub fn fly(app: AppHandle, envol: tauri::State<Envol>, phone: Rect, light: bool, back: bool) -> bool {
    let (Some(main), Some(layer)) = (app.get_webview_window("main"), app.get_webview_window("envol")) else {
        return false;
    };
    let shown = main.is_visible().unwrap_or(false) && !main.is_minimized().unwrap_or(true);
    let (true, Some(area), Ok(origin), Ok(scale)) = (shown, work_area(&app), main.inner_position(), main.scale_factor()) else {
        return false;
    };
    let end = if back {
        // La vidéo a pu être déplacée : partir d'où elle était, si c'est sur le même écran.
        let Some(last) = envol.lock().last else { return false };
        // Les poses sont celles d'un iPhone debout : pas de retour depuis une vidéo couchée.
        if last.w > last.h {
            return false;
        }
        let (cx, cy) = (last.x + last.w / 2.0, last.y + last.h / 2.0);
        if cx < area.x || cx > area.x + area.w || cy < area.y || cy > area.y + area.h {
            return false;
        }
        last
    } else {
        let mut inner = envol.lock();
        // La vidéo est déjà en place : rien à raccorder.
        if inner.video.is_some() {
            return false;
        }
        inner.flying = true;
        inner.landed = false;
        inner.light = light;
        fit(area, PHONE_ASPECT)
    };
    let ready = layer
        .set_position(PhysicalPosition::new(area.x, area.y))
        .and_then(|_| layer.set_size(PhysicalSize::new(area.w, area.h)))
        .and_then(|_| layer.set_ignore_cursor_events(true));
    if ready.is_err() {
        envol.lock().flying = false;
        return false;
    }
    let local = |r: Rect| Rect { x: r.x - area.x, y: r.y - area.y, ..r };
    let from = Rect {
        x: origin.x as f64 + phone.x * scale,
        y: origin.y as f64 + phone.y * scale,
        w: phone.w * scale,
        h: phone.h * scale,
    };
    if let Ok(handle) = layer.hwnd() {
        win::show_quietly(handle.0 as isize);
    }
    let flight = Flight { from: local(from), to: local(end), light, back };
    layer.emit_to("envol", "fly", flight).is_ok()
}

/// Le calque prévient que l'iPhone est arrivé à sa place.
#[tauri::command]
pub fn landed(envol: tauri::State<Envol>) {
    envol.lock().landed = true;
}

/// Le calque reste toujours « ouvert », hors de l'écran entre deux vols : l'ouvrir et le fermer déclencherait
/// les animations de fenêtres de Windows ou d'autres utilitaires par-dessus la nôtre.
pub fn prepare(app: &AppHandle) {
    if let Some(layer) = app.get_webview_window("envol") {
        let _ = layer.set_ignore_cursor_events(true);
        if let Ok(handle) = layer.hwnd() {
            win::park(handle.0 as isize);
            win::show_quietly(handle.0 as isize);
        }
    }
}

/// Le calque a fini : le remettre hors de l'écran.
#[tauri::command]
pub fn flight_over(app: AppHandle, envol: tauri::State<Envol>) {
    envol.lock().flying = false;
    if let Some(layer) = app.get_webview_window("envol") {
        if let Ok(handle) = layer.hwnd() {
            win::park(handle.0 as isize);
        }
    }
}

#[cfg(windows)]
mod win {
    use super::Rect;
    use windows_sys::Win32::Foundation::{HWND, LPARAM, POINT, RECT};
    use windows_sys::Win32::Graphics::Dwm::{DwmFlush, DwmSetWindowAttribute, DWMWA_CAPTION_COLOR, DWMWA_USE_IMMERSIVE_DARK_MODE};
    use windows_sys::Win32::Graphics::Gdi::ClientToScreen;
    use std::cell::RefCell;
    use windows_sys::Win32::UI::Accessibility::{SetWinEventHook, UnhookWinEvent, HWINEVENTHOOK};
    use windows_sys::Win32::UI::WindowsAndMessaging::*;

    thread_local! {
        static HOLDING: RefCell<Option<Box<dyn Fn() -> bool>>> = const { RefCell::new(None) };
    }

    /// Écoute la naissance et les mouvements des fenêtres d'un processus, dans le fil qui l'a créé.
    pub struct Hook(HWINEVENTHOOK);

    impl Hook {
        pub fn new(pid: u32, holding: impl Fn() -> bool + 'static) -> Self {
            HOLDING.set(Some(Box::new(holding)));
            // SAFETY : `moved` est une fonction statique ; le crochet est retiré par `drop`, dans ce même fil.
            Self(unsafe {
                SetWinEventHook(EVENT_OBJECT_CREATE, EVENT_OBJECT_LOCATIONCHANGE, std::ptr::null_mut(), Some(moved), pid, 0, WINEVENT_OUTOFCONTEXT)
            })
        }
    }

    impl Drop for Hook {
        fn drop(&mut self) {
            // SAFETY : voir `new`.
            unsafe { UnhookWinEvent(self.0) };
            HOLDING.set(None);
        }
    }

    unsafe extern "system" fn moved(_: HWINEVENTHOOK, event: u32, window: HWND, object: i32, child: i32, _: u32, _: u32) {
        if object != OBJID_WINDOW || child != 0 || !matches!(event, EVENT_OBJECT_CREATE | EVENT_OBJECT_SHOW | EVENT_OBJECT_LOCATIONCHANGE) {
            return;
        }
        // SAFETY : `window` est donnée par Windows ; périmée, elle fait seulement échouer ces appels.
        let framed = unsafe { GetWindowLongW(window, GWL_STYLE) as u32 & WS_CAPTION == WS_CAPTION && GetAncestor(window, GA_ROOT) == window };
        if framed && HOLDING.with_borrow(|h| h.as_ref().is_some_and(|f| f())) {
            park(window as isize);
        }
    }

    /// Attend `ms` au plus, en traitant les annonces de Windows.
    pub fn pump(ms: u32) {
        // SAFETY : boucle de messages ordinaire de ce fil.
        unsafe {
            MsgWaitForMultipleObjectsEx(0, std::ptr::null(), ms, QS_ALLINPUT, MWMO_INPUTAVAILABLE);
            let mut message: MSG = std::mem::zeroed();
            while PeekMessageW(&mut message, std::ptr::null_mut(), 0, 0, PM_REMOVE) != 0 {
                DispatchMessageW(&message);
            }
        }
    }

    struct Search {
        pid: u32,
        found: HWND,
    }

    /// La fenêtre principale visible du processus `pid`.
    pub fn video_window(pid: u32) -> Option<isize> {
        unsafe extern "system" fn check(window: HWND, data: LPARAM) -> i32 {
            // SAFETY : `data` pointe sur le `Search` de l'appelant, vivant pendant l'énumération.
            let search = unsafe { &mut *(data as *mut Search) };
            let mut owner = 0;
            // SAFETY : `window` est donnée par Windows.
            unsafe { GetWindowThreadProcessId(window, &mut owner) };
            if owner == search.pid && unsafe { IsWindowVisible(window) } != 0 {
                search.found = window;
                return 0;
            }
            1
        }
        let mut search = Search { pid, found: std::ptr::null_mut() };
        // SAFETY : `check` ne garde pas le pointeur après l'énumération.
        unsafe { EnumWindows(Some(check), &mut search as *mut _ as LPARAM) };
        (!search.found.is_null()).then_some(search.found as isize)
    }

    /// Zone utile de la fenêtre, sans son cadre, en pixels de l'écran.
    pub fn client(window: isize) -> Option<Rect> {
        let window = window as HWND;
        // SAFETY : une poignée périmée fait seulement échouer ces appels.
        unsafe {
            let (mut r, mut p): (RECT, POINT) = (std::mem::zeroed(), std::mem::zeroed());
            if IsIconic(window) != 0 || GetClientRect(window, &mut r) == 0 || ClientToScreen(window, &mut p) == 0 || r.right == 0 {
                return None;
            }
            Some(Rect { x: p.x as f64, y: p.y as f64, w: r.right as f64, h: r.bottom as f64 })
        }
    }

    /// Hors de l'écran, mais toujours « visible » : la vidéo continue de s'y dessiner.
    /// Sans prévenir UxPlay d'abord : son fil est occupé à préparer la vidéo, et l'attendre laisserait voir la fenêtre.
    pub fn park(window: isize) {
        let window = window as HWND;
        // SAFETY : voir `client`.
        unsafe {
            let mut r: RECT = std::mem::zeroed();
            if GetWindowRect(window, &mut r) != 0 && r.left != -32000 {
                SetWindowPos(window, std::ptr::null_mut(), -32000, 0, 0, 0, SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE | SWP_NOSENDCHANGING);
            }
        }
    }

    /// Donne à la fenêtre vidéo le nom de l'iPhone et la teinte de l'application.
    pub fn dress(window: isize, title: &str, light: bool) {
        let window = window as HWND;
        let text: Vec<u16> = title.encode_utf16().chain([0]).collect();
        let color: u32 = if light { crate::CAPTION_LIGHT } else { crate::CAPTION_DARK };
        let dark = i32::from(!light);
        // SAFETY : le texte et les valeurs vivent pendant les appels ; l'envoi abandonne si UxPlay ne répond pas.
        unsafe {
            SendMessageTimeoutW(window, WM_SETTEXT, 0, text.as_ptr() as LPARAM, SMTO_ABORTIFHUNG, 200, std::ptr::null_mut());
            DwmSetWindowAttribute(window, DWMWA_USE_IMMERSIVE_DARK_MODE as u32, (&raw const dark).cast(), 4);
            DwmSetWindowAttribute(window, DWMWA_CAPTION_COLOR as u32, (&raw const color).cast(), 4);
        }
    }

    /// Fenêtre ordinaire : ni agrandie, ni réduite, ni en plein écran.
    pub fn is_floating(window: isize) -> bool {
        let window = window as HWND;
        // SAFETY : voir `client`.
        unsafe { IsZoomed(window) == 0 && IsIconic(window) == 0 && GetWindowLongW(window, GWL_STYLE) as u32 & WS_CAPTION == WS_CAPTION }
    }

    /// Fait coïncider la zone utile de la fenêtre avec `area`, et la met devant.
    pub fn place(window: isize, area: Rect) {
        arrange(window, area, HWND_TOP, SWP_NOACTIVATE);
        // SAFETY : voir `client`.
        unsafe { SetForegroundWindow(window as HWND) };
    }

    /// Pareil, sans changer l'ordre des fenêtres ni prendre le clavier.
    pub fn resize(window: isize, area: Rect) {
        arrange(window, area, std::ptr::null_mut(), SWP_NOACTIVATE | SWP_NOZORDER);
    }

    fn arrange(window: isize, area: Rect, above: HWND, flags: u32) {
        let window = window as HWND;
        // SAFETY : voir `client`.
        unsafe {
            let mut frame: RECT = std::mem::zeroed();
            let (mut inside, mut corner): (RECT, POINT) = (std::mem::zeroed(), std::mem::zeroed());
            if GetWindowRect(window, &mut frame) == 0
                || GetClientRect(window, &mut inside) == 0
                || ClientToScreen(window, &mut corner) == 0
            {
                return;
            }
            let (left, top) = (corner.x - frame.left, corner.y - frame.top);
            let extra_w = frame.right - frame.left - inside.right;
            let extra_h = frame.bottom - frame.top - inside.bottom;
            SetWindowPos(
                window,
                above,
                area.x as i32 - left,
                area.y as i32 - top,
                area.w as i32 + extra_w,
                area.h as i32 + extra_h,
                flags,
            );
        }
    }

    /// Affiche le calque sans lui donner le clavier.
    pub fn show_quietly(window: isize) {
        // SAFETY : fenêtre de l'application.
        unsafe { SetWindowPos(window as HWND, HWND_TOPMOST, 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_SHOWWINDOW) };
    }

    /// Laisse le bureau composer la vidéo à sa nouvelle place avant de la dévoiler.
    pub fn next_frames() {
        for _ in 0..3 {
            // SAFETY : sans argument.
            unsafe { DwmFlush() };
        }
    }
}

#[cfg(not(windows))]
mod win {
    use super::Rect;
    pub fn video_window(_: u32) -> Option<isize> {
        None
    }
    pub fn client(_: isize) -> Option<Rect> {
        None
    }
    pub struct Hook;
    impl Hook {
        pub fn new(_: u32, _: impl Fn() -> bool + 'static) -> Self {
            Self
        }
    }
    pub fn pump(ms: u32) {
        std::thread::sleep(std::time::Duration::from_millis(ms.into()));
    }
    pub fn park(_: isize) {}
    pub fn dress(_: isize, _: &str, _: bool) {}
    pub fn place(_: isize, _: Rect) {}
    pub fn resize(_: isize, _: Rect) {}
    pub fn is_floating(_: isize) -> bool {
        false
    }
    pub fn show_quietly(_: isize) {}
    pub fn next_frames() {}
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rotating_swaps_the_sides_around_the_same_center() {
        let area = Rect { x: 0.0, y: 0.0, w: 3440.0, h: 1400.0 };
        let portrait = fit(area, PHONE_ASPECT);
        let landscape = turn(portrait, 1.0 / PHONE_ASPECT, area);
        assert!((landscape.w - portrait.h).abs() <= 1.0 && (landscape.h - portrait.w).abs() <= 1.0);
        assert!((landscape.x + landscape.w / 2.0 - portrait.x - portrait.w / 2.0).abs() <= 1.0);
        // Au bord d'un petit écran, la fenêtre reste dedans.
        let small = Rect { x: 0.0, y: 0.0, w: 1000.0, h: 900.0 };
        let r = turn(Rect { x: 700.0, y: 0.0, w: 300.0, h: 1200.0 }, 2.0, small);
        assert!(r.x >= 0.0 && r.y >= 0.0 && r.x + r.w <= small.w && r.y + r.h <= small.h);
    }

    #[test]
    fn the_video_fits_the_screen_and_keeps_its_shape() {
        let area = Rect { x: -1080.0, y: -480.0, w: 1080.0, h: 1872.0 };
        for aspect in [PHONE_ASPECT, 1.0 / PHONE_ASPECT, 4.0 / 3.0] {
            let r = fit(area, aspect);
            assert!((r.w / r.h - aspect).abs() < 0.01);
            assert!(r.x >= area.x && r.y >= area.y && r.x + r.w <= area.x + area.w && r.y + r.h <= area.y + area.h);
        }
    }
}
