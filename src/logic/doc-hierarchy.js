export function extractRelatedDocuments(source) {
  const targets = (line) => {
    const found = [];
    const linkRegex = /\(([^)\s]+\.mds?)\)/gi;
    let match;
    while ((match = linkRegex.exec(line)) !== null) {
      const target = match[1];
      if (!/^[a-z][a-z0-9+.-]*:/i.test(target)) found.push(target);
    }
    return found;
  };

  const explicit = (label) => {
    const re = new RegExp(`\\*\\*${label}:?\\*\\*([^\\n]*)`, 'i');
    const match = re.exec(source.slice(0, 2000));
    return match ? targets(match[1]) : [];
  };

  const parents = explicit('Eltern');
  const children = explicit('Kinder');
  if (parents.length || children.length) return { parents, children };

  const fallback = { parents: [], children: [] };
  const seen = new Set();
  const linkRegex = /\]\(([^)\s]+\.mds?)\)/gi;
  let match;
  while ((match = linkRegex.exec(source)) !== null) {
    const target = match[1];
    if (/^[a-z][a-z0-9+.-]*:/i.test(target)) continue;
    if (seen.has(target)) continue;
    seen.add(target);
    (target.startsWith('../') ? fallback.parents : fallback.children).push(target);
  }
  return fallback;
}
