export function toggleCheckboxLine(text) {
  if (/^\s*[-*+]\s+\[x\]/i.test(text)) return text.replace(/\[x\]/i, '[ ]');
  if (/^\s*[-*+]\s+\[ \]/.test(text)) return text.replace('[ ]', '[x]');
  return text;
}

export function toggleCheckboxInDocument(content, lineIndex) {
  const lines = content.split('\n');
  if (lineIndex < 0 || lineIndex >= lines.length) return content;

  const line = lines[lineIndex];
  const toggled = toggleCheckboxLine(line);
  if (toggled === line) return content;

  lines[lineIndex] = toggled;
  return lines.join('\n');
}
