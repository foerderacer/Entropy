const handlers = new Map();

export async function execute(command, ...args) {
  const handler = handlers.get(command);
  if (!handler) {
    throw new Error(`Unbekannter Befehl: ${command}`);
  }
  return handler(...args);
}

export function register(command, handler) {
  if (handlers.has(command)) {
    throw new Error(`Befehl bereits registriert: ${command}`);
  }
  handlers.set(command, handler);
}

export function unregister(command) {
  handlers.delete(command);
}

export function has(command) {
  return handlers.has(command);
}

export function list() {
  return [...handlers.keys()];
}
