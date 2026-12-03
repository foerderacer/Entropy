// Kleines Popup-Menue fuer Viewer, Tabellen-Editor und Notebook-Baum.
// items: [{ label, action, disabled, shortcut }] oder '-' als Trenner.

let current = null;

export function closeMenu() {
  if (current) {
    current.remove();
    current = null;
    document.removeEventListener('mousedown', onOutside, true);
    document.removeEventListener('keydown', onKey, true);
  }
}

function onOutside(e) {
  if (current && !current.contains(e.target)) closeMenu();
}

function onKey(e) {
  if (e.key === 'Escape') { e.stopPropagation(); closeMenu(); }
}

export function showMenu(items, x, y) {
  closeMenu();
  const menu = document.createElement('div');
  menu.className = 'popup-menu';
  for (const item of items) {
    if (item === '-') {
      const sep = document.createElement('div');
      sep.className = 'popup-menu-sep';
      menu.appendChild(sep);
      continue;
    }
    const el = document.createElement('div');
    el.className = 'popup-menu-item' + (item.disabled ? ' disabled' : '');
    el.textContent = item.label;
    if (item.shortcut) {
      const sc = document.createElement('span');
      sc.className = 'popup-menu-shortcut';
      sc.textContent = item.shortcut;
      el.appendChild(sc);
    }
    if (!item.disabled) {
      el.addEventListener('click', () => {
        closeMenu();
        item.action?.();
      });
    }
    menu.appendChild(el);
  }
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
