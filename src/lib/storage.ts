export function readMigratedStorage(
  key: string,
  legacyKey: string,
): string | null {
  try {
    const current = localStorage.getItem(key);
    if (current !== null) return current;
    const legacy = localStorage.getItem(legacyKey);
    if (legacy === null) return null;
    localStorage.setItem(key, legacy);
    localStorage.removeItem(legacyKey);
    return legacy;
  } catch {
    return null;
  }
}

export function writeMigratedStorage(
  key: string,
  legacyKey: string,
  value: string,
): void {
  localStorage.setItem(key, value);
  localStorage.removeItem(legacyKey);
}
