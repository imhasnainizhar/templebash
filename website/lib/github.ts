// Server only. The browser never calls GitHub: the page is rebuilt with fresh answers at most once an hour.
import { REPO } from './links.ts';
import { downloadsFrom, type Downloads } from './release.ts';

async function api(path: string): Promise<unknown> {
  try {
    const response = await fetch(`https://api.github.com/repos/${REPO}${path}`, {
      headers: { accept: 'application/vnd.github+json', 'user-agent': 'website' },
      next: { revalidate: 3600 },
      signal: AbortSignal.timeout(5000),
    });
    return response.ok ? await response.json() : null;
  } catch {
    return null;
  }
}

export async function getStars(): Promise<number | null> {
  const repo = await api('');
  if (typeof repo !== 'object' || repo === null || !('stargazers_count' in repo)) return null;
  const stars = repo.stargazers_count;
  return typeof stars === 'number' && Number.isInteger(stars) && stars > 0 ? stars : null;
}

export async function getDownloads(): Promise<Downloads> {
  return downloadsFrom(await api('/releases/latest'));
}
