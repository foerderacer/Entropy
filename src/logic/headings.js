export function extractHeadings(source) {
  const lines = source.split('\n');
  const found = [];
  let fenced = false;

  for (let i = 0; i < lines.length; i++) {
    const line = lines[i];
    if (/^\s*(```|~~~)/.test(line)) {
      fenced = !fenced;
      continue;
    }
    if (fenced) continue;
    const match = /^(#{1,6})\s+(.+?)\s*#*\s*$/.exec(line);
    if (match) {
      found.push({ level: match[1].length, title: match[2], line: i });
    }
  }
  return found;
}
