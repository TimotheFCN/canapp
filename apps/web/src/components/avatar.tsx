import type { NewProfile } from '../api'

/** What a person chooses among. It lights their pages. */
export const PALETTE = [
  'oklch(0.7 0.18 27)',
  'oklch(0.77 0.16 58)',
  'oklch(0.77 0.17 152)',
  'oklch(0.77 0.125 205)',
  'oklch(0.69 0.16 262)',
  'oklch(0.71 0.18 340)',
]
export const colourOf = (profile: { colour: number }) => PALETTE[profile.colour % PALETTE.length]!

/** The first letter as people see it, even when it is made of several code points. */
function initial(name: string) {
  for (const { segment } of new Intl.Segmenter().segment(name.trim())) return segment.toLocaleUpperCase()
  return ''
}

export function Avatar({ profile, large }: { profile: Pick<NewProfile, 'name' | 'colour'>; large?: boolean }) {
  return (
    <span className="avatar" data-large={large} style={{ '--colour': colourOf(profile) }} aria-hidden="true">
      {initial(profile.name)}
    </span>
  )
}
