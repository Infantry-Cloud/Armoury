import { existsSync, readdirSync, statSync } from "node:fs";
import { join } from "node:path";

export function collectMarkdownFiles(dirPath: string): string[] {
  if (!existsSync(dirPath)) return [];

  const results: string[] = [];
  for (const entry of readdirSync(dirPath, { withFileTypes: true })) {
    const fullPath = join(dirPath, entry.name);
    if (entry.isDirectory()) {
      results.push(...collectMarkdownFiles(fullPath));
      continue;
    }

    if (entry.isFile() && entry.name.endsWith(".md")) {
      results.push(fullPath);
    }
  }

  return results.sort();
}

export function collectYamlFiles(dirPath: string): string[] {
  if (!existsSync(dirPath)) return [];

  const results: string[] = [];
  for (const entry of readdirSync(dirPath, { withFileTypes: true })) {
    const fullPath = join(dirPath, entry.name);
    if (entry.isDirectory()) {
      results.push(...collectYamlFiles(fullPath));
      continue;
    }

    if (entry.isFile() && (entry.name.endsWith(".yaml") || entry.name.endsWith(".yml"))) {
      results.push(fullPath);
    }
  }

  return results.sort();
}

export function isDirectory(path: string): boolean {
  if (!existsSync(path)) return false;
  try {
    return statSync(path).isDirectory();
  } catch {
    return false;
  }
}
