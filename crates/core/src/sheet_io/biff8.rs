//! Vorbild: SheetJS (xlsx), BIFF8-Schreiber `write_biff8_buf`, `write_biff8_global`,
//! `write_ws_biff8`, `write_ws_biff8_cell` und die zugehoerigen Satz-Schreiber
//! (wird im Original von `saveSheetJSBook` mit `bookType: 'biff8'` benutzt).
//!
//! Wie bei SheetJS werden nur Werte geschrieben (keine Formeln), Fehlerzellen werden
//! leer, Texte als Label (hoechstens 255 Zeichen), Zahlenformate als XF/FORMAT.

use super::sheetjs::OutSheet;
use std::io::Write;

/// Standard-Zahlenformate von SheetJS (`table_fmt`).
const TABLE_FMT: [(u32, &str); 30] = [
    (0, "General"),
    (1, "0"),
    (2, "0.00"),
    (3, "#,##0"),
    (4, "#,##0.00"),
    (9, "0%"),
    (10, "0.00%"),
    (11, "0.00E+00"),
    (12, "# ?/?"),
    (13, "# ??/??"),
    (14, "m/d/yy"),
    (15, "d-mmm-yy"),
    (16, "d-mmm"),
    (17, "mmm-yy"),
    (18, "h:mm AM/PM"),
    (19, "h:mm:ss AM/PM"),
    (20, "h:mm"),
    (21, "h:mm:ss"),
    (22, "m/d/yy h:mm"),
    (37, "#,##0 ;(#,##0)"),
    (38, "#,##0 ;[Red](#,##0)"),
    (39, "#,##0.00;(#,##0.00)"),
    (40, "#,##0.00;[Red](#,##0.00)"),
    (45, "mm:ss"),
    (46, "[h]:mm:ss"),
    (47, "mmss.0"),
    (48, "##0.0E+0"),
    (49, "@"),
    (56, "\"上午/下午 \"hh\"時\"mm\"分\"ss\"秒 \""),
    (65535, "General"),
];

struct Opts {
    ssf: std::collections::BTreeMap<u32, String>,
    /// numFmtId je Zell-XF
    cell_xfs: Vec<u32>,
}

impl Opts {
    fn rev(&self, z: &str) -> Option<u32> {
        // evert_num: bei doppelten Eintraegen gewinnt der letzte; "General" → 0
        if z == "General" {
            return Some(0);
        }
        self.ssf.iter().filter(|(_, v)| v.as_str() == z).map(|(k, _)| *k).last()
    }
    /// `get_cell_style`
    fn cell_style(&mut self, z: Option<&str>) -> usize {
        let zs = z.unwrap_or("General");
        let mut id = self.rev(zs);
        if id.is_none() {
            for i in 0x3c..0x188 {
                if !self.ssf.contains_key(&i) {
                    self.ssf.insert(i, zs.to_string());
                    id = Some(i);
                    break;
                }
            }
        }
        let id = id.unwrap_or(0);
        if let Some(p) = self.cell_xfs.iter().position(|x| *x == id) {
            return p;
        }
        self.cell_xfs.push(id);
        self.cell_xfs.len() - 1
    }
}

fn utf16(s: &str) -> Vec<u16> {
    s.encode_utf16().collect()
}

fn rec(out: &mut Vec<u8>, t: u16, payload: &[u8]) {
    out.extend_from_slice(&t.to_le_bytes());
    out.extend_from_slice(&(payload.len() as u16).to_le_bytes());
    out.extend_from_slice(payload);
}

fn u16b(v: u16) -> Vec<u8> {
    v.to_le_bytes().to_vec()
}

fn push16(o: &mut Vec<u8>, v: u16) {
    o.extend_from_slice(&v.to_le_bytes());
}
fn push32(o: &mut Vec<u8>, v: u32) {
    o.extend_from_slice(&v.to_le_bytes());
}
fn push_str16(o: &mut Vec<u8>, s: &[u16]) {
    for c in s {
        push16(o, *c);
    }
}

fn bof(t: u16) -> Vec<u8> {
    let mut o = Vec::new();
    for v in [0x0600u16, t, 0x7262, 0x07CD, 0xC009, 0x0001, 0x0706, 0x0000] {
        push16(&mut o, v);
    }
    o
}

fn xf(num_fmt_id: u32, style: bool) -> Vec<u8> {
    let mut o = Vec::new();
    push16(&mut o, 0);
    push16(&mut o, num_fmt_id as u16);
    push16(&mut o, if style { 0xFFF4 } else { 0 });
    push32(&mut o, 0);
    push32(&mut o, 0);
    push32(&mut o, 0);
    push16(&mut o, 0);
    o
}

fn xls_cell(r: i64, c: i64, ixfe: usize) -> Vec<u8> {
    let mut o = Vec::new();
    push16(&mut o, r as u16);
    push16(&mut o, c as u16);
    push16(&mut o, ixfe as u16);
    o
}


/// `write_ws_biff8`
fn write_ws(ws: &OutSheet, opts: &mut Opts) -> Vec<u8> {
    let mut b = Vec::new();
    let (mut er, mut ec) = (ws.max_r, ws.max_c);
    if ec > 0xFF || er >= 65536 {
        ec = ec.min(0xFF);
        // wie im Original (Zeilenende aus der Spaltengrenze)
        er = ec.min(65535);
    }
    rec(&mut b, 0x0809, &bof(0x10));
    rec(&mut b, 0x000d, &u16b(1));
    rec(&mut b, 0x000c, &u16b(100));
    rec(&mut b, 0x000f, &u16b(1));
    rec(&mut b, 0x0011, &u16b(0));
    rec(&mut b, 0x0010, &0.001f64.to_le_bytes());
    rec(&mut b, 0x005f, &u16b(1));
    rec(&mut b, 0x002a, &u16b(0));
    rec(&mut b, 0x002b, &u16b(0));
    rec(&mut b, 0x0082, &u16b(1));
    rec(&mut b, 0x0080, &[0, 0, 0, 0, 0, 0, 0, 0]);
    rec(&mut b, 0x0083, &u16b(0));
    rec(&mut b, 0x0084, &u16b(0));
    // Spaltenbreiten (ColInfo)
    let mut cnt = 0;
    for (c, w) in &ws.cols {
        cnt += 1;
        if cnt > 256 || *c < 0 {
            break;
        }
        // ABWEICHUNG (ab 1.0.5): Zeichenbreite 7 px wie beim Lesen und bei xlsx (SheetJS: 6 px,
        // Spalten wurden in Excel breiter als in Entropy und wuchsen bei jedem Speichern)
        let width = ((w - 5.0) / 7.0 * 256.0).round().max(0.0) / 256.0;
        let mut o = Vec::new();
        push16(&mut o, *c as u16);
        push16(&mut o, *c as u16);
        push16(&mut o, ((width * 256.0) as i64 & 0xFFFF) as u16);
        push16(&mut o, 0);
        o.push(0);
        o.push(0);
        push16(&mut o, 0);
        rec(&mut b, 0x007d, &o);
    }
    // Dimensions
    let mut o = Vec::new();
    push32(&mut o, 0);
    push32(&mut o, (er + 1) as u32);
    push16(&mut o, 0);
    push16(&mut o, (ec + 1) as u16);
    push16(&mut o, 0);
    rec(&mut b, 0x0200, &o);
    for r in 0..=er {
        for c in 0..=ec {
            let Some(cell) = ws.cells.get(&(r, c)) else { continue };
            let os = 16 + opts.cell_style(cell.z.as_deref());
            match cell.t {
                'n' => {
                    let mut o = xls_cell(r, c, os);
                    o.extend_from_slice(&cell.n.to_le_bytes());
                    rec(&mut b, 0x0203, &o);
                }
                'b' => {
                    let mut o = xls_cell(r, c, os);
                    o.push(cell.b as u8);
                    o.push(0);
                    rec(&mut b, 0x0205, &o);
                }
                // Fehler: v ist leer → Blank
                'e' => rec(&mut b, 0x0201, &xls_cell(r, c, os)),
                _ => {
                    let s: Vec<u16> = utf16(&cell.s).into_iter().take(255).collect();
                    let mut o = xls_cell(r, c, os);
                    push16(&mut o, s.len() as u16);
                    o.push(1);
                    push_str16(&mut o, &s);
                    rec(&mut b, 0x0204, &o);
                }
            }
        }
    }
    // Window2
    let mut o = Vec::new();
    push16(&mut o, 0x6b6);
    push32(&mut o, 0);
    push32(&mut o, 64);
    push32(&mut o, 0);
    push32(&mut o, 0);
    rec(&mut b, 0x023e, &o);
    if !ws.merges.is_empty() {
        let mut o = Vec::new();
        push16(&mut o, ws.merges.len() as u16);
        for m in &ws.merges {
            push16(&mut o, m.r1 as u16);
            push16(&mut o, m.r2 as u16);
            push16(&mut o, m.c1 as u16);
            push16(&mut o, m.c2 as u16);
        }
        rec(&mut b, 0x00e5, &o);
    }
    // CodeName
    let name = utf16(&ws.name);
    let mut o = Vec::new();
    push16(&mut o, name.len() as u16);
    o.push(1);
    push_str16(&mut o, &name);
    rec(&mut b, 0x01ba, &o);
    // FeatHdr / Feat
    let mut o = Vec::new();
    push32(&mut o, 0x867);
    push32(&mut o, 0);
    push32(&mut o, 0);
    push16(&mut o, 3);
    o.push(1);
    push32(&mut o, 0);
    rec(&mut b, 0x0867, &o);
    let mut o = Vec::new();
    push32(&mut o, 0x868);
    push32(&mut o, 0);
    push32(&mut o, 0);
    push16(&mut o, 3);
    o.push(0);
    push32(&mut o, 0);
    push16(&mut o, 1);
    push32(&mut o, 4);
    push16(&mut o, 0);
    push16(&mut o, 0);
    push16(&mut o, er as u16);
    push16(&mut o, 0);
    push16(&mut o, ec as u16);
    push32(&mut o, 4);
    rec(&mut b, 0x0868, &o);
    rec(&mut b, 0x000a, &[]);
    b
}

/// `write_biff8_global`
fn write_global(names: &[String], bufs: &[Vec<u8>], opts: &Opts) -> Vec<u8> {
    let mut a = Vec::new();
    rec(&mut a, 0x0809, &bof(0x05));
    rec(&mut a, 0x00e1, &u16b(0x04b0));
    rec(&mut a, 0x00c1, &[0, 0]);
    rec(&mut a, 0x00e2, &[]);
    // WriteAccess
    let mut o = vec![0u8; 112];
    o[0..2].copy_from_slice(&7u16.to_le_bytes());
    o[2] = 0;
    o[3..7].copy_from_slice(&0x33336853u32.to_le_bytes());
    o[7..11].copy_from_slice(&0x00534A74u32.to_le_bytes());
    rec(&mut a, 0x005c, &o);
    rec(&mut a, 0x0042, &u16b(0x04b0));
    rec(&mut a, 0x0161, &u16b(0));
    rec(&mut a, 0x01c0, &[]);
    let mut o = Vec::new();
    for i in 0..names.len() {
        push16(&mut o, (i + 1) as u16);
    }
    rec(&mut a, 0x013d, &o);
    rec(&mut a, 0x009c, &u16b(0x11));
    rec(&mut a, 0x0019, &u16b(0));
    rec(&mut a, 0x0012, &u16b(0));
    rec(&mut a, 0x0013, &u16b(0));
    rec(&mut a, 0x01af, &u16b(0));
    rec(&mut a, 0x01bc, &u16b(0));
    let mut o = Vec::new();
    for v in [0u16, 0, 0x7260, 0x44c0, 0x38, 0, 0, 1, 0x01f4] {
        push16(&mut o, v);
    }
    rec(&mut a, 0x003d, &o);
    rec(&mut a, 0x0040, &u16b(0));
    rec(&mut a, 0x008d, &u16b(0));
    rec(&mut a, 0x0022, &u16b(0));
    rec(&mut a, 0x000e, &u16b(1));
    rec(&mut a, 0x01b7, &u16b(0));
    rec(&mut a, 0x00DA, &u16b(0));
    // Font (Arial 12)
    let name = utf16("Arial");
    let mut o = Vec::new();
    push16(&mut o, 12 * 20);
    push32(&mut o, 0);
    push16(&mut o, 400);
    push32(&mut o, 0);
    push16(&mut o, 0);
    o.push(name.len() as u8);
    o.push(1);
    push_str16(&mut o, &name);
    rec(&mut a, 0x0031, &o);
    // Formate
    for (lo, hi) in [(5u32, 8u32), (23, 26), (41, 44), (50, 392)] {
        for i in lo..=hi {
            if let Some(f) = opts.ssf.get(&i) {
                let s = utf16(f);
                let mut o = Vec::new();
                push16(&mut o, i as u16);
                push16(&mut o, s.len() as u16);
                o.push(1);
                push_str16(&mut o, &s);
                rec(&mut a, 0x041E, &o);
            }
        }
    }
    // XF
    for _ in 0..16 {
        rec(&mut a, 0x00e0, &xf(0, true));
    }
    for id in &opts.cell_xfs {
        rec(&mut a, 0x00e0, &xf(*id, false));
    }
    rec(&mut a, 0x0160, &u16b(0));

    let mut c = Vec::new();
    rec(&mut c, 0x008C, &[1, 0, 1, 0]);
    rec(&mut c, 0x000A, &[]);

    let blen: usize = names.iter().map(|n| 12 + 2 * n.encode_utf16().count()).sum();
    let mut start = a.len() + blen + c.len();
    let mut bs = Vec::new();
    for (j, n) in names.iter().enumerate() {
        let s = utf16(n);
        let mut o = Vec::new();
        push32(&mut o, start as u32);
        o.push(0);
        o.push(0);
        o.push(s.len() as u8);
        o.push(1);
        push_str16(&mut o, &s);
        rec(&mut bs, 0x0085, &o);
        start += bufs[j].len();
    }
    let mut out = a;
    out.extend(bs);
    out.extend(c);
    out
}

/// `write_biff8_buf` und Ablage im Verbunddokument (Strom "Workbook").
pub(crate) fn write_xls(sheets: &[OutSheet]) -> Result<Vec<u8>, String> {
    let mut opts = Opts { ssf: TABLE_FMT.iter().map(|(k, v)| (*k, v.to_string())).collect(), cell_xfs: vec![] };
    opts.cell_style(None);
    let bufs: Vec<Vec<u8>> = sheets.iter().map(|ws| write_ws(ws, &mut opts)).collect();
    let names: Vec<String> = sheets.iter().map(|s| s.name.clone()).collect();
    let mut stream = write_global(&names, &bufs, &opts);
    for b in &bufs {
        stream.extend_from_slice(b);
    }
    let cur = std::io::Cursor::new(Vec::new());
    let mut comp = cfb::CompoundFile::create(cur).map_err(|e| format!("xls: {e}"))?;
    {
        let mut s = comp.create_stream("/Workbook").map_err(|e| format!("xls: {e}"))?;
        s.write_all(&stream).map_err(|e| format!("xls: {e}"))?;
    }
    comp.flush().map_err(|e| format!("xls: {e}"))?;
    Ok(comp.into_inner().into_inner())
}
