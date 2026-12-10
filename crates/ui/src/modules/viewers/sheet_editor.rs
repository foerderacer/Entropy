//! Vorbild: src/modules/viewers/sheet-editor.js
//!
//! Tabellen-Editor: Raster mit Bearbeitungsleiste, Formeln, Formatierung,
//! Blaettern, Sortieren, Filter und Suchen/Ersetzen.
//!
//! Aufbau: Ueber den gezeichneten Ebenen liegt ein durchsichtiges Scroll-
//! Element. Es liefert die Scrollbalken und nimmt alle Mausereignisse an;
//! die getroffene Zelle wird aus den Koordinaten berechnet. Gezeichnet werden
//! nur die sichtbaren Zellen, getrennt nach fixierten und scrollenden Bereichen.
//!
//! Datenmodell: `entropy_core::sheet_model`, Formeln: `entropy_core::formula`
//! (mit den formulajs-Funktionen), Stile: `entropy_core::sheet_style`.
//! Reine Hilfen (Geometrie, Navigation, Suchen): `entropy_core::sheet_editor_logic`.
use crate::dom::{self, el, get, on, Listener};
use crate::modules::popup_menu::{show_menu, show_menu_at, MenuItem};
use entropy_core::formula::{self, Ast, Ctx, FormulaError, Value, ERR};
use entropy_core::sheet_editor_logic::{self as logic, Rect, HEAD_H, HEAD_W, UNDO_MAX};
use entropy_core::sheet_model::{self as model, BorderSide, Cell, CellValue, Sheet, Workbook};
use entropy_core::sheet_style::{self as style, BorderMode};
use std::cell::{Cell as StdCell, RefCell};
use std::collections::{HashMap, HashSet};
use std::rc::{Rc, Weak};
use wasm_bindgen::prelude::*;
use wasm_bindgen::JsCast;
use web_sys::{
    ClipboardEvent, Event, HtmlElement, HtmlInputElement, HtmlOptionElement, HtmlSelectElement, KeyboardEvent, MouseEvent,
};

// ---------------------------------------------------------------- Modell-Zugriff

fn cell_at(sheet: &Sheet, r: i64, c: i64) -> Option<&Cell> {
    if r < 0 || c < 0 {
        return None;
    }
    sheet.cells.get(&model::key(r, c))
}

/// Alle belegten Zellen als (Zeile, Spalte).
fn cell_keys(sheet: &Sheet) -> Vec<(i64, i64)> {
    sheet.cells.keys().filter_map(|k| parse_key(k)).collect()
}

fn parse_key(k: &str) -> Option<(i64, i64)> {
    let (a, b) = k.split_once(',')?;
    Some((a.parse().ok()?, b.parse().ok()?))
}

fn to_rect(r: &model::Range) -> Rect {
    Rect::new(r.r1, r.c1, r.r2, r.c2)
}
fn to_range(r: Rect) -> model::Range {
    model::Range { r1: r.r1, c1: r.c1, r2: r.r2, c2: r.c2 }
}

fn used(sheet: &Sheet) -> (i64, i64) {
    let b = model::used_bounds(sheet);
    (b.rows, b.cols)
}

fn confirm(msg: &str) -> bool {
    dom::window().confirm_with_message(msg).unwrap_or(false)
}

// ---------------------------------------------------------------- Typen

/// Rueckmeldungen an die Viewer-Huelle (JS: `hooks = { onDirty, onSave }`).
#[derive(Default, Clone)]
pub struct SheetEditorHooks {
    pub on_dirty: Option<Rc<dyn Fn()>>,
    pub on_save: Option<Rc<dyn Fn()>>,
}

/// Laufende Bearbeitung (JS: `this.editing`).
#[derive(Clone)]
struct Editing {
    r: i64,
    c: i64,
    /// "enter" (Eingabe ersetzt den Inhalt) | "edit"
    mode: &'static str,
    /// "cell" | "bar"
    source: &'static str,
}

/// Interne Zwischenablage (JS: `this.clip` = copyRange(...) + text + cut).
#[derive(Clone)]
struct Clip {
    data: model::Clip,
    text: String,
    cut: Option<(usize, Rect)>,
}

/// Geometrie (JS: colX, rowY, nRows, nCols, fw, fh).
#[derive(Default)]
struct Geo {
    col_x: Vec<f64>,
    row_y: Vec<f64>,
    n_rows: usize,
    n_cols: usize,
    fw: f64,
    fh: f64,
}

const LAYERS: [&str; 8] = ["main", "top", "left", "corner", "colHead", "colHeadF", "rowHead", "rowHeadF"];

struct Els {
    root: HtmlElement,
    bold_btn: HtmlElement,
    italic_btn: HtmlElement,
    font_sel: HtmlSelectElement,
    size_sel: HtmlSelectElement,
    fmt_sel: HtmlSelectElement,
    name_box: HtmlInputElement,
    formula_input: HtmlInputElement,
    search_bar: HtmlElement,
    find_input: HtmlInputElement,
    replace_input: HtmlInputElement,
    search_info: HtmlElement,
    wrap: HtmlElement,
    /// (clip, inner) in der Reihenfolge von LAYERS
    layers: Vec<(HtmlElement, HtmlElement)>,
    scroller: HtmlElement,
    spacer: HtmlElement,
    editor: HtmlInputElement,
    tabs_el: HtmlElement,
    status_el: HtmlElement,
}

struct Inner {
    els: Els,
    hooks: SheetEditorHooks,
    wb: RefCell<Workbook>,
    si: StdCell<usize>,
    sel: StdCell<Rect>,
    active: StdCell<(i64, i64)>,
    anchor: StdCell<(i64, i64)>,
    undo_stack: RefCell<Vec<(Workbook, usize)>>,
    redo_stack: RefCell<Vec<(Workbook, usize)>>,
    cache: RefCell<HashMap<String, Value>>,
    ast_cache: RefCell<HashMap<String, Result<Ast, FormulaError>>>,
    computing: RefCell<HashSet<String>>,
    editing: RefCell<Option<Editing>>,
    clip: RefCell<Option<Clip>>,
    search_match: StdCell<Option<(i64, i64)>>,
    /// Standardschrift der Datei (Name, Groesse in pt)
    default_font: (String, f64),
    area_zoom: StdCell<Option<f64>>,
    raf: StdCell<bool>,
    geo: RefCell<Option<Geo>>,
    resize_obs: RefCell<Option<web_sys::ResizeObserver>>,
    doc_listeners: RefCell<Vec<Listener>>,
    keep: RefCell<Vec<JsValue>>,
}

/// Tabellen-Editor (JS: `class SheetEditor`). Klonbar; alle Klone teilen dieselbe Instanz.
#[derive(Clone)]
pub struct SheetEditor(Rc<Inner>);

thread_local! {
    static FUNCTIONS_SET: StdCell<bool> = const { StdCell::new(false) };
}

impl SheetEditor {
    /// `new SheetEditor(host, wb, hooks)`
    pub fn new(host: &HtmlElement, wb: Workbook, hooks: SheetEditorHooks) -> SheetEditor {
        // JS: setFunctions(formulajs) beim Laden des Moduls
        FUNCTIONS_SET.with(|f| {
            if !f.get() {
                formula::set_functions(Some(formula::formulajs::table()));
                f.set(true);
            }
        });
        let default_font = match &wb.default_font {
            Some(f) => (f.name.clone(), f.size),
            None => (style::DEFAULT_FONT.name.to_string(), style::DEFAULT_FONT.size as f64),
        };
        let els = build_dom();
        let inner = Rc::new(Inner {
            els,
            hooks,
            wb: RefCell::new(wb),
            si: StdCell::new(0),
            sel: StdCell::new(Rect::cell(0, 0)),
            active: StdCell::new((0, 0)),
            anchor: StdCell::new((0, 0)),
            undo_stack: RefCell::new(Vec::new()),
            redo_stack: RefCell::new(Vec::new()),
            cache: RefCell::new(HashMap::new()),
            ast_cache: RefCell::new(HashMap::new()),
            computing: RefCell::new(HashSet::new()),
            editing: RefCell::new(None),
            clip: RefCell::new(None),
            search_match: StdCell::new(None),
            default_font,
            area_zoom: StdCell::new(None),
            raf: StdCell::new(false),
            geo: RefCell::new(None),
            resize_obs: RefCell::new(None),
            doc_listeners: RefCell::new(Vec::new()),
            keep: RefCell::new(Vec::new()),
        });
        let me = SheetEditor(inner);
        me.build(host);
        me.recalc_all();
        me
    }

    fn weak(&self) -> Weak<Inner> {
        Rc::downgrade(&self.0)
    }

    /// Listener-Hilfe: Closure bekommt den Editor (nur solange er lebt).
    fn on(&self, target: &impl AsRef<web_sys::EventTarget>, name: &str, f: impl Fn(&SheetEditor, Event) + 'static) -> Listener {
        let w = self.weak();
        on(target, name, move |e| {
            if let Some(i) = w.upgrade() {
                f(&SheetEditor(i), e)
            }
        })
    }

    fn els(&self) -> &Els {
        &self.0.els
    }

    /// Arbeitsmappe (lesend). Nie ueber Hook-Aufrufe halten.
    pub fn wb(&self) -> std::cell::Ref<'_, Workbook> {
        self.0.wb.borrow()
    }

    /// Kopie der Arbeitsmappe (z. B. zum Speichern).
    pub fn workbook(&self) -> Workbook {
        self.0.wb.borrow().clone()
    }

    fn si(&self) -> usize {
        self.0.si.get()
    }

    fn sheet_name(&self) -> String {
        self.0.wb.borrow().sheets[self.si()].name.clone()
    }

    fn with_sheet<R>(&self, f: impl FnOnce(&Sheet) -> R) -> R {
        let wb = self.0.wb.borrow();
        f(&wb.sheets[self.si()])
    }

    fn with_sheet_mut<R>(&self, f: impl FnOnce(&mut Sheet) -> R) -> R {
        let si = self.si();
        let mut wb = self.0.wb.borrow_mut();
        f(&mut wb.sheets[si])
    }

    // ---------- Berechnung ----------

    fn sheet_index_by_name(wb: &Workbook, name: &str) -> Option<usize> {
        let low = name.to_lowercase();
        wb.sheets.iter().position(|s| s.name.to_lowercase() == low)
    }

    /// Berechneter Wert einer Zelle (JS: `value(sheetName, r, c)`).
    pub fn value(&self, sheet_name: &str, r: i64, c: i64) -> Value {
        let wb = self.0.wb.borrow();
        let Some(idx) = Self::sheet_index_by_name(&wb, sheet_name) else { return Value::err(ERR::REF) };
        let sheet = &wb.sheets[idx];
        let Some(cell) = cell_at(sheet, r, c) else { return Value::Null };
        let Some(f) = cell.f.clone() else { return cell.v_value() };
        let ck = format!("{}|{},{}", sheet.name, r, c);
        if let Some(v) = self.0.cache.borrow().get(&ck) {
            return v.clone();
        }
        if self.0.computing.borrow().contains(&ck) {
            return Value::err(ERR::CIRC);
        }
        self.0.computing.borrow_mut().insert(ck.clone());
        let cached = self.0.ast_cache.borrow().get(&f).cloned();
        let ast = match cached {
            Some(a) => a,
            None => {
                let a = formula::parse(&f);
                self.0.ast_cache.borrow_mut().insert(f.clone(), a.clone());
                a
            }
        };
        let sname = sheet.name.clone();
        let mut v = match ast {
            Err(e) => Value::Err(e),
            Ok(ast) => {
                let get_value = |s: &str, rr: i64, cc: i64| self.value(s, rr, cc);
                let used_rows = |s: &str| {
                    let wb = self.0.wb.borrow();
                    let i = Self::sheet_index_by_name(&wb, s).unwrap_or(idx);
                    used(&wb.sheets[i]).0
                };
                formula::evaluate(&ast, &Ctx { sheet: sname, get_value: &get_value, used_rows: Some(&used_rows) })
            }
        };
        // if (Array.isArray(v)) v = v[0]?.[0] ?? null;
        if let Value::Arr(rows) = &v {
            v = match rows.first() {
                Some(Value::Arr(row)) => row.first().cloned().unwrap_or(Value::Null),
                _ => Value::Null,
            };
        }
        self.0.computing.borrow_mut().remove(&ck);
        self.0.cache.borrow_mut().insert(ck, v.clone());
        v
    }

    fn recalc_all(&self) {
        self.0.cache.borrow_mut().clear();
        self.0.computing.borrow_mut().clear();
    }

    /// Anzeigetext einer Zelle des Blatts `si` (JS: `display(sheet, r, c)`).
    fn display_in(&self, si: usize, r: i64, c: i64) -> String {
        let (name, fmt) = {
            let wb = self.0.wb.borrow();
            let sheet = &wb.sheets[si];
            let Some(cell) = cell_at(sheet, r, c) else { return String::new() };
            (sheet.name.clone(), cell.s.as_ref().and_then(|s| s.num_fmt.clone()))
        };
        model::format_value(&self.value(&name, r, c), fmt.as_deref())
    }

    fn display(&self, r: i64, c: i64) -> String {
        self.display_in(self.si(), r, c)
    }

    /// Fuer sheet-io beim Speichern (JS: `computeValue = (sheetName, r, c) => this.value(...)`).
    pub fn compute_value(&self, sheet_name: &str, r: i64, c: i64) -> Value {
        self.value(sheet_name, r, c)
    }

    // ---------- Aenderungen ----------

    fn snapshot(&self) {
        let snap = (self.0.wb.borrow().clone(), self.si());
        let mut u = self.0.undo_stack.borrow_mut();
        u.push(snap);
        if u.len() > UNDO_MAX {
            u.remove(0);
        }
        self.0.redo_stack.borrow_mut().clear();
    }

    fn restore(&self, state: (Workbook, usize)) {
        let n = {
            let mut wb = self.0.wb.borrow_mut();
            wb.sheets = state.0.sheets;
            wb.sheets.len()
        };
        self.0.si.set(state.1.min(n.saturating_sub(1)));
        self.changed(true);
    }

    pub fn undo(&self) {
        let Some(s) = self.0.undo_stack.borrow_mut().pop() else { return };
        let cur = (self.0.wb.borrow().clone(), self.si());
        self.0.redo_stack.borrow_mut().push(cur);
        self.restore(s);
    }

    pub fn redo(&self) {
        let Some(s) = self.0.redo_stack.borrow_mut().pop() else { return };
        let cur = (self.0.wb.borrow().clone(), self.si());
        self.0.undo_stack.borrow_mut().push(cur);
        self.restore(s);
    }

    /// Fuehrt eine Aenderung mit Rueckgaengig-Punkt aus.
    fn mutate(&self, f: impl FnOnce(&SheetEditor)) {
        self.snapshot();
        f(self);
        self.changed(true);
    }

    fn changed(&self, structure: bool) {
        self.recalc_all();
        let has_filter = self.with_sheet(|s| s.filter.is_some());
        if has_filter {
            // applyFilter schreibt nur hiddenRows; die Anzeigewerte liest es aus der Mappe.
            let si = self.si();
            let mut copy = self.with_sheet(|s| s.clone());
            model::apply_filter(&mut copy, |r, c| self.display_in(si, r, c));
            self.with_sheet_mut(|s| s.hidden_rows = copy.hidden_rows);
        }
        if let Some(f) = &self.0.hooks.on_dirty {
            f();
        }
        if structure {
            self.render_tabs();
            self.layout();
        }
        self.render();
    }

    /// Ersetzt die Arbeitsmappe (z. B. nach Neu laden).
    pub fn replace_workbook(&self, wb: Workbook) {
        let n = wb.sheets.len();
        *self.0.wb.borrow_mut() = wb;
        self.0.si.set(self.si().min(n.saturating_sub(1)));
        self.0.undo_stack.borrow_mut().clear();
        self.0.redo_stack.borrow_mut().clear();
        self.recalc_all();
        self.render_tabs();
        self.layout();
        self.render();
    }

    // ---------- Aufbau ----------

    fn build(&self, host: &HtmlElement) {
        let e = self.els();
        let tb = dom::query(&e.root, ".sheet-toolbar").unwrap();
        let btn = |label: &str, title: &str, cls: &str, f: Rc<dyn Fn(&SheetEditor, &HtmlElement)>| -> HtmlElement {
            let b = el("button", &format!("sheet-btn {cls}"), Some(label));
            b.set_title(title);
            on(&b, "mousedown", |e: Event| e.prevent_default());
            let bb = b.clone();
            self.on(&b, "click", move |me, _| {
                f(me, &bb);
                me.focus_grid();
            });
            let _ = tb.append_child(&b);
            b
        };
        let sep = || {
            let _ = tb.append_child(&el("span", "sheet-sep", None));
        };

        btn("↶", "Rueckgaengig (Strg+Z)", "", Rc::new(|me, _| me.undo()));
        btn("↷", "Wiederholen (Strg+Y)", "", Rc::new(|me, _| me.redo()));
        sep();
        let bold = btn("F", "Fett (Strg+B)", "b", Rc::new(|me, _| me.toggle_style(StyleKey::Bold)));
        let italic = btn("K", "Kursiv (Strg+I)", "i", Rc::new(|me, _| me.toggle_style(StyleKey::Italic)));
        // ersetzt die Platzhalter aus build_dom (gleiche Elemente)
        let _ = e.bold_btn.replace_with_with_node_1(&bold);
        let _ = e.italic_btn.replace_with_with_node_1(&italic);
        e.font_sel.set_title("Schriftart");
        self.on(&e.font_sel, "change", |me, _| {
            let v = me.els().font_sel.value();
            me.set_style(StyleVal::Font(Some(v)));
            me.focus_grid();
        })
        .forget();
        let _ = tb.append_child(&e.font_sel);
        e.size_sel.set_title("Schriftgroesse");
        self.on(&e.size_sel, "change", |me, _| {
            let v = js_sys::Number::from(JsValue::from_str(&me.els().size_sel.value())).value_of();
            me.set_style(StyleVal::Size(Some(v)));
            me.focus_grid();
        })
        .forget();
        let _ = tb.append_child(&e.size_sel);
        self.fill_font_options();
        self.color_picker(&tb, "A", "Schriftfarbe", Rc::new(|me, v| me.set_style(StyleVal::Color(v))));
        self.color_picker(&tb, "▇", "Fuellfarbe", Rc::new(|me, v| me.set_style(StyleVal::Fill(v))));
        btn("⌫", "Formatierung entfernen", "", Rc::new(|me, _| me.clear_style()));
        sep();
        btn("⇤", "Linksbuendig", "", Rc::new(|me, _| me.set_style(StyleVal::Align(Some("left".into())))));
        btn("↔", "Zentriert", "", Rc::new(|me, _| me.set_style(StyleVal::Align(Some("center".into())))));
        btn("⇥", "Rechtsbuendig", "", Rc::new(|me, _| me.set_style(StyleVal::Align(Some("right".into())))));
        btn(
            "▢ ▾",
            "Rahmen",
            "",
            Rc::new(|me, b| {
                let it = |label: &str, mode: BorderMode, line: Option<BorderSide>| {
                    let me = me.clone();
                    MenuItem::new(label, move || me.set_borders(mode, line.clone()))
                };
                let thick = BorderSide { style: "medium".into(), color: Some("#000000".into()) };
                show_menu_at(
                    b,
                    &[
                        it("Alle Rahmen", BorderMode::All, None),
                        it("Aussenrahmen", BorderMode::Outer, None),
                        it("Dicker Aussenrahmen", BorderMode::Outer, Some(thick)),
                        MenuItem::Sep,
                        it("Rahmen oben", BorderMode::Top, None),
                        it("Rahmen unten", BorderMode::Bottom, None),
                        it("Rahmen links", BorderMode::Left, None),
                        it("Rahmen rechts", BorderMode::Right, None),
                        MenuItem::Sep,
                        it("Kein Rahmen", BorderMode::None, None),
                    ],
                );
            }),
        );
        btn(
            "⤓ ▾",
            "Vertikale Ausrichtung und Umbruch",
            "",
            Rc::new(|me, b| {
                let it = |label: &str, v: StyleVal| {
                    let me = me.clone();
                    MenuItem::new(label, move || me.set_style(v.clone()))
                };
                let me2 = me.clone();
                show_menu_at(
                    b,
                    &[
                        it("Oben", StyleVal::Valign(Some("top".into()))),
                        it("Mitte", StyleVal::Valign(Some("middle".into()))),
                        it("Unten", StyleVal::Valign(None)),
                        MenuItem::Sep,
                        MenuItem::new("Zeilenumbruch ein/aus", move || me2.toggle_style(StyleKey::Wrap)),
                    ],
                );
            }),
        );
        sep();
        e.fmt_sel.set_title("Zahlenformat");
        for (v, l) in logic::FMT_OPTIONS {
            let o: HtmlOptionElement = el("option", "", Some(l)).unchecked_into();
            o.set_value(v);
            let _ = e.fmt_sel.append_child(&o);
        }
        self.on(&e.fmt_sel, "change", |me, _| {
            let v = me.els().fmt_sel.value();
            let f = if v == "general" { None } else { model::NUM_FORMATS.get(&v).map(|s| s.to_string()) };
            me.set_style(StyleVal::NumFmt(f));
            me.focus_grid();
        })
        .forget();
        let _ = tb.append_child(&e.fmt_sel);
        btn("⊞", "Zellen verbinden / trennen", "", Rc::new(|me, _| me.toggle_merge()));
        sep();
        btn("Zeile +", "Zeile oberhalb einfuegen", "", Rc::new(|me, _| me.insert_rows()));
        btn("Zeile −", "Zeile loeschen", "", Rc::new(|me, _| me.delete_rows()));
        btn("Spalte +", "Spalte links einfuegen", "", Rc::new(|me, _| me.insert_cols()));
        btn("Spalte −", "Spalte loeschen", "", Rc::new(|me, _| me.delete_cols()));
        sep();
        btn(
            "Fixieren ▾",
            "Zeilen/Spalten fixieren",
            "",
            Rc::new(|me, b| {
                let it = |label: &str, f: Box<dyn Fn(&SheetEditor) -> (i64, i64)>| {
                    let me = me.clone();
                    MenuItem::new(label, move || {
                        let (r, c) = f(&me);
                        me.set_frozen(r, c)
                    })
                };
                show_menu_at(
                    b,
                    &[
                        it("Keine Fixierung", Box::new(|_| (0, 0))),
                        it("Erste Zeile", Box::new(|_| (1, 0))),
                        it("Erste Spalte", Box::new(|_| (0, 1))),
                        it("Bis zur aktiven Zelle", Box::new(|me| me.0.active.get())),
                    ],
                );
            }),
        );
        btn("A→Z", "Aufsteigend sortieren", "", Rc::new(|me, _| me.sort(true)));
        btn("Z→A", "Absteigend sortieren", "", Rc::new(|me, _| me.sort(false)));
        btn("Filter", "Filter ein/aus", "", Rc::new(|me, _| me.toggle_filter()));
        btn("Suchen", "Suchen und Ersetzen (Strg+F)", "", Rc::new(|me, _| me.open_search(false)));

        // Bearbeitungsleiste
        e.name_box.set_title("Zelladresse – Eingabe springt zur Zelle");
        self.on(&e.name_box, "keydown", |me, ev| {
            let ke: KeyboardEvent = ev.unchecked_into();
            if ke.key() != "Enter" {
                return;
            }
            if let Some(a) = model::parse_addr(&me.els().name_box.value()) {
                me.select(a.row, a.col, false);
            }
            me.focus_grid();
        })
        .forget();
        self.on(&e.formula_input, "focus", |me, _| {
            if me.0.editing.borrow().is_none() {
                me.start_edit(false, None, "bar");
            }
        })
        .forget();
        self.on(&e.formula_input, "input", |me, _| {
            if me.0.editing.borrow().is_some() {
                me.els().editor.set_value(&me.els().formula_input.value());
            }
        })
        .forget();
        self.on(&e.formula_input, "keydown", |me, ev| me.on_edit_key(ev.unchecked_into())).forget();

        // Suchleiste
        dom::set_style(&e.search_bar, "display", "none");
        e.find_input.set_placeholder("Suchen");
        e.replace_input.set_placeholder("Ersetzen durch");
        let _ = e.search_bar.append_child(&e.find_input);
        let _ = e.search_bar.append_child(&e.replace_input);
        let sbtn = |label: &str, f: fn(&SheetEditor)| {
            let b = el("button", "sheet-btn", Some(label));
            self.on(&b, "click", move |me, _| f(me)).forget();
            let _ = e.search_bar.append_child(&b);
        };
        sbtn("Weiter", |me| {
            me.find_next();
        });
        sbtn("Ersetzen", |me| me.replace_one());
        sbtn("Alle ersetzen", |me| me.replace_all());
        sbtn("×", |me| {
            dom::set_style(&me.els().search_bar, "display", "none");
            me.focus_grid();
        });
        let _ = e.search_bar.append_child(&e.search_info);
        self.on(&e.find_input, "keydown", |me, ev| {
            let k = ev.unchecked_into::<KeyboardEvent>().key();
            if k == "Enter" {
                me.find_next();
            }
            if k == "Escape" {
                dom::set_style(&me.els().search_bar, "display", "none");
                me.focus_grid();
            }
        })
        .forget();

        // Raster
        dom::set_style(&e.editor, "display", "none");
        self.on(&e.editor, "keydown", |me, ev| me.on_edit_key(ev.unchecked_into())).forget();
        self.on(&e.editor, "input", |me, _| me.els().formula_input.set_value(&me.els().editor.value())).forget();

        let _ = host.append_child(&e.root);

        self.on(&e.scroller, "scroll", |me, _| me.schedule_render()).forget();
        self.on(&e.scroller, "mousedown", |me, ev| me.on_mouse_down(ev.unchecked_into())).forget();
        self.on(&e.scroller, "mousemove", |me, ev| me.on_hover(ev.unchecked_into())).forget();
        self.on(&e.scroller, "dblclick", |me, ev| me.on_dbl_click(ev.unchecked_into())).forget();
        self.on(&e.scroller, "contextmenu", |me, ev| me.on_context_menu(ev.unchecked_into())).forget();
        self.on(&e.scroller, "keydown", |me, ev| me.on_key(ev.unchecked_into())).forget();
        let doc = dom::document();
        let l1 = self.on(&doc, "copy", |me, ev| me.handle_copy(ev.unchecked_into(), false));
        let l2 = self.on(&doc, "cut", |me, ev| me.handle_copy(ev.unchecked_into(), true));
        let l3 = self.on(&doc, "paste", |me, ev| me.handle_paste(ev.unchecked_into()));
        self.0.doc_listeners.borrow_mut().extend([l1, l2, l3]);
        {
            let w = self.weak();
            let cb = Closure::<dyn FnMut()>::new(move || {
                if let Some(i) = w.upgrade() {
                    let me = SheetEditor(i);
                    me.layout();
                    me.render();
                }
            });
            if let Ok(o) = web_sys::ResizeObserver::new(cb.as_ref().unchecked_ref()) {
                o.observe(&e.wrap);
                *self.0.resize_obs.borrow_mut() = Some(o);
            }
            self.0.keep.borrow_mut().push(cb.into_js_value());
        }

        self.render_tabs();
        self.layout();
        self.render();
    }

    fn color_picker(&self, parent: &HtmlElement, label: &str, title: &str, on_pick: Rc<dyn Fn(&SheetEditor, Option<String>)>) {
        let wrap_el = el("label", "sheet-color", None);
        wrap_el.set_title(title);
        let span = el("span", "", Some(label));
        let input: HtmlInputElement = el("input", "", None).unchecked_into();
        input.set_type("color");
        {
            let (span, input2) = (span.clone(), input.clone());
            on(&input, "input", move |_| dom::set_style(&span, "color", &input2.value())).forget();
        }
        {
            let (p, input2) = (on_pick.clone(), input.clone());
            self.on(&input, "change", move |me, _| {
                p(me, Some(input2.value()));
                me.focus_grid();
            })
            .forget();
        }
        let clear = el("button", "sheet-color-clear", Some("×"));
        clear.set_title(&format!("{title} entfernen"));
        self.on(&clear, "click", move |me, ev| {
            ev.prevent_default();
            on_pick(me, None);
            me.focus_grid();
        })
        .forget();
        let _ = wrap_el.append_child(&span);
        let _ = wrap_el.append_child(&input);
        let _ = parent.append_child(&wrap_el);
        let _ = parent.append_child(&clear);
    }

    /// `destroy()`
    pub fn destroy(&self) {
        for l in self.0.doc_listeners.borrow_mut().drain(..) {
            l.remove();
        }
        if let Some(o) = self.0.resize_obs.borrow().as_ref() {
            o.disconnect();
        }
        self.els().root.remove();
    }

    fn focus_grid(&self) {
        let o = web_sys::FocusOptions::new();
        o.set_prevent_scroll(true);
        let _ = self.els().scroller.focus_with_options(&o);
    }

    // ---------- Geometrie ----------

    fn zoom_pct(&self) -> f64 {
        match self.0.area_zoom.get() {
            Some(z) if z != 0.0 => z,
            _ => 100.0,
        }
    }
    fn z(&self) -> f64 {
        self.zoom_pct() / 100.0
    }
    fn col_w_in(&self, sheet: &Sheet, c: i64) -> f64 {
        let w = sheet.col_widths.get(&c).copied().or(sheet.def_col_w).unwrap_or(model::DEFAULT_COL_WIDTH);
        logic::zoomed(w, self.z())
    }
    fn row_h_in(&self, sheet: &Sheet, r: i64) -> f64 {
        if sheet.hidden_rows.contains(&r) {
            return 0.0;
        }
        let h = sheet.row_heights.get(&r).copied().or(sheet.def_row_h).unwrap_or(model::DEFAULT_ROW_HEIGHT);
        logic::zoomed(h, self.z())
    }
    fn col_w(&self, c: i64) -> f64 {
        self.with_sheet(|s| self.col_w_in(s, c))
    }
    fn row_h(&self, r: i64) -> f64 {
        self.with_sheet(|s| self.row_h_in(s, r))
    }

    /// Zoom kommt vom Datei-Bereich (50-200 %) und wird nicht in die Datei geschrieben.
    pub fn set_zoom_percent(&self, pct: f64) {
        self.0.area_zoom.set(Some(logic::clamp_zoom(pct)));
        if self.0.wb.borrow().sheets.get(self.si()).is_none() {
            return;
        }
        self.layout();
        self.render();
    }

    fn fill_font_options(&self) {
        let e = self.els();
        let mut fonts: Vec<String> = style::FONT_CHOICES.iter().map(|s| s.to_string()).collect();
        {
            let wb = self.0.wb.borrow();
            for sh in &wb.sheets {
                for c in sh.cells.values() {
                    if let Some(f) = c.s.as_ref().and_then(|s| s.font.clone()) {
                        if !fonts.contains(&f) {
                            fonts.push(f);
                        }
                    }
                }
            }
        }
        fonts.sort_by(|a, b| formula::jsnum::locale_compare(a, b));
        e.font_sel.set_text_content(Some(""));
        for f in fonts {
            let o: HtmlOptionElement = el("option", "", Some(&f)).unchecked_into();
            o.set_value(&f);
            dom::set_style(&o, "font-family", &style::css_font_family(Some(&f)));
            let _ = e.font_sel.append_child(&o);
        }
        e.size_sel.set_text_content(Some(""));
        for sz in style::SIZE_CHOICES {
            let o: HtmlOptionElement = el("option", "", Some(&sz.to_string())).unchecked_into();
            o.set_value(&sz.to_string());
            let _ = e.size_sel.append_child(&o);
        }
    }

    fn set_borders(&self, mode: BorderMode, line: Option<BorderSide>) {
        let range = self.limited_sel_for_style();
        self.mutate(|me| me.with_sheet_mut(|s| style::apply_borders(s, &to_range(range), mode, line.as_ref())));
    }

    /// Auswahl fuer Formatierung; ganze Zeilen/Spalten werden auf den genutzten Bereich begrenzt.
    fn limited_sel_for_style(&self) -> Rect {
        logic::limited_sel_for_style(self.0.sel.get(), self.with_sheet(used))
    }

    fn layout(&self) {
        let (rows, cols, fr0, fc0) = self.with_sheet(|s| {
            let (r, c) = used(s);
            (r, c, s.frozen.rows, s.frozen.cols)
        });
        let sel = self.0.sel.get();
        let (need_r, need_c) = logic::grid_extent(rows, cols, self.0.active.get(), (sel.r2, sel.c2));
        let (col_x, row_y) = self.with_sheet(|s| {
            (
                logic::prefix(need_c, |c| self.col_w_in(s, c as i64)),
                logic::prefix(need_r, |r| self.row_h_in(s, r as i64)),
            )
        });
        let fr = (fr0.max(0) as usize).min(need_r);
        let fc = (fc0.max(0) as usize).min(need_c);
        let fw = col_x[fc];
        let fh = row_y[fr];
        let e = self.els();
        dom::set_style(&e.spacer, "width", &px(HEAD_W + col_x[need_c]));
        dom::set_style(&e.spacer, "height", &px(HEAD_H + row_y[need_r]));

        let w = e.wrap.client_width() as f64;
        let h = e.wrap.client_height() as f64;
        let place = |i: usize, left: f64, top: f64, width: f64, height: f64| {
            let clip = &e.layers[i].0;
            dom::set_style(clip, "left", &px(left));
            dom::set_style(clip, "top", &px(top));
            dom::set_style(clip, "width", &px(width.max(0.0)));
            dom::set_style(clip, "height", &px(height.max(0.0)));
        };
        let (x0, y0) = (HEAD_W + fw, HEAD_H + fh);
        place(0, x0, y0, w - x0, h - y0);
        place(1, x0, HEAD_H, w - x0, fh);
        place(2, HEAD_W, y0, fw, h - y0);
        place(3, HEAD_W, HEAD_H, fw, fh);
        place(4, x0, 0.0, w - x0, HEAD_H);
        place(5, HEAD_W, 0.0, fw, HEAD_H);
        place(6, 0.0, y0, HEAD_W, h - y0);
        place(7, 0.0, HEAD_H, HEAD_W, fh);
        *self.0.geo.borrow_mut() = Some(Geo { col_x, row_y, n_rows: need_r, n_cols: need_c, fw, fh });
    }

    fn n_rows(&self) -> i64 {
        self.0.geo.borrow().as_ref().map(|g| g.n_rows as i64).unwrap_or(0)
    }
    fn n_cols(&self) -> i64 {
        self.0.geo.borrow().as_ref().map(|g| g.n_cols as i64).unwrap_or(0)
    }

    /// Bildschirmposition (relativ zum Raster) → Zeile/Spalte (-1 = Kopf).
    fn hit(&self, x: f64, y: f64) -> (i64, i64) {
        let e = self.els();
        let sl = e.scroller.scroll_left() as f64;
        let st = e.scroller.scroll_top() as f64;
        let (fr, fc) = self.with_sheet(|s| (s.frozen.rows, s.frozen.cols));
        let geo = self.0.geo.borrow();
        let Some(g) = geo.as_ref() else { return (-1, -1) };
        let col = logic::hit_axis(x, HEAD_W, g.fw, sl, &g.col_x, g.n_cols, fc, |_| false);
        let row = self.with_sheet(|s| logic::hit_axis(y, HEAD_H, g.fh, st, &g.row_y, g.n_rows, fr, |r| self.row_h_in(s, r) == 0.0));
        (row, col)
    }

    /// Bildschirm-Rechteck einer Zelle relativ zum Raster: (left, top, width, height).
    fn cell_rect(&self, r: i64, c: i64, r2: i64, c2: i64) -> (f64, f64, f64, f64) {
        let e = self.els();
        let sl = e.scroller.scroll_left() as f64;
        let st = e.scroller.scroll_top() as f64;
        let (fr, fc) = self.with_sheet(|s| (s.frozen.rows, s.frozen.cols));
        let geo = self.0.geo.borrow();
        let Some(g) = geo.as_ref() else { return (0.0, 0.0, 0.0, 0.0) };
        let cx = |i: i64| g.col_x.get(i.max(0) as usize).copied().unwrap_or(0.0);
        let ry = |i: i64| g.row_y.get(i.max(0) as usize).copied().unwrap_or(0.0);
        let left = HEAD_W + cx(c) - if c >= fc { sl } else { 0.0 };
        let top = HEAD_H + ry(r) - if r >= fr { st } else { 0.0 };
        (left, top, cx(c2 + 1) - cx(c), ry(r2 + 1) - ry(r))
    }

    // ---------- Zeichnen ----------

    fn schedule_render(&self) {
        if self.0.raf.get() {
            return;
        }
        self.0.raf.set(true);
        let w = self.weak();
        dom::request_animation_frame(move || {
            if let Some(i) = w.upgrade() {
                i.raf.set(false);
                SheetEditor(i).render();
            }
        });
    }

    fn visible_range(&self, is_col: bool, scrolls: bool) -> (i64, i64) {
        let e = self.els();
        let frozen = self.with_sheet(|s| if is_col { s.frozen.cols } else { s.frozen.rows }).max(0) as usize;
        let geo = self.0.geo.borrow();
        let g = geo.as_ref().unwrap();
        let (arr, n) = if is_col { (&g.col_x, g.n_cols) } else { (&g.row_y, g.n_rows) };
        let off = if is_col { e.scroller.scroll_left() } else { e.scroller.scroll_top() } as f64;
        let size = if is_col { e.wrap.client_width() as f64 - HEAD_W } else { e.wrap.client_height() as f64 - HEAD_H };
        logic::visible_range(arr, n, frozen, scrolls, off, size)
    }

    pub fn render(&self) {
        if self.0.geo.borrow().is_none() {
            return;
        }
        let e = self.els();
        let sel = self.0.sel.get().norm();
        let sl = e.scroller.scroll_left() as f64;
        let st = e.scroller.scroll_top() as f64;
        let (fw, fh) = {
            let g = self.0.geo.borrow();
            let g = g.as_ref().unwrap();
            (g.fw, g.fh)
        };
        let rows_s = self.visible_range(false, true);
        let rows_f = self.visible_range(false, false);
        let cols_s = self.visible_range(true, true);
        let cols_f = self.visible_range(true, false);
        self.draw_cells(0, rows_s, cols_s, fw + sl, fh + st, sel);
        self.draw_cells(1, rows_f, cols_s, fw + sl, 0.0, sel);
        self.draw_cells(2, rows_s, cols_f, 0.0, fh + st, sel);
        self.draw_cells(3, rows_f, cols_f, 0.0, 0.0, sel);
        self.draw_col_head(4, cols_s, fw + sl, sel);
        self.draw_col_head(5, cols_f, 0.0, sel);
        self.draw_row_head(6, rows_s, fh + st, sel);
        self.draw_row_head(7, rows_f, 0.0, sel);

        if self.0.editing.borrow().is_some() {
            self.position_editor();
        }
        self.update_bars();
    }

    #[allow(clippy::too_many_arguments)]
    fn draw_cells(&self, layer: usize, (ra, rb): (i64, i64), (ca, cb): (i64, i64), off_x: f64, off_y: f64, sel: Rect) {
        let inner = &self.els().layers[layer].1;
        inner.set_text_content(Some(""));
        if ra > rb || ca > cb {
            return;
        }
        let frag = dom::document().create_document_fragment();
        let geo = self.0.geo.borrow();
        let g = geo.as_ref().unwrap();
        let cx = |i: i64| g.col_x[i as usize];
        let ry = |i: i64| g.row_y[i as usize];
        let z = self.z();
        let (sheet_name, merges, filter, active_merge) = self.with_sheet(|s| {
            let (ar, ac) = self.0.active.get();
            (
                s.name.clone(),
                s.merges.iter().map(to_rect).collect::<Vec<_>>(),
                s.filter.as_ref().map(|f| (f.row, f.c1, f.c2, f.hidden.clone())),
                model::merge_at(s, ar, ac).map(to_rect),
            )
        });
        let search_match = self.0.search_match.get();
        let mut drawn: HashSet<(i64, i64)> = HashSet::new();
        let draw_one = |r: i64, c: i64, r2: i64, c2: i64| {
            let x = cx(c) - off_x;
            let y = ry(r) - off_y;
            let w = cx(c2 + 1) - cx(c);
            let h = ry(r2 + 1) - ry(r);
            if w <= 0.0 || h <= 0.0 {
                return;
            }
            let cell = self.with_sheet(|s| cell_at(s, r, c).cloned());
            let d = dom::div("sc");
            let _ = d.style().set_css_text(&format!("left:{}px;top:{}px;width:{}px;height:{}px", n(x), n(y), n(w), n(h)));
            let s = cell.as_ref().and_then(|c| c.s.clone()).unwrap_or_default();
            if let Some(fill) = &s.fill {
                dom::set_style(&d, "background", fill);
            }
            if cell.is_some() {
                let v = self.value(&sheet_name, r, c);
                let t = el("span", "sc-t", Some(&model::format_value(&v, s.num_fmt.as_deref())));
                let align = match &s.align {
                    Some(a) if !a.is_empty() => a.clone(),
                    _ => match v {
                        Value::Num(_) => "right".into(),
                        Value::Bool(_) | Value::Err(_) => "center".into(),
                        _ => "left".into(),
                    },
                };
                let font = s.font.clone().filter(|f| !f.is_empty()).unwrap_or_else(|| self.0.default_font.0.clone());
                let size = s.size.filter(|x| *x != 0.0).unwrap_or(self.0.default_font.1);
                let _ = t.style().set_css_text(&format!(
                    "font-family:{};font-size:{}px;justify-content:{};text-align:{};align-items:{}",
                    style::css_font_family(Some(&font)),
                    n(style::font_px(size, z)),
                    logic::justify_for(&align),
                    align,
                    logic::align_items_for(s.valign.as_deref()),
                ));
                if s.bold == Some(true) {
                    dom::set_style(&t, "font-weight", "700");
                }
                if s.italic == Some(true) {
                    dom::set_style(&t, "font-style", "italic");
                }
                if let Some(col) = &s.color {
                    dom::set_style(&t, "color", col);
                }
                if s.wrap == Some(true) {
                    dom::add_class(&t, "sc-wrap");
                }
                if v.is_err() {
                    dom::add_class(&t, "sc-err");
                }
                let _ = d.append_child(&t);
            }
            if let Some(border) = style::normalize_border(s.border.as_ref()) {
                let b = el("span", "sc-b", None);
                for (side, name) in [(&border.t, "top"), (&border.b, "bottom"), (&border.l, "left"), (&border.r, "right")] {
                    if let Some(bs) = side {
                        let (bw, css, color) = style::css_border(bs);
                        dom::set_style(&b, &format!("border-{name}"), &format!("{bw}px {css} {color}"));
                    }
                }
                let _ = d.append_child(&b);
            }
            if let Some((frow, fc1, fc2, hidden)) = &filter {
                if r == *frow && c >= *fc1 && c <= *fc2 {
                    let on = hidden.get(&c).map(|h| !h.is_empty()).unwrap_or(false);
                    let fb = el("span", if on { "sc-filter on" } else { "sc-filter" }, Some("▾"));
                    let _ = d.append_child(&fb);
                }
            }
            if r2 > r || c2 > c {
                dom::add_class(&d, "sc-merged");
            }
            if r <= sel.r2 && r2 >= sel.r1 && c <= sel.c2 && c2 >= sel.c1 {
                dom::add_class(&d, "sc-sel");
            }
            if search_match == Some((r, c)) {
                dom::add_class(&d, "sc-found");
            }
            let _ = frag.append_child(&d);
        };
        for m in &merges {
            if m.r2 < ra || m.r1 > rb || m.c2 < ca || m.c1 > cb {
                continue;
            }
            draw_one(m.r1, m.c1, m.r2, m.c2);
            for r in m.r1..=m.r2 {
                for c in m.c1..=m.c2 {
                    drawn.insert((r, c));
                }
            }
        }
        for r in ra..=rb {
            if self.row_h(r) == 0.0 {
                continue;
            }
            for c in ca..=cb {
                if !drawn.contains(&(r, c)) {
                    draw_one(r, c, r, c);
                }
            }
        }
        // Rahmen der aktiven Zelle
        let (a_r, a_c) = self.0.active.get();
        let (ar, ac) = active_merge.map(|m| (m.r1, m.c1)).unwrap_or((a_r, a_c));
        if ar >= ra && ar <= rb && ac >= ca && ac <= cb {
            let (r2, c2) = active_merge.map(|m| (m.r2, m.c2)).unwrap_or((ar, ac));
            let bx = dom::div("sc-active");
            let _ = bx.style().set_css_text(&format!(
                "left:{}px;top:{}px;width:{}px;height:{}px",
                n(cx(ac) - off_x),
                n(ry(ar) - off_y),
                n(cx(c2 + 1) - cx(ac)),
                n(ry(r2 + 1) - ry(ar))
            ));
            let _ = frag.append_child(&bx);
        }
        let _ = inner.append_child(&frag);
    }

    fn draw_col_head(&self, layer: usize, (ca, cb): (i64, i64), off_x: f64, sel: Rect) {
        let inner = &self.els().layers[layer].1;
        inner.set_text_content(Some(""));
        let geo = self.0.geo.borrow();
        let g = geo.as_ref().unwrap();
        for c in ca..=cb {
            let cls = if c >= sel.c1 && c <= sel.c2 { "sh sh-col sh-sel" } else { "sh sh-col" };
            let d = el("div", cls, Some(&model::index_to_col(c)));
            let _ = d.style().set_css_text(&format!(
                "left:{}px;width:{}px;height:{}px;line-height:{}px",
                n(g.col_x[c as usize] - off_x),
                n(self.col_w(c)),
                n(HEAD_H),
                n(HEAD_H)
            ));
            let _ = inner.append_child(&d);
        }
    }

    fn draw_row_head(&self, layer: usize, (ra, rb): (i64, i64), off_y: f64, sel: Rect) {
        let inner = &self.els().layers[layer].1;
        inner.set_text_content(Some(""));
        let geo = self.0.geo.borrow();
        let g = geo.as_ref().unwrap();
        for r in ra..=rb {
            let h = self.row_h(r);
            if h == 0.0 {
                continue;
            }
            let cls = if r >= sel.r1 && r <= sel.r2 { "sh sh-row sh-sel" } else { "sh sh-row" };
            let d = el("div", cls, Some(&(r + 1).to_string()));
            let _ = d.style().set_css_text(&format!(
                "top:{}px;height:{}px;width:{}px;line-height:{}px",
                n(g.row_y[r as usize] - off_y),
                n(h),
                n(HEAD_W),
                n(h)
            ));
            let _ = inner.append_child(&d);
        }
    }

    fn update_bars(&self) {
        let e = self.els();
        let (r, c) = self.0.active.get();
        let sel = self.0.sel.get().norm();
        e.name_box.set_value(&if sel.r1 == sel.r2 && sel.c1 == sel.c2 {
            model::addr(r, c)
        } else {
            format!("{}:{}", model::addr(sel.r1, sel.c1), model::addr(sel.r2, sel.c2))
        });
        let cell = self.with_sheet(|s| cell_at(s, r, c).cloned());
        if self.0.editing.borrow().is_none() {
            e.formula_input.set_value(&model::input_text(cell.as_ref()));
        }
        let s = cell.as_ref().and_then(|c| c.s.clone()).unwrap_or_default();
        dom::toggle_class(&e.bold_btn_live(), "on", s.bold == Some(true));
        dom::toggle_class(&e.italic_btn_live(), "on", s.italic == Some(true));
        e.fmt_sel.set_value(model::fmt_kind(s.num_fmt.as_deref()));
        let font = s.font.clone().filter(|f| !f.is_empty()).unwrap_or_else(|| self.0.default_font.0.clone());
        if !has_option(&e.font_sel, &font) {
            self.fill_font_options();
        }
        e.font_sel.set_value(&font);
        let size = formula::jsnum::num_to_string(s.size.filter(|x| *x != 0.0).unwrap_or(self.0.default_font.1));
        if !has_option(&e.size_sel, &size) {
            let o: HtmlOptionElement = el("option", "", Some(&size)).unchecked_into();
            o.set_value(&size);
            let _ = e.size_sel.append_child(&o);
        }
        e.size_sel.set_value(&size);

        // Statuszeile: Summe, Mittelwert, Anzahl der Auswahl
        let (mut sum, mut nums, mut count) = (0.0, 0usize, 0usize);
        if logic::status_counts_cells(sel) {
            let (name, keys) = self.with_sheet(|s| {
                (
                    s.name.clone(),
                    cell_keys(s)
                        .into_iter()
                        .filter(|&(rr, cc)| sel.contains(rr, cc) && !s.hidden_rows.contains(&rr))
                        .collect::<Vec<_>>(),
                )
            });
            for (rr, cc) in keys {
                let v = self.value(&name, rr, cc);
                match &v {
                    Value::Null => continue,
                    Value::Str(t) if t.is_empty() => continue,
                    _ => {}
                }
                count += 1;
                if let Value::Num(x) = v {
                    sum += x;
                    nums += 1;
                }
            }
        }
        e.status_el.set_text_content(Some(&logic::status_text(count, sum, nums, |x| {
            model::format_value(&Value::Num(x), None)
        })));
    }

    fn render_tabs(&self) {
        let e = self.els();
        e.tabs_el.set_text_content(Some(""));
        let names: Vec<String> = self.0.wb.borrow().sheets.iter().map(|s| s.name.clone()).collect();
        let count = names.len();
        for (i, name) in names.iter().enumerate() {
            let t = el("div", if i == self.si() { "sheet-tab active" } else { "sheet-tab" }, Some(name));
            self.on(&t, "click", move |me, _| me.switch_sheet(i)).forget();
            let tt = t.clone();
            self.on(&t, "dblclick", move |me, _| me.rename_sheet_ui(i, &tt)).forget();
            let tt = t.clone();
            self.on(&t, "contextmenu", move |me, ev| {
                ev.prevent_default();
                let me = me.clone();
                let me1 = me.clone();
                let me2 = me.clone();
                let me3 = me.clone();
                let me4 = me.clone();
                let tt = tt.clone();
                let me_ev: &MouseEvent = ev.unchecked_ref();
                show_menu(
                    &[
                        MenuItem::new("Umbenennen", move || me1.rename_sheet_ui(i, &tt)),
                        MenuItem::new("Loeschen", move || me2.delete_sheet(i)).disabled(count < 2),
                        MenuItem::Sep,
                        MenuItem::new("Nach links", move || me3.move_sheet(i, -1)).disabled(i == 0),
                        MenuItem::new("Nach rechts", move || me4.move_sheet(i, 1)).disabled(i == count - 1),
                    ],
                    me_ev.client_x() as f64,
                    me_ev.client_y() as f64,
                );
                let _ = me;
            })
            .forget();
            let _ = e.tabs_el.append_child(&t);
        }
        let add = el("div", "sheet-tab sheet-tab-add", Some("+"));
        add.set_title("Blatt hinzufuegen");
        self.on(&add, "click", |me, _| {
            me.mutate(|me| {
                let n = {
                    let mut wb = me.0.wb.borrow_mut();
                    let name = model::unique_sheet_name(&wb, None);
                    wb.sheets.push(model::create_sheet(&name));
                    wb.sheets.len()
                };
                me.0.si.set(n - 1);
            })
        })
        .forget();
        let _ = e.tabs_el.append_child(&add);
    }

    fn switch_sheet(&self, i: usize) {
        self.commit_edit();
        self.0.si.set(i);
        self.0.sel.set(Rect::cell(0, 0));
        self.0.active.set((0, 0));
        self.els().scroller.scroll_to_with_x_and_y(0.0, 0.0);
        self.render_tabs();
        self.layout();
        self.render();
    }

    fn rename_sheet_ui(&self, i: usize, tab_el: &HtmlElement) {
        let input: HtmlInputElement = el("input", "sheet-tab-rename", None).unchecked_into();
        input.set_value(&self.0.wb.borrow().sheets[i].name);
        tab_el.set_text_content(Some(""));
        let _ = tab_el.append_child(&input);
        let _ = input.focus();
        input.select();
        let done = Rc::new(StdCell::new(false));
        let finish = {
            let input = input.clone();
            let done = done.clone();
            Rc::new(move |me: &SheetEditor, ok: bool| {
                if done.get() {
                    return;
                }
                done.set(true);
                let name = logic::clean_sheet_name(&input.value());
                let (taken, same) = {
                    let wb = me.0.wb.borrow();
                    let low = name.to_lowercase();
                    (
                        wb.sheets.iter().enumerate().any(|(j, s)| j != i && s.name.to_lowercase() == low),
                        wb.sheets[i].name == name,
                    )
                };
                if ok && !name.is_empty() && !taken && !same {
                    me.mutate(|me| model::rename_sheet(&mut me.0.wb.borrow_mut(), i, &name));
                } else {
                    me.render_tabs();
                }
            })
        };
        let f1 = finish.clone();
        self.on(&input, "keydown", move |me, ev| {
            let k = ev.unchecked_into::<KeyboardEvent>().key();
            if k == "Enter" {
                f1(me, true);
            }
            if k == "Escape" {
                f1(me, false);
            }
        })
        .forget();
        self.on(&input, "blur", move |me, _| finish(me, true)).forget();
    }

    fn delete_sheet(&self, i: usize) {
        let name = self.0.wb.borrow().sheets[i].name.clone();
        if !confirm(&format!("Blatt \"{name}\" loeschen?")) {
            return;
        }
        self.mutate(|me| {
            let n = {
                let mut wb = me.0.wb.borrow_mut();
                wb.sheets.remove(i);
                wb.sheets.len()
            };
            me.0.si.set(me.si().min(n - 1));
        });
    }

    fn move_sheet(&self, i: usize, d: i64) {
        self.mutate(|me| {
            let to = (i as i64 + d) as usize;
            {
                let mut wb = me.0.wb.borrow_mut();
                let s = wb.sheets.remove(i);
                wb.sheets.insert(to, s);
            }
            me.0.si.set(to);
        });
    }

    // ---------- Auswahl ----------

    fn select(&self, r: i64, c: i64, extend: bool) {
        let (r, c) = (r.max(0), c.max(0));
        if extend {
            let a = self.0.anchor.get();
            self.0.sel.set(Rect::new(a.0, a.1, r, c));
        } else {
            self.0.anchor.set((r, c));
            self.0.active.set((r, c));
            self.0.sel.set(Rect::cell(r, c));
        }
        self.expand_sel_for_merges();
        if r + 20 > self.n_rows() || c + 5 > self.n_cols() {
            self.layout();
        }
        let (ar, ac) = self.0.active.get();
        if extend {
            self.scroll_into_view(r, c);
        } else {
            self.scroll_into_view(ar, ac);
        }
        self.render();
    }

    fn expand_sel_for_merges(&self) {
        let merges: Vec<Rect> = self.with_sheet(|s| s.merges.iter().map(to_rect).collect());
        self.0.sel.set(logic::expand_sel_for_merges(self.0.sel.get(), &merges));
    }

    fn scroll_into_view(&self, r: i64, c: i64) {
        let e = self.els();
        let (fr, fc) = self.with_sheet(|s| (s.frozen.rows, s.frozen.cols));
        let (cx, ry, fw, fh) = {
            let g = self.0.geo.borrow();
            let Some(g) = g.as_ref() else { return };
            (
                g.col_x.get(c as usize).copied().unwrap_or(0.0),
                g.row_y.get(r as usize).copied().unwrap_or(0.0),
                g.fw,
                g.fh,
            )
        };
        let w = e.wrap.client_width() as f64 - HEAD_W - fw;
        let h = e.wrap.client_height() as f64 - HEAD_H - fh;
        if c >= fc {
            let x = cx - fw;
            let cw = self.col_w(c);
            let sl = e.scroller.scroll_left() as f64;
            if x < sl {
                e.scroller.set_scroll_left(x as i32);
            } else if x + cw > sl + w {
                e.scroller.set_scroll_left((x + cw - w + 16.0) as i32);
            }
        }
        if r >= fr {
            let y = ry - fh;
            let rh = self.row_h(r);
            let st = e.scroller.scroll_top() as f64;
            if y < st {
                e.scroller.set_scroll_top(y as i32);
            } else if y + rh > st + h {
                e.scroller.set_scroll_top((y + rh - h + 16.0) as i32);
            }
        }
    }

    fn move_by(&self, dr: i64, dc: i64, extend: bool) {
        let base = logic::move_base(self.0.sel.get(), self.0.anchor.get(), self.0.active.get(), extend);
        let merge = if extend { None } else { self.with_sheet(|s| model::merge_at(s, base.0, base.1).map(to_rect)) };
        let n_rows = self.n_rows();
        let (r, c) = self.with_sheet(|s| logic::move_target(base, dr, dc, merge, n_rows, |r| self.row_h_in(s, r) == 0.0));
        self.select(r, c, extend);
    }

    /// Strg+Pfeil: springt an den Rand des Datenblocks.
    fn jump(&self, dr: i64, dc: i64, extend: bool) {
        let (r, c) = self.with_sheet(|s| {
            let filled = |r: i64, c: i64| cell_at(s, r, c).map(|x| x.v.is_some() || x.f.is_some()).unwrap_or(false);
            logic::jump_target(self.0.active.get(), dr, dc, used(s), filled)
        });
        self.select(r, c, extend);
    }

    // ---------- Bearbeiten ----------

    fn start_edit(&self, replace: bool, initial: Option<&str>, source: &'static str) {
        let (r, c) = self.0.active.get();
        let cell = self.with_sheet(|s| cell_at(s, r, c).cloned());
        *self.0.editing.borrow_mut() = Some(Editing { r, c, mode: if replace { "enter" } else { "edit" }, source });
        let text = if replace { initial.unwrap_or("").to_string() } else { model::input_text(cell.as_ref()) };
        let e = self.els();
        e.editor.set_value(&text);
        e.formula_input.set_value(&text);
        dom::set_style(&e.editor, "display", "block");
        self.position_editor();
        if source == "cell" {
            let _ = e.editor.focus();
            let len = e.editor.value().encode_utf16().count() as u32;
            let _ = e.editor.set_selection_range(len, len);
        }
    }

    fn position_editor(&self) {
        let Some(ed) = self.0.editing.borrow().clone() else { return };
        let (r, c) = (ed.r, ed.c);
        let (m, st) = self.with_sheet(|s| {
            (model::merge_at(s, r, c).map(to_rect), cell_at(s, r, c).and_then(|x| x.s.clone()).unwrap_or_default())
        });
        let (left, top, width, height) = match m {
            Some(m) => self.cell_rect(m.r1, m.c1, m.r2, m.c2),
            None => self.cell_rect(r, c, r, c),
        };
        let e = &self.els().editor;
        let font = st.font.clone().filter(|f| !f.is_empty()).unwrap_or_else(|| self.0.default_font.0.clone());
        let size = st.size.filter(|x| *x != 0.0).unwrap_or(self.0.default_font.1);
        dom::set_style(e, "left", &px(left));
        dom::set_style(e, "top", &px(top));
        dom::set_style(e, "min-width", &px(width));
        dom::set_style(e, "height", &px(height.max(20.0)));
        dom::set_style(e, "font-family", &style::css_font_family(Some(&font)));
        dom::set_style(e, "font-size", &px(style::font_px(size, self.z())));
        dom::set_style(e, "font-weight", if st.bold == Some(true) { "700" } else { "400" });
        dom::set_style(e, "font-style", if st.italic == Some(true) { "italic" } else { "normal" });
    }

    /// Uebernimmt eine laufende Eingabe; true, wenn bearbeitet wurde (JS: `commitEdit()`).
    pub fn commit_edit(&self) -> bool {
        let Some(ed) = self.0.editing.borrow_mut().take() else { return false };
        let (r, c) = (ed.r, ed.c);
        let e = self.els();
        let text = if ed.source == "bar" { e.formula_input.value() } else { e.editor.value() };
        dom::set_style(&e.editor, "display", "none");
        let cell = self.with_sheet(|s| cell_at(s, r, c).cloned());
        if text == model::input_text(cell.as_ref()) {
            self.render();
            return true;
        }
        let p = model::parse_input(Some(&text));
        self.mutate(|me| {
            let mut next = cell.clone().unwrap_or_default();
            next.v = if p.f.is_some() { None } else { p.v.clone() };
            next.f = p.f.clone();
            if let Some(nf) = &p.num_fmt {
                let old_fmt = cell.as_ref().and_then(|c| c.s.as_ref()).and_then(|s| s.num_fmt.clone());
                if model::fmt_kind(old_fmt.as_deref()) == "general" {
                    let mut s = cell.as_ref().and_then(|c| c.s.clone()).unwrap_or_default();
                    s.num_fmt = Some(nf.to_string());
                    next.s = Some(s);
                }
            }
            me.with_sheet_mut(|s| model::set_cell(s, r, c, next));
        });
        true
    }

    fn cancel_edit(&self) {
        *self.0.editing.borrow_mut() = None;
        dom::set_style(&self.els().editor, "display", "none");
        self.render();
    }

    fn on_edit_key(&self, e: KeyboardEvent) {
        let ed = self.0.editing.borrow().clone();
        let Some(ed) = ed else {
            if e.key() == "Enter" {
                self.start_edit(false, None, "bar");
                self.commit_edit();
            }
            return;
        };
        let k = e.key();
        if k == "Enter" || k == "Tab" {
            e.prevent_default();
            self.commit_edit();
            let d = if e.shift_key() { -1 } else { 1 };
            if k == "Enter" {
                self.move_by(d, 0, false);
            } else {
                self.move_by(0, d, false);
            }
            self.focus_grid();
        } else if k == "Escape" {
            e.prevent_default();
            self.cancel_edit();
            self.focus_grid();
        } else if ed.mode == "enter" && ed.source == "cell" && k.starts_with("Arrow") && !self.els().editor.value().starts_with('=') {
            e.prevent_default();
            self.commit_edit();
            if let Some((dr, dc)) = logic::arrow_delta(&k) {
                self.move_by(dr, dc, false);
            }
            self.focus_grid();
        }
    }

    // ---------- Tastatur ----------

    fn on_key(&self, e: KeyboardEvent) {
        if self.0.editing.borrow().is_some() {
            return;
        }
        let ctrl = e.ctrl_key() || e.meta_key();
        let k = e.key();
        if let Some((dr, dc)) = logic::arrow_delta(&k) {
            e.prevent_default();
            if ctrl {
                self.jump(dr, dc, e.shift_key());
            } else {
                self.move_by(dr, dc, e.shift_key());
            }
            return;
        }
        // AltGr meldet unter Windows Strg+Alt; das ist eine Zeicheneingabe, kein Kuerzel.
        if ctrl && !e.alt_key() {
            if let Some(a) = logic::ctrl_action(&k.to_lowercase(), e.shift_key()) {
                e.prevent_default();
                e.stop_propagation();
                use logic::CtrlAction::*;
                match a {
                    Undo => self.undo(),
                    Redo => self.redo(),
                    Bold => self.toggle_style(StyleKey::Bold),
                    Italic => self.toggle_style(StyleKey::Italic),
                    FillDown => {
                        let sel = self.0.sel.get();
                        self.mutate(|me| me.with_sheet_mut(|s| model::fill_down(s, &to_range(sel))));
                    }
                    SelectAll => {
                        self.0.anchor.set((0, 0));
                        self.0.sel.set(Rect::new(0, 0, self.n_rows() - 1, self.n_cols() - 1));
                        self.render();
                    }
                    Find => self.open_search(false),
                    Replace => self.open_search(true),
                    Save => {
                        if let Some(f) = &self.0.hooks.on_save {
                            f();
                        }
                    }
                    Home => self.select(0, 0, false),
                }
            }
            return;
        }
        let shift = e.shift_key();
        match k.as_str() {
            "Enter" => {
                e.prevent_default();
                self.move_by(if shift { -1 } else { 1 }, 0, false);
                return;
            }
            "Tab" => {
                e.prevent_default();
                self.move_by(0, if shift { -1 } else { 1 }, false);
                return;
            }
            "F2" => {
                e.prevent_default();
                self.start_edit(false, None, "cell");
                return;
            }
            "Delete" | "Backspace" => {
                e.prevent_default();
                let sel = self.0.sel.get();
                self.mutate(|me| me.with_sheet_mut(|s| model::clear_range(s, &to_range(sel), Some(true))));
                return;
            }
            "Home" => {
                e.prevent_default();
                self.select(self.0.active.get().0, 0, shift);
                return;
            }
            "PageDown" => {
                e.prevent_default();
                self.move_by(20, 0, shift);
                return;
            }
            "PageUp" => {
                e.prevent_default();
                self.move_by(-20, 0, shift);
                return;
            }
            _ => {}
        }
        // Kein preventDefault: Der Browser setzt das Zeichen (auch Tottasten,
        // AltGr-Zeichen und Eingabemethoden) direkt in das fokussierte Eingabefeld.
        if logic::starts_typing(&k) {
            self.start_edit(true, Some(""), "cell");
        }
    }

    // ---------- Maus ----------

    fn local_pos(&self, e: &MouseEvent) -> (f64, f64) {
        let r = self.els().wrap.get_bounding_client_rect();
        (e.client_x() as f64 - r.left(), e.client_y() as f64 - r.top())
    }

    /// Spalten-/Zeilengrenze unter dem Mauszeiger fuer Groessenaenderung: (ist Spalte, Index).
    fn resize_target(&self, x: f64, y: f64) -> Option<(bool, i64)> {
        if y < HEAD_H && x > HEAD_W {
            let (_, col) = self.hit(x + 4.0, HEAD_H + 1.0);
            let (left, _, width, _) = self.cell_rect(0, col, 0, col);
            if (left + width - x).abs() <= 4.0 {
                return Some((true, col));
            }
            if col > 0 && (left - x).abs() <= 4.0 {
                return Some((true, col - 1));
            }
        }
        if x < HEAD_W && y > HEAD_H {
            let (row, _) = self.hit(HEAD_W + 1.0, y);
            let (_, top, _, height) = self.cell_rect(row, 0, row, 0);
            if (top + height - y).abs() <= 3.0 {
                return Some((false, row));
            }
        }
        None
    }

    fn on_hover(&self, e: MouseEvent) {
        if e.buttons() != 0 {
            return;
        }
        let (x, y) = self.local_pos(&e);
        let cursor = match self.resize_target(x, y) {
            Some((true, _)) => "col-resize",
            Some((false, _)) => "row-resize",
            None if x < HEAD_W || y < HEAD_H => "default",
            None => "cell",
        };
        dom::set_style(&self.els().scroller, "cursor", cursor);
    }

    fn on_mouse_down(&self, e: MouseEvent) {
        let (x, y) = self.local_pos(&e);
        let sc = &self.els().scroller;
        // Klick auf Scrollbalken ignorieren
        if x > sc.client_width() as f64 || y > sc.client_height() as f64 {
            return;
        }
        if self.0.editing.borrow().is_some() {
            self.commit_edit();
        }
        self.focus_grid();
        e.prevent_default();
        if e.button() == 2 {
            let (row, col) = self.hit(x, y);
            let s = self.0.sel.get().norm();
            if row >= 0 && col >= 0 && !s.contains(row, col) {
                self.select(row, col, false);
            }
            return;
        }

        if let Some(rt) = self.resize_target(x, y) {
            self.start_resize(rt, &e);
            return;
        }

        let (row, col) = self.hit(x, y);
        let (nr, nc) = (self.n_rows(), self.n_cols());
        if row < 0 && col < 0 {
            self.0.anchor.set((0, 0));
            self.0.active.set((0, 0));
            self.0.sel.set(Rect::new(0, 0, nr - 1, nc - 1));
            self.render();
            return;
        }
        if row < 0 {
            if !e.shift_key() {
                self.0.anchor.set((0, col));
                self.0.active.set((0, col));
            }
            self.0.sel.set(Rect::new(0, self.0.anchor.get().1, nr - 1, col));
            self.render();
            self.drag_select("col");
            return;
        }
        if col < 0 {
            if !e.shift_key() {
                self.0.anchor.set((row, 0));
                self.0.active.set((row, 0));
            }
            self.0.sel.set(Rect::new(self.0.anchor.get().0, 0, row, nc - 1));
            self.render();
            self.drag_select("row");
            return;
        }
        // Filter-Knopf in der Kopfzeile
        let f = self.with_sheet(|s| s.filter.as_ref().map(|f| (f.row, f.c1, f.c2)));
        if let Some((frow, c1, c2)) = f {
            if row == frow && col >= c1 && col <= c2 {
                let (left, _, width, _) = self.cell_rect(row, col, row, col);
                if x > left + width - 18.0 {
                    self.open_filter_menu(col, e.client_x() as f64, e.client_y() as f64);
                    return;
                }
            }
        }
        self.select(row, col, e.shift_key());
        self.drag_select("cell");
    }

    fn drag_select(&self, kind: &'static str) {
        let doc = dom::document();
        let mv = self.on(&doc, "mousemove", move |me, ev| {
            let ev: MouseEvent = ev.unchecked_into();
            let (x, y) = me.local_pos(&ev);
            let (row, col) = me.hit((HEAD_W + 1.0).max(x), (HEAD_H + 1.0).max(y));
            let a = me.0.anchor.get();
            match kind {
                "col" => me.0.sel.set(Rect::new(0, a.1, me.n_rows() - 1, col)),
                "row" => me.0.sel.set(Rect::new(a.0, 0, row, me.n_cols() - 1)),
                _ => {
                    me.0.sel.set(Rect::new(a.0, a.1, row, col));
                    me.expand_sel_for_merges();
                }
            }
            me.schedule_render();
        });
        remove_on_mouseup(mv, None);
    }

    fn start_resize(&self, (is_col, i): (bool, i64), e: &MouseEvent) {
        let start = if is_col { e.client_x() } else { e.client_y() } as f64;
        let orig = if is_col { self.col_w(i) } else { self.row_h(i) };
        self.snapshot();
        let doc = dom::document();
        let mv = self.on(&doc, "mousemove", move |me, ev| {
            let ev: MouseEvent = ev.unchecked_into();
            let d = if is_col { ev.client_x() } else { ev.client_y() } as f64 - start;
            let v = logic::resize_value(is_col, orig, d, me.z());
            me.with_sheet_mut(|s| {
                if is_col {
                    s.col_widths.insert(i, v);
                } else {
                    s.row_heights.insert(i, v);
                }
            });
            me.layout();
            me.schedule_render();
        });
        let w = self.weak();
        remove_on_mouseup(
            mv,
            Some(Box::new(move || {
                if let Some(i) = w.upgrade() {
                    if let Some(f) = &i.hooks.on_dirty {
                        f();
                    }
                }
            })),
        );
    }

    fn on_dbl_click(&self, e: MouseEvent) {
        let (x, y) = self.local_pos(&e);
        if let Some((true, i)) = self.resize_target(x, y) {
            self.auto_fit_col(i);
            return;
        }
        let (row, col) = self.hit(x, y);
        if row >= 0 && col >= 0 {
            self.select(row, col, false);
            self.start_edit(false, None, "cell");
        }
    }

    fn auto_fit_col(&self, c: i64) {
        let meas = el("span", "sc-measure", None);
        let _ = self.els().root.append_child(&meas);
        let mut w = 30.0f64;
        let cells: Vec<(i64, Cell)> = self.with_sheet(|s| {
            s.cells
                .iter()
                .filter_map(|(k, cell)| parse_key(k).filter(|&(_, cc)| cc == c).map(|(r, _)| (r, cell.clone())))
                .collect()
        });
        for (r, cell) in cells {
            let s = cell.s.clone().unwrap_or_default();
            let font = s.font.clone().filter(|f| !f.is_empty()).unwrap_or_else(|| self.0.default_font.0.clone());
            let size = s.size.filter(|x| *x != 0.0).unwrap_or(self.0.default_font.1);
            dom::set_style(&meas, "font-family", &style::css_font_family(Some(&font)));
            dom::set_style(&meas, "font-size", &px(style::font_px(size, 1.0)));
            dom::set_style(&meas, "font-weight", if s.bold == Some(true) { "700" } else { "400" });
            meas.set_text_content(Some(&self.display(r, c)));
            w = w.max(meas.offset_width() as f64 + 12.0);
        }
        meas.remove();
        self.mutate(|me| me.with_sheet_mut(|s| {
            s.col_widths.insert(c, w.min(600.0));
        }));
    }

    fn on_context_menu(&self, e: MouseEvent) {
        e.prevent_default();
        let s = self.0.sel.get().norm();
        let nr = s.r2 - s.r1 + 1;
        let nc = s.c2 - s.c1 + 1;
        let it = |label: &str, f: fn(&SheetEditor)| {
            let me = self.clone();
            MenuItem::new(label, move || f(&me))
        };
        let has_clip = self.0.clip.borrow().is_some();
        show_menu(
            &[
                it("Ausschneiden", |me| me.copy_to_clip(true)),
                it("Kopieren", |me| me.copy_to_clip(false)),
                it("Einfuegen", |me| me.paste_internal()).disabled(!has_clip),
                MenuItem::Sep,
                it(&format!("{} oberhalb einfuegen", logic::plural(nr, "Zeile", "Zeilen")), |me| me.insert_rows()),
                it(&format!("{} loeschen", logic::plural(nr, "Zeile", "Zeilen")), |me| me.delete_rows()),
                it(&format!("{} links einfuegen", logic::plural(nc, "Spalte", "Spalten")), |me| me.insert_cols()),
                it(&format!("{} loeschen", logic::plural(nc, "Spalte", "Spalten")), |me| me.delete_cols()),
                MenuItem::Sep,
                it("Inhalte loeschen", |me| {
                    let sel = me.0.sel.get();
                    me.mutate(|me| me.with_sheet_mut(|s| model::clear_range(s, &to_range(sel), Some(true))));
                }),
                it("Inhalte und Formate loeschen", |me| {
                    let sel = me.0.sel.get();
                    me.mutate(|me| me.with_sheet_mut(|s| model::clear_range(s, &to_range(sel), Some(false))));
                }),
                it("Nach unten ausfuellen (Strg+D)", |me| {
                    let sel = me.0.sel.get();
                    me.mutate(|me| me.with_sheet_mut(|s| model::fill_down(s, &to_range(sel))));
                }),
                MenuItem::Sep,
                it("Aufsteigend sortieren", |me| me.sort(true)),
                it("Absteigend sortieren", |me| me.sort(false)),
            ],
            e.client_x() as f64,
            e.client_y() as f64,
        );
    }

    // ---------- Zwischenablage ----------

    fn limited_sel(&self) -> Rect {
        logic::limited_sel(self.0.sel.get(), self.with_sheet(used))
    }

    fn copy_to_clip(&self, cut: bool) {
        let range = self.limited_sel();
        let data = self.with_sheet(|s| model::copy_range(s, &to_range(range)));
        let text = model::range_to_tsv(&data.rows, |i, j| self.display(range.r1 + i as i64, range.c1 + j as i64));
        let clip = Clip { data, text: text.clone(), cut: if cut { Some((self.si(), range)) } else { None } };
        *self.0.clip.borrow_mut() = Some(clip);
        // navigator.clipboard?.writeText(text) (Fehler: nur intern)
        let clipboard = get(&dom::window().navigator(), "clipboard");
        if !clipboard.is_undefined() && !clipboard.is_null() {
            if let Ok(f) = get(&clipboard, "writeText").dyn_into::<js_sys::Function>() {
                if let Ok(p) = f.call1(&clipboard, &JsValue::from_str(&text)) {
                    if let Ok(p) = p.dyn_into::<js_sys::Promise>() {
                        wasm_bindgen_futures::spawn_local(async move {
                            let _ = wasm_bindgen_futures::JsFuture::from(p).await;
                        });
                    }
                }
            }
        }
    }

    fn scroller_focused(&self) -> bool {
        dom::document()
            .active_element()
            .map(|a| a.is_same_node(Some(&self.els().scroller)))
            .unwrap_or(false)
    }

    fn handle_copy(&self, e: ClipboardEvent, cut: bool) {
        if !self.scroller_focused() || self.0.editing.borrow().is_some() {
            return;
        }
        e.prevent_default();
        self.copy_to_clip(cut);
        let text = self.0.clip.borrow().as_ref().map(|c| c.text.clone()).unwrap_or_default();
        if let Some(dt) = e.clipboard_data() {
            let _ = dt.set_data("text/plain", &text);
        }
    }

    fn handle_paste(&self, e: ClipboardEvent) {
        if !self.scroller_focused() || self.0.editing.borrow().is_some() {
            return;
        }
        e.prevent_default();
        let text = e.clipboard_data().and_then(|d| d.get_data("text/plain").ok()).unwrap_or_default();
        let same = self.0.clip.borrow().as_ref().map(|c| text.replace('\r', "") == c.text).unwrap_or(false);
        if same {
            self.paste_internal();
            return;
        }
        if text.is_empty() {
            return;
        }
        let rows = model::parse_tsv(&text);
        let (r, c) = self.0.active.get();
        self.mutate(|me| {
            me.with_sheet_mut(|s| {
                for (i, row) in rows.iter().enumerate() {
                    for (j, val) in row.iter().enumerate() {
                        let (rr, cc) = (r + i as i64, c + j as i64);
                        let p = model::parse_input(Some(val));
                        let old = cell_at(s, rr, cc).cloned();
                        let mut next = Cell {
                            s: old.as_ref().and_then(|o| o.s.clone()),
                            x: old.as_ref().and_then(|o| o.x.clone()),
                            v: if p.f.is_some() { None } else { p.v.clone() },
                            ..Default::default()
                        };
                        if p.f.is_some() {
                            next.f = p.f.clone();
                        }
                        if let Some(nf) = &p.num_fmt {
                            let mut st = old.as_ref().and_then(|o| o.s.clone()).unwrap_or_default();
                            st.num_fmt = Some(nf.to_string());
                            next.s = Some(st);
                        }
                        model::set_cell(s, rr, cc, next);
                    }
                }
            });
        });
    }

    fn paste_internal(&self) {
        let Some(clip) = self.0.clip.borrow().clone() else { return };
        let (r, c) = self.0.active.get();
        self.mutate(|me| {
            if let Some((si, range)) = clip.cut {
                {
                    let mut wb = me.0.wb.borrow_mut();
                    if let Some(src) = wb.sheets.get_mut(si) {
                        model::clear_range(src, &to_range(range), Some(false));
                    }
                }
                // Ausgeschnittene Formeln behalten ihre Bezuege
                let mut moved = clip.data.clone();
                moved.origin = model::Pos { row: r, col: c };
                me.with_sheet_mut(|s| model::paste_cells(s, &moved, r, c));
                *me.0.clip.borrow_mut() = None;
            } else {
                me.with_sheet_mut(|s| model::paste_cells(s, &clip.data, r, c));
            }
            let h = clip.data.rows.len() as i64;
            let w = clip.data.rows.first().map(|x| x.len() as i64).filter(|x| *x > 0).unwrap_or(1);
            me.0.sel.set(Rect::new(r, c, r + h - 1, c + w - 1));
        });
    }

    // ---------- Formatierung ----------

    /// Zellen der Auswahl (bei ganzen Zeilen/Spalten nur vorhandene).
    fn sel_cells(&self) -> Vec<(i64, i64)> {
        let full = self.0.sel.get().norm();
        if logic::sel_is_sparse(full) {
            return self.with_sheet(|s| cell_keys(s).into_iter().filter(|&(r, c)| full.contains(r, c)).collect());
        }
        let mut out = Vec::new();
        for r in full.r1..=full.r2 {
            for c in full.c1..=full.c2 {
                out.push((r, c));
            }
        }
        out
    }

    fn set_style(&self, value: StyleVal) {
        let cells = self.sel_cells();
        self.mutate(|me| {
            me.with_sheet_mut(|s| {
                for (r, c) in cells {
                    let cell = cell_at(s, r, c).cloned();
                    let mut st = cell.as_ref().and_then(|x| x.s.clone()).unwrap_or_default();
                    value.apply(&mut st);
                    let mut next = cell.unwrap_or_default();
                    next.s = Some(st);
                    model::set_cell(s, r, c, next);
                }
            })
        });
    }

    fn toggle_style(&self, key: StyleKey) {
        let (r, c) = self.0.active.get();
        let cur = self.with_sheet(|s| {
            cell_at(s, r, c)
                .and_then(|x| x.s.as_ref())
                .map(|st| match key {
                    StyleKey::Bold => st.bold == Some(true),
                    StyleKey::Italic => st.italic == Some(true),
                    StyleKey::Wrap => st.wrap == Some(true),
                })
                .unwrap_or(false)
        });
        self.set_style(match key {
            StyleKey::Bold => StyleVal::Bold(!cur),
            StyleKey::Italic => StyleVal::Italic(!cur),
            StyleKey::Wrap => StyleVal::Wrap(!cur),
        });
    }

    fn clear_style(&self) {
        let cells = self.sel_cells();
        self.mutate(|me| {
            me.with_sheet_mut(|s| {
                for (r, c) in cells {
                    if let Some(cell) = cell_at(s, r, c).cloned() {
                        let mut next = cell;
                        next.s = Some(Default::default());
                        model::set_cell(s, r, c, next);
                    }
                }
            })
        });
    }

    fn toggle_merge(&self) {
        let s = self.0.sel.get().norm();
        let m = self.with_sheet(|sh| model::merge_at(sh, s.r1, s.c1).map(to_rect));
        if m == Some(s) {
            self.mutate(|me| me.with_sheet_mut(|sh| model::unmerge_range(sh, &to_range(s))));
            return;
        }
        // JS: Die Rueckfrage steht innerhalb von mutate; bei Abbruch entsteht trotzdem ein
        // (leerer) Rueckgaengig-Punkt und die Ansicht wird neu gezeichnet.
        self.mutate(|me| {
            let filled = me.with_sheet(|sh| {
                sh.cells.iter().any(|(k, cell)| {
                    parse_key(k).map(|(r, c)| s.contains(r, c) && !(r == s.r1 && c == s.c1)).unwrap_or(false)
                        && cell.v.is_some()
                })
            });
            if filled && !confirm("Beim Verbinden bleibt nur der Inhalt der linken oberen Zelle erhalten. Fortfahren?") {
                return;
            }
            me.with_sheet_mut(|sh| model::merge_range(sh, &to_range(s)));
        });
    }

    fn set_frozen(&self, rows: i64, cols: i64) {
        self.mutate(|me| me.with_sheet_mut(|s| s.frozen = model::Frozen { rows, cols }));
        self.els().scroller.scroll_to_with_x_and_y(0.0, 0.0);
    }

    // ---------- Zeilen und Spalten ----------

    fn insert_rows(&self) {
        let s = self.0.sel.get().norm();
        let n = (s.r2 - s.r1 + 1).min(1000);
        let si = self.si();
        self.mutate(|me| model::insert_delete(&mut me.0.wb.borrow_mut(), si, "row", s.r1, n));
    }

    fn delete_rows(&self) {
        let s = self.0.sel.get().norm();
        let si = self.si();
        self.mutate(|me| model::insert_delete(&mut me.0.wb.borrow_mut(), si, "row", s.r1, -(s.r2 - s.r1 + 1)));
        self.select(s.r1, self.0.active.get().1, false);
    }

    fn insert_cols(&self) {
        let s = self.0.sel.get().norm();
        let n = (s.c2 - s.c1 + 1).min(200);
        let si = self.si();
        self.mutate(|me| model::insert_delete(&mut me.0.wb.borrow_mut(), si, "col", s.c1, n));
    }

    fn delete_cols(&self) {
        let s = self.0.sel.get().norm();
        let si = self.si();
        self.mutate(|me| model::insert_delete(&mut me.0.wb.borrow_mut(), si, "col", s.c1, -(s.c2 - s.c1 + 1)));
        self.select(self.0.active.get().0, s.c1, false);
    }

    // ---------- Sortieren und Filter ----------

    /// Bereich zum Sortieren: Auswahl, sonst der Datenblock ohne Kopfzeile.
    fn sort_range_for(&self) -> Rect {
        let lim = self.limited_sel();
        let looks = self.looks_like_header();
        self.with_sheet(|s| {
            logic::sort_range_for(lim, used(s), s.filter.as_ref().map(|f| (f.row, f.c1, f.c2)), s.frozen.rows, looks)
        })
    }

    fn looks_like_header(&self) -> bool {
        let ac = self.0.active.get().1;
        self.with_sheet(|s| {
            let kind = |r: i64, c: i64| match cell_at(s, r, c).and_then(|x| x.v.as_ref()) {
                None => logic::Kind::Empty,
                Some(CellValue::Str(_)) => logic::Kind::Text,
                Some(_) => logic::Kind::Other,
            };
            let cols = used(s).1;
            let first: Vec<logic::Kind> = (0..cols).map(|c| kind(0, c)).collect();
            logic::looks_like_header(&first, kind(1, ac))
        })
    }

    fn sort(&self, asc: bool) {
        let range = self.sort_range_for();
        if range.r2 <= range.r1 {
            return;
        }
        let col = self.0.active.get().1;
        self.mutate(|me| {
            // sortRange liest alle Sortierwerte vor dem Umstellen; daher auf einer Kopie
            // sortieren (die Werte kommen aus der unveraenderten Mappe) und dann uebernehmen.
            let name = me.sheet_name();
            let mut copy = me.with_sheet(|s| s.clone());
            model::sort_range(&mut copy, &to_range(range), col, asc, |r, c| me.value(&name, r, c));
            me.with_sheet_mut(|s| *s = copy);
        });
    }

    fn toggle_filter(&self) {
        let lim = self.limited_sel();
        self.mutate(|me| {
            me.with_sheet_mut(|s| {
                if s.filter.is_some() {
                    s.filter = None;
                    s.hidden_rows = Default::default();
                    return;
                }
                let (row, c1, c2) = logic::new_filter_range(lim, used(s).1);
                s.filter = Some(model::Filter { row, c1, c2, hidden: Default::default() });
            })
        });
    }

    fn open_filter_menu(&self, col: i64, x: f64, y: f64) {
        let (frow, rows, hidden) = self.with_sheet(|s| {
            let f = s.filter.as_ref().unwrap();
            (f.row, used(s).0, f.hidden.get(&col).cloned().unwrap_or_default())
        });
        let mut list: Vec<String> = Vec::new();
        for r in frow + 1..rows {
            let v = self.display(r, col);
            if !list.contains(&v) {
                list.push(v);
            }
        }
        list.sort_by(|a, b| logic::locale_compare_de_numeric(a, b));

        let pop = dom::div("popup-menu sheet-filter-pop");
        let head = dom::div("sheet-filter-head");
        let all = el("button", "sheet-btn", Some("Alle"));
        let none = el("button", "sheet-btn", Some("Keine"));
        let _ = head.append_child(&all);
        let _ = head.append_child(&none);
        let _ = pop.append_child(&head);
        let bx = dom::div("sheet-filter-list");
        let mut checks: Vec<(String, HtmlInputElement)> = Vec::new();
        for v in list {
            let lab = el("label", "", None);
            let cb: HtmlInputElement = el("input", "", None).unchecked_into();
            cb.set_type("checkbox");
            cb.set_checked(!hidden.contains(&v));
            let _ = lab.append_child(&cb);
            let txt = format!(" {}", if v.is_empty() { "(Leer)" } else { v.as_str() });
            let _ = lab.append_child(&dom::document().create_text_node(&txt));
            let _ = bx.append_child(&lab);
            checks.push((v, cb));
        }
        let _ = pop.append_child(&bx);
        let checks = Rc::new(checks);
        {
            let ch = checks.clone();
            on(&all, "click", move |_| ch.iter().for_each(|(_, cb)| cb.set_checked(true))).forget();
            let ch = checks.clone();
            on(&none, "click", move |_| ch.iter().for_each(|(_, cb)| cb.set_checked(false))).forget();
        }
        let actions = dom::div("sheet-filter-head");
        let ok = el("button", "sheet-btn primary", Some("OK"));
        let cancel = el("button", "sheet-btn", Some("Abbrechen"));
        let _ = actions.append_child(&ok);
        let _ = actions.append_child(&cancel);
        let _ = pop.append_child(&actions);
        dom::set_style(&pop, "left", &px(x));
        dom::set_style(&pop, "top", &px(y));
        let _ = dom::body().append_child(&pop);

        let outside: Rc<RefCell<Option<Listener>>> = Rc::new(RefCell::new(None));
        let close: Rc<dyn Fn()> = {
            let (pop, outside) = (pop.clone(), outside.clone());
            Rc::new(move || {
                pop.remove();
                if let Some(l) = outside.borrow_mut().take() {
                    l.remove();
                }
            })
        };
        {
            let (pop, outside, close) = (pop.clone(), outside.clone(), close.clone());
            dom::set_timeout(0, move || {
                let pop2 = pop.clone();
                let close2 = close.clone();
                let l = dom::on_capture(&dom::document(), "mousedown", move |ev| {
                    let inside = ev
                        .target()
                        .and_then(|t| t.dyn_into::<web_sys::Node>().ok())
                        .map(|n| pop2.contains(Some(&n)))
                        .unwrap_or(false);
                    if !inside {
                        close2();
                    }
                });
                *outside.borrow_mut() = Some(l);
            });
        }
        {
            let close = close.clone();
            on(&cancel, "click", move |_| close()).forget();
        }
        self.on(&ok, "click", move |me, _| {
            close();
            let hidden_now: Vec<String> = checks.iter().filter(|(_, cb)| !cb.checked()).map(|(v, _)| v.clone()).collect();
            me.mutate(|me| {
                me.with_sheet_mut(|s| {
                    if let Some(f) = s.filter.as_mut() {
                        f.hidden.insert(col, hidden_now);
                    }
                })
            });
        })
        .forget();
    }

    // ---------- Suchen und Ersetzen ----------

    fn open_search(&self, replace: bool) {
        let e = self.els();
        dom::set_style(&e.search_bar, "display", "flex");
        let _ = if replace { e.replace_input.focus() } else { e.find_input.focus() };
        e.find_input.select();
    }

    fn find_next(&self) -> bool {
        let e = self.els();
        let q = e.find_input.value().to_lowercase();
        if q.is_empty() {
            return false;
        }
        let keys = self.with_sheet(cell_keys);
        for (r, c) in logic::search_order(keys, self.0.active.get()) {
            if self.display(r, c).to_lowercase().contains(&q) {
                self.0.search_match.set(Some((r, c)));
                self.select(r, c, false);
                e.search_info.set_text_content(Some(&model::addr(r, c)));
                return true;
            }
        }
        self.0.search_match.set(None);
        e.search_info.set_text_content(Some("Nicht gefunden"));
        self.render();
        false
    }

    fn replace_in(&self, cell: Option<&Cell>) -> Option<Cell> {
        let cell = cell?;
        if cell.f.is_some() || cell.v.is_none() {
            return None;
        }
        let e = self.els();
        let text = model::input_text(Some(cell));
        let replaced = logic::replace_all_ci(&text, &e.find_input.value(), &e.replace_input.value())?;
        let p = model::parse_input(Some(&replaced));
        let mut next = cell.clone();
        next.v = if p.f.is_some() { Some(CellValue::Str(text)) } else { p.v };
        Some(next)
    }

    fn replace_one(&self) {
        let (r, c) = self.0.active.get();
        let next = self.with_sheet(|s| self.replace_in(cell_at(s, r, c)));
        if let Some(next) = next {
            self.mutate(|me| me.with_sheet_mut(|s| model::set_cell(s, r, c, next)));
        }
        self.find_next();
    }

    fn replace_all(&self) {
        if self.els().find_input.value().is_empty() {
            return;
        }
        let mut n = 0;
        self.mutate(|me| {
            let changes: Vec<((i64, i64), Cell)> = me.with_sheet(|s| {
                s.cells
                    .iter()
                    .filter_map(|(k, cell)| Some((parse_key(k)?, me.replace_in(Some(cell))?)))
                    .collect()
            });
            n = changes.len();
            me.with_sheet_mut(|s| {
                for ((r, c), next) in changes {
                    model::set_cell(s, r, c, next);
                }
            });
        });
        self.els().search_info.set_text_content(Some(&format!("{n} ersetzt")));
    }
}

// ---------------------------------------------------------------- Stil-Aenderungen

#[derive(Clone, Copy)]
enum StyleKey {
    Bold,
    Italic,
    Wrap,
}

/// `setStyle(prop, value)`: `None`/`false` entfernt die Eigenschaft.
#[derive(Clone)]
enum StyleVal {
    Bold(bool),
    Italic(bool),
    Wrap(bool),
    Font(Option<String>),
    Size(Option<f64>),
    Color(Option<String>),
    Fill(Option<String>),
    Align(Option<String>),
    Valign(Option<String>),
    NumFmt(Option<String>),
}

impl StyleVal {
    fn apply(&self, s: &mut model::Style) {
        let b = |v: bool| if v { Some(true) } else { None };
        match self {
            StyleVal::Bold(v) => s.bold = b(*v),
            StyleVal::Italic(v) => s.italic = b(*v),
            StyleVal::Wrap(v) => s.wrap = b(*v),
            StyleVal::Font(v) => s.font = v.clone(),
            StyleVal::Size(v) => s.size = *v,
            StyleVal::Color(v) => s.color = v.clone(),
            StyleVal::Fill(v) => s.fill = v.clone(),
            StyleVal::Align(v) => s.align = v.clone(),
            StyleVal::Valign(v) => s.valign = v.clone(),
            StyleVal::NumFmt(v) => s.num_fmt = v.clone(),
        }
    }
}

// ---------------------------------------------------------------- DOM

fn build_dom() -> Els {
    let root = dom::div("sheet-editor");
    let tb = dom::div("sheet-toolbar");
    let _ = root.append_child(&tb);
    let font_sel: HtmlSelectElement = el("select", "sheet-select sheet-font", None).unchecked_into();
    let size_sel: HtmlSelectElement = el("select", "sheet-select sheet-size", None).unchecked_into();
    let fmt_sel: HtmlSelectElement = el("select", "sheet-select", None).unchecked_into();

    // Bearbeitungsleiste
    let fb = dom::div("sheet-formula-bar");
    let name_box: HtmlInputElement = el("input", "sheet-namebox", None).unchecked_into();
    let _ = fb.append_child(&name_box);
    let _ = fb.append_child(&el("span", "sheet-fx", Some("fx")));
    let formula_input: HtmlInputElement = el("input", "sheet-formula-input", None).unchecked_into();
    let _ = fb.append_child(&formula_input);
    let _ = root.append_child(&fb);

    // Suchleiste
    let search_bar = dom::div("sheet-search");
    let find_input: HtmlInputElement = el("input", "", None).unchecked_into();
    let replace_input: HtmlInputElement = el("input", "", None).unchecked_into();
    let search_info = el("span", "sheet-search-info", None);
    let _ = root.append_child(&search_bar);

    // Raster
    let wrap = dom::div("sheet-grid");
    let mut layers = Vec::new();
    for name in LAYERS {
        let clip = dom::div(&format!("sheet-clip sheet-clip-{name}"));
        let inner = dom::div("sheet-layer");
        let _ = clip.append_child(&inner);
        let _ = wrap.append_child(&clip);
        layers.push((clip, inner));
    }
    let _ = wrap.append_child(&dom::div("sheet-corner-head"));
    let scroller = dom::div("sheet-scroller");
    scroller.set_tab_index(0);
    let spacer = dom::div("sheet-spacer");
    let _ = scroller.append_child(&spacer);
    let _ = wrap.append_child(&scroller);
    let editor: HtmlInputElement = el("input", "sheet-cell-editor", None).unchecked_into();
    let _ = wrap.append_child(&editor);
    let _ = root.append_child(&wrap);

    // Blatt-Reiter und Statuszeile
    let bottom = dom::div("sheet-bottom");
    let tabs_el = dom::div("sheet-tabs");
    let status_el = dom::div("sheet-status");
    let _ = bottom.append_child(&tabs_el);
    let _ = bottom.append_child(&status_el);
    let _ = root.append_child(&bottom);

    // Platzhalter fuer Fett/Kursiv (werden in build() durch die echten Knoepfe ersetzt)
    let bold_btn = dom::div("");
    let italic_btn = dom::div("");
    let _ = tb.append_child(&bold_btn);
    let _ = tb.append_child(&italic_btn);
    bold_btn.remove();
    italic_btn.remove();

    Els {
        root,
        bold_btn,
        italic_btn,
        font_sel,
        size_sel,
        fmt_sel,
        name_box,
        formula_input,
        search_bar,
        find_input,
        replace_input,
        search_info,
        wrap,
        layers,
        scroller,
        spacer,
        editor,
        tabs_el,
        status_el,
    }
}

impl Els {
    fn bold_btn_live(&self) -> HtmlElement {
        dom::query(&self.root, ".sheet-btn.b").unwrap_or_else(|| self.bold_btn.clone())
    }
    fn italic_btn_live(&self) -> HtmlElement {
        dom::query(&self.root, ".sheet-btn.i").unwrap_or_else(|| self.italic_btn.clone())
    }
}

fn has_option(sel: &HtmlSelectElement, value: &str) -> bool {
    let opts = sel.options();
    (0..opts.length()).any(|i| {
        opts.item(i)
            .and_then(|o| o.dyn_into::<HtmlOptionElement>().ok())
            .map(|o| o.value() == value)
            .unwrap_or(false)
    })
}

/// mousemove-Listener beim naechsten mouseup entfernen (plus optionaler Abschluss).
fn remove_on_mouseup(mv: Listener, then: Option<Box<dyn Fn()>>) {
    let state: Rc<RefCell<(Option<Listener>, Option<Listener>)>> = Rc::new(RefCell::new((Some(mv), None)));
    let st2 = state.clone();
    let up = on(&dom::document(), "mouseup", move |_| {
        let (a, b) = {
            let mut s = st2.borrow_mut();
            (s.0.take(), s.1.take())
        };
        if let Some(a) = a {
            a.remove();
        }
        if let Some(b) = b {
            b.remove();
        }
        if let Some(f) = &then {
            f();
        }
    });
    state.borrow_mut().1 = Some(up);
}

/// Zahl wie `String(n)` in JS.
fn n(x: f64) -> String {
    formula::jsnum::num_to_string(x)
}
fn px(x: f64) -> String {
    format!("{}px", n(x))
}
