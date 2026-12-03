import { register, execute } from '../command-bus.js';
import { extractHeadings } from '../logic/headings.js';
import { getSetting, setSetting } from './settings.js';

let tocPanel;
let tocList;
let tocFilter;
let visible = false;

export function initToc() {
  tocPanel = document.createElement('div');
  tocPanel.id = 'toc-panel';
  tocPanel.className = 'toc-panel side-panel';
  updateSideClass();

  if (!getSetting('tocVisible')) {
    tocPanel.style.display = 'none';
  } else {
    visible = true;
  }

  const header = document.createElement('div');
  header.className = 'side-panel-header';

  const title = document.createElement('span');
  title.textContent = 'Inhaltsverzeichnis';
  header.appendChild(title);

  const closeBtn = document.createElement('button');
  closeBtn.textContent = '×';
  closeBtn.className = 'side-panel-close';
  closeBtn.addEventListener('click', () => execute('toc:toggle'));
  header.appendChild(closeBtn);

  tocFilter = document.createElement('input');
  tocFilter.type = 'text';
  tocFilter.placeholder = 'Filtern...';
  tocFilter.className = 'side-panel-filter';
  tocFilter.addEventListener('input', () => filterList(tocFilter.value));

  tocList = document.createElement('ul');
  tocList.className = 'toc-list';

  tocPanel.appendChild(header);
  tocPanel.appendChild(tocFilter);
  tocPanel.appendChild(tocList);

  insertTocPanel();

  register('toc:toggle', async () => {
    visible = !visible;
    tocPanel.style.display = visible ? 'flex' : 'none';
    setSetting('tocVisible', visible);
    if (visible) {
      await refreshToc();
      tocFilter.focus();
    }
  });

  register('toc:refresh', async () => {
    if (visible) await refreshToc();
  });

  register('toc:set-side', async (side) => {
    setSetting('tocSide', side);
    updateSideClass();
    repositionTocPanel();
  });
}

function updateSideClass() {
  if (!tocPanel) return;
  const side = getSetting('tocSide') || 'right';
  tocPanel.classList.remove('toc-left', 'toc-right');
  tocPanel.classList.add(side === 'left' ? 'toc-left' : 'toc-right');
}

function insertTocPanel() {
  const workspace = document.getElementById('doc-column') || document.getElementById('workspace');
  if (!workspace) return;
  const side = getSetting('tocSide') || 'right';
  if (side === 'left') {
    workspace.parentNode.insertBefore(tocPanel, workspace);
  } else {
    workspace.parentNode.insertBefore(tocPanel, workspace.nextSibling);
  }
}

function repositionTocPanel() {
  const workspace = document.getElementById('doc-column') || document.getElementById('workspace');
  if (!workspace || !tocPanel) return;
  tocPanel.remove();
  const side = getSetting('tocSide') || 'right';
  if (side === 'left') {
    workspace.parentNode.insertBefore(tocPanel, workspace);
  } else {
    workspace.parentNode.insertBefore(tocPanel, workspace.nextSibling);
  }
}

async function refreshToc() {
  const content = await execute('editor:get-content');
  const headings = extractHeadings(content);
  renderTocList(headings);
}

function renderTocList(headings) {
  tocList.innerHTML = '';
  if (!headings.length) {
    const li = document.createElement('li');
    li.textContent = 'Keine Ueberschriften.';
    li.className = 'toc-empty';
    tocList.appendChild(li);
    return;
  }

  const minLevel = Math.min(...headings.map(h => h.level));
  for (const h of headings) {
    const li = document.createElement('li');
    li.style.paddingLeft = `${(h.level - minLevel) * 16}px`;
    li.textContent = h.title;
    li.dataset.line = h.line;
    li.className = 'toc-item';
    li.addEventListener('click', () => {
      execute('editor:goto-line', h.line);
    });
    tocList.appendChild(li);
  }
}

function filterList(query) {
  const lower = query.toLowerCase();
  for (const li of tocList.children) {
    if (li.classList.contains('toc-empty')) continue;
    li.style.display = li.textContent.toLowerCase().includes(lower) ? '' : 'none';
  }
}
