// Kleines Popup-Menue fuer Viewer, Tabellen-Editor, Notebook-Baum und Reiter.
// items: [{ label, action, disabled, shortcut, color, submenu }] oder '-' als Trenner.
// submenu: Liste gleicher Eintraege, oeffnet sich beim Darueberfahren rechts daneben.

let current = null;
let sub = null;

function closeSub() {
  if (sub) {
    sub.remove();
    sub = null;
  }
}

export function closeMenu() {
  closeSub();
  if (current) {
    current.remove();
    current = null;
    document.removeEventListener('mousedown', onOutside, true);
    document.removeEventListener('keydown', onKey, true);
  }
}

function onOutside(e) {
  if (current && !current.contains(e.target) && !(sub && sub.contains(e.target))) closeMenu();
}

function onKey(e) {
  if (e.key === 'Escape') { e.stopPropagation(); closeMenu(); }
}

function build(items, isSub) {
  const menu = document.createElement('div');
  menu.className = 'popup-menu' + (isSub ? ' popup-submenu' : '');
  for (const item of items) {
    if (item === '-') {
      const sep = document.createElement('div');
      sep.className = 'popup-menu-sep';
      menu.appendChild(sep);
      continue;
    }
    const el = document.createElement('div');
    el.className = 'popup-menu-item' + (item.disabled ? ' disabled' : '');
    if (item.color) {
      const dot = document.createElement('span');
      dot.className = 'popup-menu-swatch';
      dot.style.background = item.color;
      el.appendChild(dot);
    }
    const label = document.createElement('span');
    label.textContent = item.label;
    el.appendChild(label);
    if (item.shortcut) {
      const sc = document.createElement('span');
      sc.className = 'popup-menu-shortcut';
      sc.textContent = item.shortcut;
      el.appendChild(sc);
    }
    if (item.submenu && !item.disabled) {
      el.classList.add('has-sub');
      const arrow = document.createElement('span');
      arrow.className = 'popup-menu-shortcut';
      arrow.textContent = '▸';
      el.appendChild(arrow);
      el.addEventListener('mouseenter', () => openSub(el, item.submenu));
      el.addEventListener('click', () => openSub(el, item.submenu));
    } else {
      if (!isSub) el.addEventListener('mouseenter', closeSub);
      if (!item.disabled) {
        el.addEventListener('click', () => {
          closeMenu();
          item.action?.();
        });
      }
    }
    menu.appendChild(el);
  }
  return menu;
}

function openSub(anchor, items) {
  closeSub();
  const menu = build(items, true);
  const r = anchor.getBoundingClientRect();
  menu.style.left = r.right - 2 + 'px';
  menu.style.top = r.top - 4 + 'px';
  document.body.appendChild(menu);
  const rect = menu.getBoundingClientRect();
  if (rect.right > window.innerWidth) menu.style.left = Math.max(0, r.left - rect.width + 2) + 'px';
  if (rect.bottom > window.innerHeight) menu.style.top = Math.max(0, window.innerHeight - rect.height - 4) + 'px';
  sub = menu;
}

export function showMenu(items, x, y) {
  closeMenu();
  const menu = build(items, false);
  menu.style.left = x + 'px';
  menu.style.top = y + 'px';
  document.body.appendChild(menu);
  const rect = menu.getBoundingClientRect();
  if (rect.right > window.innerWidth) menu.style.left = Math.max(0, window.innerWidth - rect.width - 4) + 'px';
  if (rect.bottom > window.innerHeight) menu.style.top = Math.max(0, window.innerHeight - rect.height - 4) + 'px';
  current = menu;
  setTimeout(() => {
    document.addEventListener('mousedown', onOutside, true);
    document.addEventListener('keydown', onKey, true);
  });
  return menu;
}

/** Zeigt ein Menue unterhalb eines Elements. */
export function showMenuAt(anchor, items) {
  const r = anchor.getBoundingClientRect();
  return showMenu(items, r.left, r.bottom + 2);
}
