// Minimal types for the Node APIs the CSS guard test uses (no @types/node).
declare module 'node:fs' {
  export function readFileSync(path: string, encoding: 'utf8'): string;
  export function readdirSync(path: string, options: { recursive: true }): string[];
}
declare module 'node:url' {
  export function fileURLToPath(url: URL): string;
}
