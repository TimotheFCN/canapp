/** Large pictures come from a service that offers several sizes. */
export function sized(
  url: string | null | undefined,
  size: 'w300' | 'w342' | 'w500' | 'w780' | 'w1280',
): string | undefined {
  return url
    ?.replace(/^http:\/\/image\.tmdb/, 'https://image.tmdb')
    .replace(/(image\.tmdb\.org\/t\/p\/)[^/]+/, `$1${size}`)
}

/** The picture of a channel, through our server. */
export const logoOf = (id: string, profile: number, image?: string | null) =>
  image ? `/api/picture?${new URLSearchParams({ profile: String(profile), id })}` : undefined
