// Fassung des Programms. Die interne Fassung entsteht, wenn beim Bau ueber
// ENTROPY_PLUGINS Erweiterungen eingebunden werden (siehe vite.config.js).
// Sie bekommt kein Auto-Update, weil ein Update von GitHub die Erweiterungen
// entfernen wuerde.
/* global __ENTROPY_INTERN__ */
export const IS_INTERN = typeof __ENTROPY_INTERN__ !== 'undefined' && __ENTROPY_INTERN__ === true;
export const UPDATER_ACTIVE = !IS_INTERN;
