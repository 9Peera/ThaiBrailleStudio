//! Sending braille to embossers: the print queues of the computer, a job sent unchanged (BRF with the
//! embosser's commands, Windows "RAW" or CUPS "-o raw"), and pages of dots drawn through a printer driver
//! (ViewPlus, high-resolution graphics on Index): each dot a black circle of 1.5 mm, the driver embosses black.

use tbs::tactile;

/// Diameter of a drawn dot (mm).
pub const DOT_DIAMETER_MM: f64 = 1.5;

/// The print queues.
pub fn printers() -> Vec<String> { imp::printers() }

/// Sends `data` unchanged to a print queue, `times` times (copies the embosser cannot count itself).
pub fn send_raw(printer: &str, document: &str, data: &[u8], times: usize) -> Result<(), String> {
    if printer.trim().is_empty() { return Err("ยังไม่ได้เลือกเครื่องพิมพ์".into()); }
    for _ in 0..times.max(1) { imp::send_raw(printer, document, data)?; }
    Ok(())
}

/// Draws pages of dots through the printer's driver.
pub fn draw(printer: &str, document: &str, pages: &[tactile::Page]) -> Result<(), String> {
    if printer.trim().is_empty() { return Err("ยังไม่ได้เลือกเครื่องพิมพ์".into()); }
    imp::draw(printer, document, pages)
}

/// Braille pages (cells) as pages of dots at standard braille spacing on paper of `w` × `h` mm, the text
/// area's top-left corner at (`left`, `top`) mm (for embossers printed through their driver).
pub fn braille_dot_pages(pages: &[Vec<String>], w: f64, h: f64, left: f64, top: f64) -> Vec<tactile::Page> {
    braille_dot_pages_sized(pages, w, h, left, top, Default::default())
}

/// As `braille_dot_pages`, at a size of braille.
pub fn braille_dot_pages_sized(pages: &[Vec<String>], w: f64, h: f64, left: f64, top: f64, size: tbs::paper::Geometry) -> Vec<tactile::Page> {
    pages.iter().map(|p| {
        let mut page = tactile::Page::new(w, h, 2.0);
        page.braille = size;
        page.margin_mm = 0.0;
        let mut y = top;
        for line in p { y = page.add_braille(line, left, y); }
        page
    }).collect()
}

#[cfg(windows)]
mod imp {
    use tbs::tactile;
    use windows::core::{HSTRING, PCWSTR, PWSTR};
    use windows::Win32::Foundation::HANDLE;
    use windows::Win32::Foundation::COLORREF;
    use windows::Win32::Graphics::Gdi::{CreateDCW, CreateSolidBrush, DeleteDC, DeleteObject, Ellipse, GetDeviceCaps, GetStockObject, SelectObject, BLACK_BRUSH, HDC, HGDIOBJ, LOGPIXELSX, LOGPIXELSY, NULL_PEN, PHYSICALOFFSETX, PHYSICALOFFSETY};
    use windows::Win32::Graphics::Printing::{ClosePrinter, EndDocPrinter, EndPagePrinter, EnumPrintersW, OpenPrinterW, StartDocPrinterW, StartPagePrinter, WritePrinter, DOC_INFO_1W, PRINTER_ENUM_CONNECTIONS, PRINTER_ENUM_LOCAL, PRINTER_HANDLE, PRINTER_INFO_4W};
    use windows::Win32::Storage::Xps::{EndDoc, EndPage, StartDocW, StartPage, DOCINFOW};

    pub fn printers() -> Vec<String> {
        let flags = PRINTER_ENUM_LOCAL | PRINTER_ENUM_CONNECTIONS;
        let (mut needed, mut count) = (0u32, 0u32);
        unsafe {
            let _ = EnumPrintersW(flags, PCWSTR::null(), 4, None, &mut needed, &mut count);
            if needed == 0 { return vec![]; }
            let mut buf = vec![0u8; needed as usize];
            if EnumPrintersW(flags, PCWSTR::null(), 4, Some(&mut buf), &mut needed, &mut count).is_err() { return vec![]; }
            let infos = std::slice::from_raw_parts(buf.as_ptr() as *const PRINTER_INFO_4W, count as usize);
            infos.iter().filter_map(|i| i.pPrinterName.to_string().ok()).collect()
        }
    }

    pub fn send_raw(printer: &str, document: &str, data: &[u8]) -> Result<(), String> {
        let name = HSTRING::from(printer);
        let mut h = PRINTER_HANDLE::default();
        unsafe {
            OpenPrinterW(&name, &mut h, None).map_err(|e| format!("เปิดเครื่องพิมพ์ {printer} ไม่ได้: {}", e.message()))?;
            let mut doc: Vec<u16> = document.encode_utf16().chain(Some(0)).collect();
            let mut raw: Vec<u16> = "RAW".encode_utf16().chain(Some(0)).collect();
            let info = DOC_INFO_1W { pDocName: PWSTR(doc.as_mut_ptr()), pOutputFile: PWSTR::null(), pDatatype: PWSTR(raw.as_mut_ptr()) };
            let r = (|| -> Result<(), String> {
                if StartDocPrinterW(h, 1, &info as *const DOC_INFO_1W as *const _) == 0 { return Err("เริ่มงานพิมพ์ไม่ได้".into()); }
                let mut ok = StartPagePrinter(h).as_bool();
                let mut written = 0u32;
                if ok { ok = WritePrinter(h, data.as_ptr() as *const _, data.len() as u32, &mut written).as_bool() && written as usize == data.len(); }
                let _ = EndPagePrinter(h);
                let _ = EndDocPrinter(h);
                if ok { Ok(()) } else { Err("ส่งข้อมูลไปเครื่องพิมพ์ไม่ครบ".into()) }
            })();
            let _ = ClosePrinter(h);
            r
        }
    }

    pub fn draw(printer: &str, document: &str, pages: &[tactile::Page]) -> Result<(), String> {
        let name = HSTRING::from(printer);
        unsafe {
            let hdc: HDC = CreateDCW(PCWSTR::null(), &name, PCWSTR::null(), None);
            if hdc.is_invalid() { return Err(format!("เปิดไดรเวอร์ของ {printer} ไม่ได้")); }
            let doc = HSTRING::from(document);
            let info = DOCINFOW { cbSize: std::mem::size_of::<DOCINFOW>() as i32, lpszDocName: PCWSTR(doc.as_ptr()), ..Default::default() };
            let r = (|| -> Result<(), String> {
                if StartDocW(hdc, &info) <= 0 { return Err("เริ่มงานพิมพ์ไม่ได้".into()); }
                let (dx, dy) = (GetDeviceCaps(Some(hdc), LOGPIXELSX) as f64 / 25.4, GetDeviceCaps(Some(hdc), LOGPIXELSY) as f64 / 25.4);
                let (ox, oy) = (GetDeviceCaps(Some(hdc), PHYSICALOFFSETX) as f64, GetDeviceCaps(Some(hdc), PHYSICALOFFSETY) as f64);
                SelectObject(hdc, GetStockObject(NULL_PEN));
                let black = GetStockObject(BLACK_BRUSH);
                for p in pages {
                    if StartPage(hdc) <= 0 { return Err("เริ่มหน้าไม่ได้".into()); }
                    // braille dots black at the braille size; graphic dots in the page's grey (their height on
                    // embossers that emboss shades as heights)
                    let s = p.shade as u32;
                    let grey: HGDIOBJ = if s == 0 { black } else { CreateSolidBrush(COLORREF(s | (s << 8) | (s << 16))).into() };
                    for braille in [true, false] {
                        SelectObject(hdc, if braille { black } else { grey });
                        let r = if braille { p.braille.diameter } else { super::DOT_DIAMETER_MM } / 2.0;
                        for d in p.dots.iter().filter(|d| d.braille == braille) {
                            let (x, y) = (d.x * dx - ox, d.y * dy - oy);
                            let _ = Ellipse(hdc, (x - r * dx) as i32, (y - r * dy) as i32, (x + r * dx) as i32, (y + r * dy) as i32);
                        }
                    }
                    SelectObject(hdc, black);
                    if s != 0 { let _ = DeleteObject(grey); }
                    if EndPage(hdc) <= 0 { return Err("จบหน้าไม่ได้".into()); }
                }
                if EndDoc(hdc) <= 0 { return Err("จบงานพิมพ์ไม่ได้".into()); }
                Ok(())
            })();
            let _ = DeleteDC(hdc);
            let _ = HANDLE::default();
            r
        }
    }
}

#[cfg(not(windows))]
mod imp {
    use std::io::Write;
    use std::process::{Command, Stdio};
    use tbs::tactile;

    /// CUPS queues (`lpstat -e`).
    pub fn printers() -> Vec<String> {
        Command::new("lpstat").arg("-e").output().ok()
            .map(|o| String::from_utf8_lossy(&o.stdout).lines().map(|l| l.trim().to_string()).filter(|l| !l.is_empty()).collect())
            .unwrap_or_default()
    }

    pub fn send_raw(printer: &str, document: &str, data: &[u8]) -> Result<(), String> {
        let mut child = Command::new("lp").args(["-d", printer, "-o", "raw", "-t", document]).stdin(Stdio::piped()).stdout(Stdio::null()).spawn()
            .map_err(|e| format!("เรียก lp ไม่ได้: {e}"))?;
        child.stdin.take().unwrap().write_all(data).map_err(|e| e.to_string())?;
        let s = child.wait().map_err(|e| e.to_string())?;
        if s.success() { Ok(()) } else { Err(format!("lp จบด้วยรหัส {s}")) }
    }

    pub fn draw(_printer: &str, _document: &str, _pages: &[tactile::Page]) -> Result<(), String> {
        Err("การพิมพ์จุดผ่านไดรเวอร์ใช้ได้ใน Windows".into())
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn braille_as_dots() {
        // ⠁⠃: dot 1, then dots 1 2 one cell (6.2 mm) to the right
        let pages = super::braille_dot_pages(&[vec!["\u{2801}\u{2803}".into()]], 210.0, 297.0, 10.0, 10.0);
        let d = &pages[0].dots;
        assert_eq!(d.len(), 3);
        assert!((d[1].x - 16.2).abs() < 1e-9 && (d[2].y - 12.5).abs() < 1e-9);
        let j = super::braille_dot_pages_sized(&[vec!["\u{2801}\u{2803}".into()]], 210.0, 297.0, 10.0, 10.0, tbs::paper::DotSize::Jumbo.geometry());
        let d = &j[0].dots;
        assert!((d[1].x - 17.9).abs() < 1e-9 && (d[2].y - 13.2).abs() < 1e-9);
    }
}
