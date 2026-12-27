import { useEffect, useRef, useState, type CSSProperties } from 'react'
import type { Platform } from '../api'
import { logoOf } from '../lib/images'
import { BrandMark } from './brand-mark'

export function Picture({
  src,
  name,
  className = '',
  style,
  eager,
}: {
  src?: string
  name?: string
  className?: string
  style?: CSSProperties
  eager?: boolean
}) {
  const [state, setState] = useState<'waiting' | 'there' | 'missing'>(src ? 'waiting' : 'missing')
  const image = useRef<HTMLImageElement>(null)
  useEffect(() => {
    setState(!src ? 'missing' : image.current?.complete && image.current.naturalWidth ? 'there' : 'waiting')
  }, [src])
  return (
    <div className={`picture ${className}`} style={style}>
      {state === 'missing' ? (
        <span className="instead">{name || <BrandMark />}</span>
      ) : (
        <img
          ref={image}
          src={src}
          alt=""
          loading={eager ? 'eager' : 'lazy'}
          decoding="async"
          className={state}
          onLoad={() => setState('there')}
          onError={() => setState('missing')}
        />
      )}
    </div>
  )
}

export function ChannelLogo({
  id,
  name,
  profile,
  image,
}: {
  id: string
  name: string
  profile: number
  image?: string | null
}) {
  return <Picture src={logoOf(id, profile, image)} name={name} className="logo" />
}

/** The square picture that people know a platform by. */
export function PlatformLogo({ platform, eager }: { platform: Platform; eager?: boolean }) {
  return <Picture src={platform.logo ?? undefined} name={platform.name} className="platform-logo" eager={eager} />
}
