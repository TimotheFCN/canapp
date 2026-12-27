/** The addresses of the pages, built in one place. */

export const titlePath = (id: string) => `/title/${encodeURIComponent(id)}`
export const channelPath = (id: string) => `/channel/${encodeURIComponent(id)}`
export const platformPath = (id: number) => `/platform/${id}`

export function playPath(
  id: string,
  episode?: { season: number; number: number },
  more: { version?: number; at?: number } = {},
) {
  const query = new URLSearchParams()
  if (episode && episode.number > 0) {
    query.set('season', String(episode.season))
    query.set('number', String(episode.number))
  }
  if (more.version) query.set('version', String(more.version))
  if (more.at !== undefined) query.set('at', String(more.at))
  return `/play/${encodeURIComponent(id)}${query.size ? `?${query}` : ''}`
}
