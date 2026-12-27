import { Link } from 'react-router'
import { expectTitle, type Title } from '../api'
import { useSession } from '../app/session'
import { sized } from '../lib/images'
import { titlePath } from '../lib/paths'
import { Picture } from './picture'

/** The poster in `from` travels to the page that opens. Only this one: the same
    title can be there twice, and one page can lead to another of its kind. */
export function travel(from: Element) {
  for (const poster of document.querySelectorAll<HTMLElement>('.poster')) poster.style.viewTransitionName = ''
  const poster = from.querySelector<HTMLElement>('.poster')
  if (poster) poster.style.viewTransitionName = 'poster'
}

/** A film or series. */
export function Card({ title }: { title: Title }) {
  const { profile } = useSession()
  const to = titlePath(title.id)
  return (
    <Link
      to={to}
      viewTransition
      className="card"
      onPointerDown={() => expectTitle(profile.id, title.id)}
      onClick={(e) => travel(e.currentTarget)}
    >
      <Picture src={sized(title.image, 'w342')} className="poster" />
      <span className="card-name" title={title.name}>
        {title.name}
      </span>
      {title.year && <span className="card-more">{title.year}</span>}
    </Link>
  )
}
