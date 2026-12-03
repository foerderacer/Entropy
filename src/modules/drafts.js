// Gemeinsamer Speicher fuer Entwuerfe ungespeicherter Reiter (siehe logic/draft-store.js).
// Er liegt im lokalen Speicher der Oberflaeche, wie die Einstellungen, und ueberlebt
// Neustart und Absturz.

import { createDraftStore } from '../logic/draft-store.js';

export const drafts = createDraftStore(globalThis.localStorage);
