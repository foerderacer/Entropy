import { describe, it, expect } from 'vitest';

const NODE_TYPES = [
  { id: 'process', shape: (id, text) => `${id}[${text}]` },
  { id: 'decision', shape: (id, text) => `${id}{${text}}` },
  { id: 'start-end', shape: (id, text) => `${id}([${text}])` },
  { id: 'io', shape: (id, text) => `${id}[/${text}/]` },
  { id: 'subroutine', shape: (id, text) => `${id}[[${text}]]` },
];

function generateFlowchart(direction, nodes, connections) {
  const lines = [`flowchart ${direction}`];
  for (const node of nodes) {
    const nt = NODE_TYPES.find(t => t.id === node.type) || NODE_TYPES[0];
    lines.push('  ' + nt.shape(node.id, node.text));
  }
  for (const conn of connections) {
    if (conn.label) {
      lines.push(`  ${conn.from} -->|${conn.label}| ${conn.to}`);
    } else {
      lines.push(`  ${conn.from} --> ${conn.to}`);
    }
  }
  return lines.join('\n');
}

describe('flowchart-wizard', () => {
  it('erzeugt gueltige Flowchart-Syntax', () => {
    const code = generateFlowchart('TD',
      [{ id: 'A', text: 'Start', type: 'start-end' }],
      []
    );
    expect(code).toContain('flowchart TD');
    expect(code).toContain('A([Start])');
  });

  it('erzeugt Entscheidungs-Knoten als Raute', () => {
    const code = generateFlowchart('TD',
      [{ id: 'B', text: 'Ja oder Nein?', type: 'decision' }],
      []
    );
    expect(code).toContain('B{Ja oder Nein?}');
  });

  it('erzeugt Verbindungen mit Beschriftung', () => {
    const code = generateFlowchart('LR',
      [{ id: 'A', text: 'Start', type: 'start-end' }, { id: 'B', text: 'Ende', type: 'start-end' }],
      [{ from: 'A', to: 'B', label: 'weiter' }]
    );
    expect(code).toContain('A -->|weiter| B');
  });

  it('erzeugt Verbindungen ohne Beschriftung', () => {
    const code = generateFlowchart('TD',
      [{ id: 'A', text: 'X', type: 'process' }, { id: 'B', text: 'Y', type: 'process' }],
      [{ from: 'A', to: 'B', label: '' }]
    );
    expect(code).toContain('A --> B');
    expect(code).not.toContain('-->|');
  });

  it('erzeugt Entscheidungsbaum mit Ja/Nein', () => {
    const nodes = [
      { id: 'A', text: 'Start', type: 'start-end' },
      { id: 'B', text: 'Bedingung?', type: 'decision' },
      { id: 'C', text: 'Aktion A', type: 'process' },
      { id: 'D', text: 'Aktion B', type: 'process' },
    ];
    const conns = [
      { from: 'A', to: 'B', label: '' },
      { from: 'B', to: 'C', label: 'Ja' },
      { from: 'B', to: 'D', label: 'Nein' },
    ];
    const code = generateFlowchart('TD', nodes, conns);
    expect(code).toContain('B{Bedingung?}');
    expect(code).toContain('B -->|Ja| C');
    expect(code).toContain('B -->|Nein| D');
  });

  it('unterstuetzt alle Richtungen', () => {
    for (const dir of ['TD', 'LR', 'BT', 'RL']) {
      const code = generateFlowchart(dir, [{ id: 'A', text: 'X', type: 'process' }], []);
      expect(code).toContain(`flowchart ${dir}`);
    }
  });

  it('erzeugt IO-Knoten', () => {
    const code = generateFlowchart('TD',
      [{ id: 'A', text: 'Eingabe', type: 'io' }],
      []
    );
    expect(code).toContain('A[/Eingabe/]');
  });

  it('erzeugt Unterprogramm-Knoten', () => {
    const code = generateFlowchart('TD',
      [{ id: 'A', text: 'Sub', type: 'subroutine' }],
      []
    );
    expect(code).toContain('A[[Sub]]');
  });
});
