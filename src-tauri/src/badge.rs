//! The unread badge drawn over the taskbar button on Windows.
//!
//! The tray icon shows the count as text; the taskbar button instead gets an
//! overlay icon: a sea-green circle with the count, the same colour language
//! as the in-app badges.

use std::sync::{
    atomic::{AtomicU32, Ordering},
    Mutex,
};

use tauri::{Runtime, Window};

use windows::Win32::{
    Foundation::{COLORREF, HWND, LPARAM, LRESULT, RECT, TRUE, WPARAM},
    Graphics::Gdi::{
        CreateCompatibleDC, CreateDIBSection, CreateFontW, CreateSolidBrush, DeleteDC,
        DeleteObject, DrawTextW, Ellipse, GetDC, ReleaseDC, SelectObject, SetBkMode, SetTextColor,
        ANTIALIASED_QUALITY, BITMAPINFO, BITMAPINFOHEADER, BI_RGB, CLIP_DEFAULT_PRECIS,
        DEFAULT_CHARSET, DEFAULT_PITCH, DIB_RGB_COLORS, DT_NOPREFIX, DT_SINGLELINE, FF_SWISS,
        FW_BOLD, HBITMAP, HDC, OUT_TT_PRECIS, TRANSPARENT,
    },
    System::Com::{
        CoCreateInstance, CoInitializeEx, CLSCTX_INPROC_SERVER, COINIT_APARTMENTTHREADED,
    },
    UI::Shell::{DefSubclassProc, ITaskbarList3, SetWindowSubclass, TaskbarList},
    UI::WindowsAndMessaging::{
        CreateIconIndirect, DestroyIcon, RegisterWindowMessageW, HICON, ICONINFO,
    },
};

/// The text inside the badge circle; empty clears the overlay.
pub fn badge_text(unread: u32) -> String {
    match unread {
        0 => String::new(),
        n if n > 99 => "99+".to_string(),
        n => n.to_string(),
    }
}

/// #19a47f, the colour of the in-app badges, as 0x00BBGGRR.
const SEA: u32 = 0x007F_A419;

const SIZE: i32 = 32;

/// Centre of the circle the ellipse draws, in buffer pixels: the ellipse
/// spans (1, 1) to (SIZE - 2, SIZE - 2), so its centre is (SIZE - 1) / 2.
const CENTRE: f32 = (SIZE - 1) as f32 / 2.0;

/// The icon currently on the taskbar, so the previous one can be destroyed.
static SHOWN: Mutex<Option<isize>> = Mutex::new(None);

/// Puts (or clears) the overlay badge of the window on the taskbar button.
pub fn apply<R: Runtime>(window: &Window<R>, unread: u32, description: &str) {
    let Ok(hwnd) = window.hwnd() else {
        return;
    };
    if let Err(e) = unsafe { set_overlay(hwnd, unread, description) } {
        log::warn!("cannot update the taskbar badge: {e}");
    }
}

unsafe fn set_overlay(hwnd: HWND, unread: u32, description: &str) -> windows_core::Result<()> {
    // COM must be initialised on this thread; when it already is, this only
    // reports the existing apartment.
    let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
    let taskbar: ITaskbarList3 = CoCreateInstance(&TaskbarList, None, CLSCTX_INPROC_SERVER)?;
    // Required before any other method of the object.
    taskbar.HrInit()?;
    let icon = if unread == 0 {
        HICON::default()
    } else {
        build_icon(&badge_text(unread))?
    };
    let result = taskbar.SetOverlayIcon(hwnd, icon, &windows_core::HSTRING::from(description));
    let previous = SHOWN.lock().expect("badge lock").replace(icon.0 as isize);
    if let Some(previous) = previous.filter(|pointer| *pointer != 0) {
        let _ = DestroyIcon(HICON(previous as *mut std::ffi::c_void));
    }
    result
}

/// Id of the "TaskbarButtonCreated" message, 0 until it is registered.
static TASKBAR_BUTTON_CREATED: AtomicU32 = AtomicU32::new(0);

const SUBCLASS_ID: usize = 1;

/// Calls `on_button` whenever Windows creates a new taskbar button for the
/// window: when it is shown again after hiding in the tray, and when Explorer
/// restarts. The new button has no overlay, so the badge must be put back.
pub fn watch_taskbar_button<R: Runtime>(window: &Window<R>, on_button: impl Fn() + 'static) {
    let Ok(hwnd) = window.hwnd() else {
        return;
    };
    let message = unsafe { RegisterWindowMessageW(windows_core::w!("TaskbarButtonCreated")) };
    if message == 0 {
        log::warn!("cannot register the taskbar button message");
        return;
    }
    TASKBAR_BUTTON_CREATED.store(message, Ordering::Relaxed);
    // Lives as long as the window: the main window is never destroyed
    // before the application quits.
    let callback: Box<Box<dyn Fn()>> = Box::new(Box::new(on_button));
    let data = Box::into_raw(callback) as usize;
    if !unsafe { SetWindowSubclass(hwnd, Some(subclass_proc), SUBCLASS_ID, data) }.as_bool() {
        log::warn!("cannot watch the taskbar button");
        drop(unsafe { Box::from_raw(data as *mut Box<dyn Fn()>) });
    }
}

unsafe extern "system" fn subclass_proc(
    hwnd: HWND,
    message: u32,
    wparam: WPARAM,
    lparam: LPARAM,
    _id: usize,
    data: usize,
) -> LRESULT {
    let created = TASKBAR_BUTTON_CREATED.load(Ordering::Relaxed);
    if created != 0 && message == created {
        let on_button = &*(data as *const Box<dyn Fn()>);
        on_button();
    }
    DefSubclassProc(hwnd, message, wparam, lparam)
}

/// A memory DC with the two bitmaps of an icon: a top-down 32-bit colour
/// buffer (row 0 is the top row) and its 1-bit mask.
struct Canvas {
    screen: HDC,
    dc: HDC,
    color: HBITMAP,
    color_bits: *mut u8,
    mask: HBITMAP,
    mask_bits: *mut u8,
}

impl Canvas {
    unsafe fn new() -> windows_core::Result<Self> {
        let screen = GetDC(None);
        let mut canvas = Canvas {
            screen,
            dc: CreateCompatibleDC(Some(screen)),
            color: HBITMAP::default(),
            color_bits: std::ptr::null_mut(),
            mask: HBITMAP::default(),
            mask_bits: std::ptr::null_mut(),
        };
        (canvas.color, canvas.color_bits) = canvas.bitmap(32)?;
        (canvas.mask, canvas.mask_bits) = canvas.bitmap(1)?;
        Ok(canvas)
    }

    unsafe fn bitmap(&self, bits_per_pixel: u16) -> windows_core::Result<(HBITMAP, *mut u8)> {
        let info = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER {
                biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: SIZE,
                biHeight: -SIZE,
                biPlanes: 1,
                biBitCount: bits_per_pixel,
                biCompression: BI_RGB.0,
                ..Default::default()
            },
            ..Default::default()
        };
        let mut bits: *mut std::ffi::c_void = std::ptr::null_mut();
        let bitmap =
            CreateDIBSection(Some(self.screen), &info, DIB_RGB_COLORS, &mut bits, None, 0)?;
        Ok((bitmap, bits as *mut u8))
    }

    /// A pixel of the colour buffer, as blue, green, red, alpha.
    unsafe fn pixel(&self, row: i32, column: i32) -> (u8, u8, u8, u8) {
        let offset = ((row * SIZE + column) * 4) as usize;
        let raw = self.color_bits;
        (
            *raw.add(offset),
            *raw.add(offset + 1),
            *raw.add(offset + 2),
            *raw.add(offset + 3),
        )
    }
}

impl Drop for Canvas {
    fn drop(&mut self) {
        unsafe {
            let _ = DeleteDC(self.dc);
            let _ = ReleaseDC(None, self.screen);
            if !self.color.is_invalid() {
                let _ = DeleteObject(self.color.into());
            }
            if !self.mask.is_invalid() {
                let _ = DeleteObject(self.mask.into());
            }
        }
    }
}

/// Draws the badge and turns the pixels into an icon: a sea-green circle with
/// the count in bold white, transparent outside the circle.
unsafe fn build_icon(text: &str) -> windows_core::Result<HICON> {
    // The icon keeps its own copy of the bitmaps.
    draw(&Canvas::new()?, text)
}

/// Paints the circle and the text into the colour buffer. The text is drawn
/// top-left aligned at (dx, dy) so the caller can centre it by measuring the
/// ink instead of trusting DT_CENTER, which lands a few pixels off.
unsafe fn paint(canvas: &Canvas, text: &str, dx: i32, dy: i32) {
    let dc = canvas.dc;
    // Start from a fully transparent buffer.
    std::ptr::write_bytes(canvas.color_bits, 0, (SIZE * SIZE * 4) as usize);

    let old_bitmap = SelectObject(dc, canvas.color.into());

    let brush = CreateSolidBrush(COLORREF(SEA));
    let old_brush = SelectObject(dc, brush.into());
    let _ = Ellipse(dc, 1, 1, SIZE - 2, SIZE - 2);
    SelectObject(dc, old_brush);
    let _ = DeleteObject(brush.into());

    // Shorter counts get a larger face so the number stays legible on the
    // taskbar; "99+" needs a smaller one to fit inside the circle.
    let height = match text.chars().count() {
        1 => -20,
        2 => -17,
        _ => -14,
    };
    let font = CreateFontW(
        height,
        0,
        0,
        0,
        FW_BOLD.0 as i32,
        0,
        0,
        0,
        DEFAULT_CHARSET,
        OUT_TT_PRECIS,
        CLIP_DEFAULT_PRECIS,
        ANTIALIASED_QUALITY,
        DEFAULT_PITCH.0 as u32 | FF_SWISS.0 as u32,
        windows_core::w!("Segoe UI"),
    );
    let old_font = SelectObject(dc, font.into());
    SetBkMode(dc, TRANSPARENT);
    SetTextColor(dc, COLORREF(0x00FF_FFFF));
    let mut label: Vec<u16> = text.encode_utf16().collect();
    let mut bounds = RECT {
        left: dx,
        top: dy,
        right: dx + SIZE * 2,
        bottom: dy + SIZE * 2,
    };
    DrawTextW(
        dc,
        label.as_mut_slice(),
        &mut bounds,
        DT_SINGLELINE | DT_NOPREFIX,
    );
    SelectObject(dc, old_font);
    let _ = DeleteObject(font.into());
    SelectObject(dc, old_bitmap);
}

/// Centre of the text ink — every pixel that carries colour and is not the
/// green circle — in the colour buffer, as fractional coordinates.
unsafe fn ink_center(canvas: &Canvas) -> (f32, f32) {
    let mut min = (i32::MAX, i32::MAX);
    let mut max = (0i32, 0i32);
    for row in 0..SIZE {
        for column in 0..SIZE {
            let (b, g, r, _) = canvas.pixel(row, column);
            // GDI leaves the alpha channel at the cleared value when it paints
            // into this DIB, so the ink is recognised by colour alone.
            let green = (g as i32) > (r as i32) + 24 && (g as i32) > (b as i32) + 24;
            if (r != 0 || g != 0 || b != 0) && !green {
                min = (min.0.min(column), min.1.min(row));
                max = (max.0.max(column), max.1.max(row));
            }
        }
    }
    ((min.0 + max.0) as f32 / 2.0, (min.1 + max.1) as f32 / 2.0)
}

/// Renders the circle and the centred count into the canvas and builds the
/// icon.
unsafe fn draw(canvas: &Canvas, text: &str) -> windows_core::Result<HICON> {
    // Centre by measurement: paint once at the origin, find where the ink
    // really landed, then paint again shifted so the ink sits at the centre of
    // the circle. Two passes because the shift is only known after drawing.
    paint(canvas, text, 0, 0);
    let (ink_x, ink_y) = ink_center(canvas);
    let dx = (CENTRE - ink_x).round() as i32;
    let dy = (CENTRE - ink_y).round() as i32;
    paint(canvas, text, dx, dy);

    // GDI leaves the alpha channel untouched and the taskbar renders it:
    // every drawn pixel becomes fully opaque. The icon mask is 1 bit per
    // pixel and 1 means "show through"; the leftmost pixel of a byte is its
    // most significant bit.
    let pixels = canvas.color_bits;
    let mask_pixels = canvas.mask_bits;
    std::ptr::write_bytes(mask_pixels, 0xFF, ((SIZE * SIZE) / 8) as usize);
    for row in 0..SIZE {
        for column in 0..SIZE {
            let offset = ((row * SIZE + column) * 4) as usize;
            let drawn = *pixels.add(offset) != 0
                || *pixels.add(offset + 1) != 0
                || *pixels.add(offset + 2) != 0;
            if drawn {
                *pixels.add(offset + 3) = 0xFF;
                let byte = (row * (SIZE / 8) + column / 8) as usize;
                *mask_pixels.add(byte) &= !(1u8 << (7 - (column % 8)));
            }
        }
    }

    let info = ICONINFO {
        fIcon: TRUE,
        xHotspot: 0,
        yHotspot: 0,
        hbmMask: canvas.mask,
        hbmColor: canvas.color,
    };
    CreateIconIndirect(&info)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn formats_the_badge_text() {
        assert_eq!(badge_text(0), "");
        assert_eq!(badge_text(1), "1");
        assert_eq!(badge_text(42), "42");
        assert_eq!(badge_text(99), "99");
        assert_eq!(badge_text(100), "99+");
        assert_eq!(badge_text(5000), "99+");
    }

    /// Draws the badge for `text` into a canvas, as the taskbar gets it.
    fn drawn(text: &str) -> Canvas {
        unsafe {
            let canvas = Canvas::new().unwrap();
            let _ = DestroyIcon(draw(&canvas, text).unwrap());
            canvas
        }
    }

    #[test]
    fn the_count_is_centred_in_the_circle() {
        // A pixel grid cannot place an odd-width glyph exactly on the half-pixel
        // centre, so allow one pixel of slack.
        for text in ["1", "2", "8", "11", "42", "99", "99+"] {
            let (cx, cy) = unsafe { ink_center(&drawn(text)) };
            assert!(
                (cx - CENTRE).abs() <= 1.0 && (cy - CENTRE).abs() <= 1.0,
                "text {text:?} ink centre ({cx},{cy}) is off the circle centre ({CENTRE},{CENTRE})"
            );
        }
    }

    #[test]
    fn the_badge_is_opaque_and_coloured() {
        let canvas = drawn("42");
        let pixel = |row: i32, column: i32| unsafe { canvas.pixel(row, column) };
        let bit = |row: i32, column: i32| unsafe {
            let byte = *canvas
                .mask_bits
                .add(((row * (SIZE / 8)) + column / 8) as usize);
            (byte >> (7 - (column % 8))) & 1
        };

        assert_eq!(pixel(0, 0), (0, 0, 0, 0), "corner stays transparent");
        assert_eq!(bit(0, 0), 1, "corner shows through");

        let (blue, green, red, alpha) = pixel(10, 16);
        assert!((red as i32 - 0x19).abs() <= 8, "circle red: {red}");
        assert!((green as i32 - 0xA4).abs() <= 8, "circle green: {green}");
        assert!((blue as i32 - 0x7F).abs() <= 8, "circle blue: {blue}");
        assert_eq!(alpha, 255, "circle alpha");
        assert_eq!(bit(10, 16), 0, "circle is opaque");

        for row in 5..27 {
            for column in 5..27 {
                let (dr, dc) = (row - 16, column - 16);
                if dr * dr + dc * dc < 144 {
                    assert_eq!(
                        bit(row, column),
                        0,
                        "hole inside the circle at {row},{column}"
                    );
                }
            }
        }

        let white = (8..24)
            .flat_map(|row| (4..28).map(move |column| (row, column)))
            .filter(|&(row, column)| {
                let (blue, green, red, alpha) = pixel(row, column);
                red > 192 && green > 192 && blue > 192 && alpha == 255
            })
            .count();
        assert!(white > 10, "white text pixels: {white}");
    }
}
