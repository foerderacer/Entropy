import { describe, it, expect } from 'vitest';

function generateGantt(title, dateFormat, sections) {
  const lines = ['gantt', `  title ${title}`, `  dateFormat ${dateFormat}`];
  for (const section of sections) {
    lines.push(`  section ${section.name}`);
    for (const task of section.tasks) {
      const parts = [task.name, ' :'];
      if (task.status) parts.push(task.status + ',');
      parts.push(task.start + ',');
      parts.push(task.duration);
      lines.push('    ' + parts.join(' '));
    }
  }
  return lines.join('\n');
}

describe('gantt-wizard', () => {
  it('erzeugt gueltige Gantt-Syntax mit Titel', () => {
    const code = generateGantt('Projekt', 'YYYY-MM-DD', []);
    expect(code).toContain('gantt');
    expect(code).toContain('title Projekt');
    expect(code).toContain('dateFormat YYYY-MM-DD');
  });

  it('erzeugt Abschnitte mit Aufgaben', () => {
    const code = generateGantt('Test', 'YYYY-MM-DD', [{
      name: 'Phase 1',
      tasks: [{ name: 'Design', status: 'done', start: '2024-01-01', duration: '5d' }],
    }]);
    expect(code).toContain('section Phase 1');
    expect(code).toContain('Design');
    expect(code).toContain('done,');
    expect(code).toContain('5d');
  });

  it('Aufgaben ohne Status lassen Status weg', () => {
    const code = generateGantt('Test', 'YYYY-MM-DD', [{
      name: 'Phase',
      tasks: [{ name: 'Task', status: '', start: '2024-01-01', duration: '3d' }],
    }]);
    expect(code).not.toContain('done');
    expect(code).not.toContain('active');
    expect(code).toContain('Task');
  });

  it('unterstuetzt after-Syntax fuer Abhaengigkeiten', () => {
    const code = generateGantt('Test', 'YYYY-MM-DD', [{
      name: 'Phase',
      tasks: [
        { name: 'A', status: 'done', start: '2024-01-01', duration: '5d' },
        { name: 'B', status: 'active', start: 'after A', duration: '3d' },
      ],
    }]);
    expect(code).toContain('after A');
  });

  it('mehrere Abschnitte werden korrekt erzeugt', () => {
    const code = generateGantt('Multi', 'YYYY-MM-DD', [
      { name: 'Phase 1', tasks: [{ name: 'T1', status: '', start: '2024-01-01', duration: '5d' }] },
      { name: 'Phase 2', tasks: [{ name: 'T2', status: '', start: '2024-02-01', duration: '10d' }] },
    ]);
    expect(code).toContain('section Phase 1');
    expect(code).toContain('section Phase 2');
  });

  it('unterstuetzt kritische Aufgaben', () => {
    const code = generateGantt('Test', 'YYYY-MM-DD', [{
      name: 'Phase',
      tasks: [{ name: 'Deadline', status: 'crit', start: '2024-01-01', duration: '1d' }],
    }]);
    expect(code).toContain('crit,');
  });
});
