// Entwuerfe ungespeicherter Reiter (ohne DOM; der Speicher wird uebergeben).
//
// Jeder Entwurf liegt unter eigenem Schluessel, damit beim Tippen nur der betroffene
// Entwurf neu geschrieben wird. Ein Entwurf: { name, path, text, base, ts }
//   base – Inhalt, den die Platte hatte, als der Entwurf begann (Grundlage fuer
//          "Datei wurde von aussen geaendert", wenn der Entwurf zurueckkehrt)

const PREFIX = 'entropy-draft:';

let counter = 0;

export function newDraftId() {
  return 'd' + Date.now().toString(36) + (++counter).toString(36) + Math.random().toString(36).slice(2, 6);
}

export function createDraftStore(storage, prefix = PREFIX) {
  const ok = () => !!storage;
  return {
    /** Gibt false zurueck, wenn der Speicher voll oder nicht verfuegbar ist. */
    save(id, draft) {
      if (!ok() || !id) return false;
      try {
        storage.setItem(prefix + id, JSON.stringify({
          name: draft.name ?? '',
          path: draft.path ?? null,
          text: String(draft.text ?? ''),
          base: draft.base ?? null,
          ts: draft.ts ?? Date.now(),
        }));
        return true;
      } catch {
        return false;
      }
    },
    load(id) {
      if (!ok() || !id) return null;
      try {
        const raw = storage.getItem(prefix + id);
        if (!raw) return null;
        const d = JSON.parse(raw);
        return d && typeof d.text === 'string' ? d : null;
      } catch {
        return null;
      }
    },
    remove(id) {
      if (!ok() || !id) return;
      try { storage.removeItem(prefix + id); } catch { /* Speicher nicht verfuegbar */ }
    },
    ids() {
      if (!ok()) return [];
      const out = [];
      try {
        for (let i = 0; i < storage.length; i++) {
          const k = storage.key(i);
          if (k && k.startsWith(prefix)) out.push(k.slice(prefix.length));
        }
      } catch { /* Speicher nicht verfuegbar */ }
      return out;
    },
    /** Entfernt alle Entwuerfe, die nicht in keep stehen. */
    prune(keep) {
      const wanted = new Set(keep);
      for (const id of this.ids()) if (!wanted.has(id)) this.remove(id);
    },
  };
}
