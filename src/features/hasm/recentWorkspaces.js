const STORAGE_KEY = "hasm-recent-workspaces";

// [REQ-02-RULE-017] Read previously verified workspace paths.
export function readRecentWorkspaces() {
  const stored = window.localStorage.getItem(STORAGE_KEY);
  if (stored === null) return [];
  const paths = JSON.parse(stored);
  if (!Array.isArray(paths) || paths.some((path) => typeof path !== "string" || !path.trim())) {
    throw new Error("Invalid recent workspace history.");
  }
  return paths;
}

// [REQ-02-RULE-017] Keep the most recently verified workspace first.
export function rememberWorkspace(path) {
  const paths = readRecentWorkspaces();
  window.localStorage.setItem(STORAGE_KEY, JSON.stringify([path, ...paths.filter((item) => item !== path)]));
}
